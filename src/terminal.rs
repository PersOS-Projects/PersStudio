use std::{
    env,
    io::{Read, Write},
    path::Path,
    sync::{Arc, Mutex, Weak, mpsc},
    thread,
};

use eframe::egui::{
    self, Align2, Color32, Context, Event, FontId, Key, Pos2, Rect, Sense, Stroke, Ui, Vec2,
};
use portable_pty::{ChildKiller, CommandBuilder, MasterPty, PtySize, native_pty_system};

use crate::theme;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum ShellProfile {
    #[default]
    System,
    #[cfg(windows)]
    CommandPrompt,
    #[cfg(not(windows))]
    Bash,
    #[cfg(not(windows))]
    Sh,
}

impl ShellProfile {
    #[cfg(windows)]
    pub const ALL: &[Self] = &[Self::System, Self::CommandPrompt];
    #[cfg(not(windows))]
    pub const ALL: &[Self] = &[Self::System, Self::Bash, Self::Sh];

    pub fn label(self) -> &'static str {
        match self {
            #[cfg(windows)]
            Self::System => "PowerShell",
            #[cfg(windows)]
            Self::CommandPrompt => "Command Prompt",
            #[cfg(not(windows))]
            Self::System => "Default shell",
            #[cfg(not(windows))]
            Self::Bash => "Bash",
            #[cfg(not(windows))]
            Self::Sh => "POSIX sh",
        }
    }

    fn command(self) -> CommandBuilder {
        #[cfg(windows)]
        return match self {
            Self::System => {
                let mut command = CommandBuilder::new("powershell.exe");
                command.arg("-NoLogo");
                command
            }
            Self::CommandPrompt => {
                CommandBuilder::new(env::var_os("COMSPEC").unwrap_or_else(|| "cmd.exe".into()))
            }
        };
        #[cfg(not(windows))]
        {
            let program = match self {
                Self::System => env::var_os("SHELL")
                    .filter(|shell| !shell.is_empty())
                    .unwrap_or_else(|| "/bin/sh".into()),
                Self::Bash => "/bin/bash".into(),
                Self::Sh => "/bin/sh".into(),
            };
            let mut command = CommandBuilder::new(program);
            command.arg("-i");
            command
        }
    }
}

struct TerminalReplies {
    sender: Weak<mpsc::SyncSender<Vec<u8>>>,
}

impl vt100::Callbacks for TerminalReplies {
    fn unhandled_csi(
        &mut self,
        screen: &mut vt100::Screen,
        first: Option<u8>,
        second: Option<u8>,
        params: &[&[u16]],
        command: char,
    ) {
        if command != 'n' || second.is_some() {
            return;
        }
        let reply = match (first, params) {
            (None, [parameter]) if *parameter == [5] => "\x1b[0n".to_owned(),
            (None | Some(b'?'), [parameter]) if *parameter == [6] => {
                let (row, column) = screen.cursor_position();
                let prefix = if first.is_some() { "?" } else { "" };
                format!("\x1b[{prefix}{};{}R", row + 1, column + 1)
            }
            _ => return,
        };
        if let Some(sender) = self.sender.upgrade() {
            let _ = sender.try_send(reply.into_bytes());
        }
    }
}

struct Display {
    parser: vt100::Parser<TerminalReplies>,
    exit: Option<String>,
    stop_requested: bool,
}

pub struct Terminal {
    screen: Arc<Mutex<Display>>,
    master: Option<Box<dyn MasterPty + Send>>,
    killer: Box<dyn ChildKiller + Send + Sync>,
    process_id: Option<u32>,
    sender: Option<Arc<mpsc::SyncSender<Vec<u8>>>>,
    size: (u16, u16),
    stop_tree_on_drop: bool,
}

impl Terminal {
    pub fn shell(root: &Path, ctx: &Context, profile: ShellProfile) -> Result<Self, String> {
        let mut command = profile.command();
        command.cwd(root);
        Self::spawn(command, ctx, None)
    }

    pub fn run(
        command: CommandBuilder,
        ctx: &Context,
        directory: tempfile::TempDir,
    ) -> Result<Self, String> {
        Self::spawn(command, ctx, Some(directory))
    }

    fn spawn(
        mut command: CommandBuilder,
        ctx: &Context,
        run_directory: Option<tempfile::TempDir>,
    ) -> Result<Self, String> {
        let size = (12, 100);
        command.env("TERM", "xterm-256color");
        command.env("COLORTERM", "truecolor");
        let pair = native_pty_system()
            .openpty(pty_size(size))
            .map_err(|error| error.to_string())?;
        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|error| error.to_string())?;
        let mut writer = pair
            .master
            .take_writer()
            .map_err(|error| error.to_string())?;
        let (sender, receiver) = mpsc::sync_channel::<Vec<u8>>(64);
        let sender = Arc::new(sender);
        thread::spawn(move || {
            while let Ok(bytes) = receiver.recv() {
                if writer
                    .write_all(&bytes)
                    .and_then(|()| writer.flush())
                    .is_err()
                {
                    break;
                }
            }
        });
        let screen = Arc::new(Mutex::new(Display {
            parser: vt100::Parser::new_with_callbacks(
                size.0,
                size.1,
                2000,
                TerminalReplies {
                    sender: Arc::downgrade(&sender),
                },
            ),
            exit: None,
            stop_requested: false,
        }));
        let display = Arc::clone(&screen);
        let repaint = ctx.clone();
        thread::spawn(move || {
            let mut buffer = [0; 8192];
            loop {
                match reader.read(&mut buffer) {
                    Ok(0) => break,
                    Ok(len) => {
                        display.lock().unwrap().parser.process(&buffer[..len]);
                        repaint.request_repaint();
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                }
            }
        });
        let mut child = pair
            .slave
            .spawn_command(command)
            .map_err(|error| error.to_string())?;
        drop(pair.slave);
        let killer = child.clone_killer();
        let process_id = child.process_id();
        let display = Arc::clone(&screen);
        let repaint = ctx.clone();
        let stop_tree_on_drop = run_directory.is_some();
        // Waiting independently keeps a finished ConPTY session from appearing active
        // while its output pipe stays open.
        thread::spawn(move || {
            let status = child
                .wait()
                .map_or_else(|error| error.to_string(), |status| status.to_string());
            drop(run_directory);
            let mut display = display.lock().unwrap();
            display.exit = Some(if display.stop_requested {
                "Stopped".to_owned()
            } else {
                status
            });
            drop(display);
            repaint.request_repaint();
        });
        Ok(Self {
            screen,
            master: Some(pair.master),
            killer,
            process_id,
            sender: Some(sender),
            size,
            stop_tree_on_drop,
        })
    }

    pub fn exit(&self) -> Option<String> {
        self.screen.lock().unwrap().exit.clone()
    }

    pub fn stop(&mut self) -> std::io::Result<()> {
        {
            let mut display = self.screen.lock().unwrap();
            if display.exit.is_some() || display.stop_requested {
                return Ok(());
            }
            display.stop_requested = true;
        }
        let result = if self.process_id.is_some_and(stop_process_tree) {
            Ok(())
        } else {
            self.killer.kill()
        };
        if result.is_err() {
            self.screen.lock().unwrap().stop_requested = false;
        }
        result
    }

    pub fn stopping(&self) -> bool {
        let display = self.screen.lock().unwrap();
        display.stop_requested && display.exit.is_none()
    }

    fn resize(&mut self, size: (u16, u16)) {
        if self.size != size
            && self
                .master
                .as_ref()
                .is_some_and(|master| master.resize(pty_size(size)).is_ok())
        {
            self.screen
                .lock()
                .unwrap()
                .parser
                .screen_mut()
                .set_size(size.0, size.1);
            self.size = size;
        }
    }

    pub fn show(&mut self, ui: &mut Ui, id: egui::Id, focus: bool) {
        let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        let response = ui.interact(rect, id, Sense::click());
        let painter = ui.painter();
        if focus || response.clicked() {
            response.request_focus();
        }
        if response.has_focus() {
            ui.memory_mut(|memory| {
                memory.set_focus_lock_filter(
                    id,
                    egui::EventFilter {
                        tab: true,
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        escape: true,
                    },
                )
            });
        }
        let font = FontId::monospace(13.0);
        let width = painter
            .layout_no_wrap("M".into(), font.clone(), theme::TEXT)
            .size()
            .x;
        let height = ui.fonts_mut(|fonts| fonts.row_height(&font)) + 2.0;
        let rect = response.rect.shrink2(Vec2::new(13.0, 7.0));
        let cols = (rect.width() / width).floor().clamp(2.0, 350.0) as u16;
        let rows = (rect.height() / height).floor().clamp(2.0, 120.0) as u16;
        let active = self.exit().is_none();
        if active {
            self.resize((rows, cols));
        }
        let (rows, cols) = self.size;
        let mut display = self.screen.lock().unwrap();
        let screen = display.parser.screen_mut();
        let delta = if response.hovered() {
            ui.input(|input| input.raw_scroll_delta.y)
        } else {
            0.0
        };
        if delta != 0.0 {
            let scroll_rows = (delta / height).round() as isize;
            screen.set_scrollback(screen.scrollback().saturating_add_signed(scroll_rows));
        }
        if response.has_focus() {
            let (events, modifiers) = ui.input(|input| (input.events.clone(), input.modifiers));
            let shift_copy = events.iter().any(|event| matches!(event, Event::Copy))
                && (modifiers.shift || events.iter().any(|event| matches!(event, Event::Key { key: Key::C, modifiers, .. } if modifiers.command && modifiers.shift)));
            let bytes = terminal_input(&events, screen, shift_copy);
            if !bytes.is_empty() && active {
                screen.set_scrollback(0);
                if let Some(sender) = &self.sender {
                    let _ = sender.try_send(bytes);
                }
            }
            if shift_copy {
                ui.ctx().copy_text(screen.contents().trim_end().to_owned());
            }
        }
        let painter = painter.with_clip_rect(response.rect);
        for row in 0..rows {
            for col in 0..cols {
                if let Some(cell) = screen.cell(row, col) {
                    let mut foreground = ansi(cell.fgcolor(), theme::TEXT);
                    let mut background = ansi(cell.bgcolor(), theme::TERMINAL);
                    if cell.inverse() {
                        std::mem::swap(&mut foreground, &mut background);
                    }
                    let pos = rect.min + Vec2::new(f32::from(col) * width, f32::from(row) * height);
                    if background != theme::TERMINAL {
                        painter.rect_filled(
                            Rect::from_min_size(pos, Vec2::new(width, height)),
                            0,
                            background,
                        );
                    }
                    if cell.has_contents() && cell.contents() != " " {
                        painter.text(
                            pos,
                            Align2::LEFT_TOP,
                            cell.contents(),
                            font.clone(),
                            foreground,
                        );
                    }
                    if cell.underline() {
                        let start = pos + Vec2::new(0.0, height - 2.0);
                        painter.line_segment(
                            [start, start + Vec2::new(width, 0.0)],
                            Stroke::new(1.0_f32, foreground),
                        );
                    }
                }
            }
        }
        if active && screen.scrollback() == 0 && !screen.hide_cursor() {
            let (row, col) = screen.cursor_position();
            let anchor = rect.min + Vec2::new(f32::from(col) * width, f32::from(row) * height);
            let cursor = Rect::from_min_size(anchor, Vec2::new(1.5, height - 2.0));
            painter.rect_filled(
                cursor,
                0,
                if response.has_focus() {
                    theme::ACCENT
                } else {
                    theme::MUTED
                },
            );
        }
        if screen.scrollback() > 0 {
            let pos = Pos2::new(rect.right() - 3.0, rect.top());
            painter.text(
                pos,
                Align2::RIGHT_TOP,
                format!("↑ {} lines", screen.scrollback()),
                font,
                theme::ACCENT,
            );
        }
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        if self.exit().is_none() {
            if self.stop_tree_on_drop {
                let _ = self.stop();
            } else {
                let _ = self.killer.kill();
            }
        }
        drop(self.sender.take());
        if let Some(master) = self.master.take() {
            #[cfg(windows)]
            // Older Windows consoles close synchronously. Keep the reader alive
            // to drain output without blocking the GUI thread or test runner.
            thread::spawn(move || drop(master));
            #[cfg(not(windows))]
            drop(master);
        }
    }
}

#[cfg(unix)]
fn stop_process_tree(pid: u32) -> bool {
    let Ok(group) = libc::pid_t::try_from(pid) else {
        return false;
    };
    // The PTY spawns its child as the leader of a new session and process group.
    group > 1 && unsafe { libc::kill(-group, libc::SIGKILL) == 0 }
}

#[cfg(windows)]
fn stop_process_tree(pid: u32) -> bool {
    use std::{
        os::windows::process::CommandExt,
        path::PathBuf,
        process::{Command, Stdio},
    };
    let system = env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let Ok(mut taskkill) = Command::new(system.join("System32").join("taskkill.exe"))
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    loop {
        match taskkill.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if std::time::Instant::now() < deadline => {
                thread::sleep(std::time::Duration::from_millis(20))
            }
            _ => {
                let _ = taskkill.kill();
                let _ = taskkill.wait();
                return false;
            }
        }
    }
}

#[cfg(not(any(unix, windows)))]
fn stop_process_tree(_: u32) -> bool {
    false
}

fn pty_size((rows, cols): (u16, u16)) -> PtySize {
    PtySize {
        rows,
        cols,
        pixel_width: 0,
        pixel_height: 0,
    }
}

fn terminal_input(events: &[Event], screen: &vt100::Screen, shift_copy: bool) -> Vec<u8> {
    let mut bytes = Vec::new();
    for event in events {
        match event {
            Event::Text(text) => bytes.extend(text.bytes()),
            Event::Paste(text) => {
                if screen.bracketed_paste() {
                    bytes.extend(b"\x1b[200~");
                }
                bytes.extend(
                    text.replace("\r\n", "\r")
                        .replace('\n', "\r")
                        .bytes()
                        .filter(|byte| *byte != 27),
                );
                if screen.bracketed_paste() {
                    bytes.extend(b"\x1b[201~");
                }
            }
            Event::Copy if !shift_copy && !cfg!(target_os = "macos") => bytes.push(3),
            Event::Cut if !cfg!(target_os = "macos") => bytes.push(24),
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => {
                // egui-winit reports platform copy/cut/paste as semantic events instead of key presses.
                if modifiers.ctrl
                    && !modifiers.shift
                    && !modifiers.alt
                    && let Some(control) = key.symbol_or_name().as_bytes().first().filter(|byte| {
                        key.symbol_or_name().len() == 1 && byte.is_ascii_alphabetic()
                    })
                {
                    bytes.push(control.to_ascii_uppercase() - b'@');
                    continue;
                }
                if modifiers.command && !modifiers.ctrl {
                    continue;
                }
                let application = screen.application_cursor();
                let sequence: &[u8] = match key {
                    Key::Enter => b"\r",
                    Key::Tab if modifiers.shift => b"\x1b[Z",
                    Key::Tab => b"\t",
                    Key::Backspace => b"\x7f",
                    Key::Escape => b"\x1b",
                    Key::ArrowUp => {
                        if application {
                            b"\x1bOA"
                        } else {
                            b"\x1b[A"
                        }
                    }
                    Key::ArrowDown => {
                        if application {
                            b"\x1bOB"
                        } else {
                            b"\x1b[B"
                        }
                    }
                    Key::ArrowRight => {
                        if application {
                            b"\x1bOC"
                        } else {
                            b"\x1b[C"
                        }
                    }
                    Key::ArrowLeft => {
                        if application {
                            b"\x1bOD"
                        } else {
                            b"\x1b[D"
                        }
                    }
                    Key::Home => {
                        if application {
                            b"\x1bOH"
                        } else {
                            b"\x1b[H"
                        }
                    }
                    Key::End => {
                        if application {
                            b"\x1bOF"
                        } else {
                            b"\x1b[F"
                        }
                    }
                    Key::Insert => b"\x1b[2~",
                    Key::Delete => b"\x1b[3~",
                    Key::PageUp => b"\x1b[5~",
                    Key::PageDown => b"\x1b[6~",
                    _ => b"",
                };
                bytes.extend(sequence);
            }
            _ => {}
        }
    }
    bytes
}

fn ansi(color: vt100::Color, default: Color32) -> Color32 {
    const PALETTE: [[u8; 3]; 16] = [
        [32, 42, 44],
        [237, 114, 118],
        [130, 212, 154],
        [224, 184, 112],
        [133, 171, 238],
        [192, 155, 233],
        [114, 203, 210],
        [208, 221, 216],
        [101, 125, 121],
        [255, 155, 148],
        [158, 234, 173],
        [248, 213, 143],
        [168, 197, 250],
        [216, 186, 250],
        [153, 229, 232],
        [238, 249, 242],
    ];
    match color {
        vt100::Color::Default => default,
        vt100::Color::Rgb(r, g, b) => Color32::from_rgb(r, g, b),
        vt100::Color::Idx(index @ 0..=15) => {
            let [r, g, b] = PALETTE[usize::from(index)];
            Color32::from_rgb(r, g, b)
        }
        vt100::Color::Idx(index @ 16..=231) => {
            let cube = index - 16;
            let scale = [0, 95, 135, 175, 215, 255];
            Color32::from_rgb(
                scale[usize::from(cube / 36)],
                scale[usize::from((cube / 6) % 6)],
                scale[usize::from(cube % 6)],
            )
        }
        vt100::Color::Idx(index) => Color32::from_gray((index - 232) * 10 + 8),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_answers_split_cursor_position_queries() {
        let (sender, receiver) = mpsc::sync_channel(4);
        let sender = Arc::new(sender);
        let mut parser = vt100::Parser::new_with_callbacks(
            24,
            80,
            0,
            TerminalReplies {
                sender: Arc::downgrade(&sender),
            },
        );
        parser.process(b"\x1b[4;12H\x1b[");
        parser.process(b"6n\x1b[?6n");
        assert_eq!(receiver.try_recv().unwrap(), b"\x1b[4;12R");
        assert_eq!(receiver.try_recv().unwrap(), b"\x1b[?4;12R");
    }

    #[cfg(windows)]
    const FIXTURE_MARKER: &str = "PERSSTUDIO_CONPTY_TEST_MARKER";

    #[cfg(windows)]
    #[test]
    fn conpty_fixture() {
        let Some(marker) = env::var_os(FIXTURE_MARKER) else {
            return;
        };
        let mut child = std::process::Command::new("ping.exe")
            .args(["-n", "45", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        println!("PERSSTUDIO READY");
        std::io::stdout().flush().unwrap();
        std::fs::write(marker, child.id().to_string()).unwrap();
        let _ = child.wait();
    }

    #[cfg(windows)]
    #[test]
    fn run_uses_embedded_console_worker() {
        let source_folder = tempfile::Builder::new()
            .prefix("PersStudio run test ")
            .tempdir()
            .unwrap();
        let source = source_folder.path().join("main.rs");
        std::fs::write(&source, r#"fn main() { println!("PERSSTUDIO_RUN_OK"); }"#).unwrap();
        let output = tempfile::tempdir().unwrap();
        let output_path = output.path().to_owned();
        let command = crate::runner::invocation(
            &source,
            crate::language::Language::Rust,
            Some(source_folder.path()),
            &output_path,
        )
        .unwrap();
        let terminal = Terminal::run(command, &Context::default(), output).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        loop {
            let display = terminal.screen.lock().unwrap();
            let contents = display.parser.screen().contents();
            if contents.contains("PERSSTUDIO_RUN_OK") && display.exit.is_some() {
                assert!(
                    !output_path.exists(),
                    "run output directory was left behind"
                );
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "run did not complete, exit={:?}, output={contents:?}",
                display.exit
            );
            drop(display);
            thread::sleep(std::time::Duration::from_millis(15));
        }
    }

    #[test]
    fn stop_ends_running_session_and_reports_completion() {
        let temp = tempfile::tempdir().unwrap();
        #[cfg(unix)]
        let command = {
            let mut command = CommandBuilder::new("/bin/sh");
            command.args(["-c", "trap '' INT TERM; echo 'READY'; sleep 45 & wait"]);
            command
        };
        #[cfg(windows)]
        let (command, marker) = {
            let marker = temp.path().join("child-pid");
            let mut command = CommandBuilder::new(std::env::current_exe().unwrap());
            command.args(["--exact", "terminal::tests::conpty_fixture", "--nocapture"]);
            command.env(FIXTURE_MARKER, &marker);
            (command, marker)
        };
        let mut session = Terminal::run(command, &Context::default(), temp).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(8);
        loop {
            let (output, exit) = {
                let display = session.screen.lock().unwrap();
                (display.parser.screen().contents(), display.exit.clone())
            };
            #[cfg(unix)]
            let started = output.contains("READY");
            #[cfg(windows)]
            let started = marker.is_file() && output.contains("PERSSTUDIO READY");
            #[cfg(windows)]
            if !started && std::time::Instant::now() >= deadline {
                eprintln!("Windows fixture marker exists: {}", marker.is_file());
            }
            if started {
                break;
            }
            assert!(
                exit.is_none() && std::time::Instant::now() < deadline,
                "program did not start, exit={exit:?}, terminal output={output:?}"
            );
            thread::sleep(std::time::Duration::from_millis(15));
        }
        session.stop().unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(8);
        while session.exit().is_none() {
            assert!(
                std::time::Instant::now() < deadline,
                "Stop left the program running"
            );
            thread::sleep(std::time::Duration::from_millis(15));
        }
        assert_eq!(session.exit().as_deref(), Some("Stopped"));
    }
}
