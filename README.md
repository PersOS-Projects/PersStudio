# PersStudio

PersStudio is a native Rust code editor for C, C++, Python, PHP, and Rust. Open a project folder to browse its files, edit in tabs, and use the built-in terminal without leaving the editor. It also highlights JSON, YAML, TOML, and Java `.properties` files.

## Install

Download the x86-64 build for your system from [GitHub Releases](https://github.com/PersOS-Projects/PersStudio/releases). Releases include checksums in `SHA256SUMS.txt`.

- **Arch Linux / PersOS:** Run `sudo pacman -U ./persstudio-<version>-1-x86_64.pkg.tar.zst`, using the actual filename of the downloaded package. Launch PersStudio from your desktop menu or with `persstudio`.
- **Windows:** Extract the entire portable ZIP and open `persstudio.exe`. Keep `persstudio-runner.exe` beside it so **Run** can start your code.

## Build and launch

Install Rust 1.88 or later, then run from the project directory:

```sh
cargo run --locked --release
```

When building from source on Windows, run `cargo build --locked --release --bins` before launching `target/release/persstudio.exe`. This builds the companion executable used by **Run**.

You can also open a folder or file at launch with `cargo run --locked --release -- path/to/project`. On Linux, PersStudio uses OpenGL and the desktop file chooser portal. A working `xdg-desktop-portal` backend is needed for file dialogs. Drag and drop works for opening files and folders as well.

## Edit and run

- **Quick Open** searches file names and paths in the current workspace. Click the command bar or press `Ctrl+P`, then choose a result with the arrow keys and Enter. Click a folder in the breadcrumbs to open a sibling file.
- The activity rail opens the Explorer, Find, Git Changes, and terminal. The Explorer’s **Outline** jumps to detected symbols in the active file.
- PersStudio detects syntax from the filename. Use the language picker in the status bar to set it manually. The welcome screen includes one starter file per language.
- Type at least two characters to see completions. Suggestions include keywords, snippets, and identifiers from open files of the same language. Use **↑** and **↓** to select a suggestion and **Tab** to insert it. **Tab** indents when there is no suggestion.
- Click or drag the minimap to explore a long file. Toggle it from **View → Minimap**. The editor highlights the current line.
- Use **Find** or **Replace** to search the current file. Toggle `Aa` to match case or `.*` to use regular expressions. In regex mode, `$1` in a replacement refers to the first captured group.
- **Run** saves the active file if needed, then opens the program in the **Run** terminal. Python uses Python 3, PHP uses its CLI, C and C++ compile the active source file with GCC, Clang, or the system compiler, and Rust uses Cargo inside a project or `rustc` for a standalone source file. Install the matching tools and put them on `PATH`. Use the **Terminal** tab for custom build commands and multi-file C or C++ projects. Use the **Stop** button or `Shift+F5` to end a program PersStudio started.
- The **Terminal** starts in your project folder. Use the profile menu to choose PowerShell or Command Prompt on Windows, or your default shell, Bash, or `sh` on Linux. Use the panel controls to restart the shell, expand the panel, or hide it. Click the terminal to type and scroll to see recent output. On Windows and Linux, **Ctrl+Shift+C** copies the visible terminal output and **Ctrl+V** pastes. On macOS, use **⌘+Shift+C** and **⌘+V**.
- The editor supports UTF-8 files up to 8 MiB. Syntax highlighting is enabled for files up to 256 KiB. File saves preserve UTF-8 BOMs and uniform CRLF line endings.

| Shortcut | Action |
| --- | --- |
| `Ctrl+N` | New file |
| `Ctrl+O` | Open file |
| `Ctrl+Shift+O` | Open project folder |
| `Ctrl+S` | Save |
| `Ctrl+Shift+S` | Save As |
| `Ctrl+W` | Close tab |
| `Ctrl+P` | Quick Open |
| `Ctrl+F` | Find in the current file |
| `Ctrl+H` | Replace in the current file |
| `F3` / `Shift+F3` | Next / previous match |
| `Ctrl+G` | Go to line |
| `Ctrl+Space` | Show suggestions |
| `Tab` / `Shift+Tab` | Accept suggestion or indent / outdent |
| `Ctrl` + backtick | Toggle the terminal |
| `F5` / `Shift+F5` | Run / stop current program |

On macOS, use ⌘ for file shortcuts, Quick Open, Find, and Go to Line. Use ⌘+Option+F for Replace.


## Publish a release

The **Publish PersStudio** workflow tests and builds an Arch Linux pacman package and a Windows x64 ZIP. It uploads both files and their SHA-256 checksums to GitHub Releases after both builds succeed. To publish a new version, update the version in `Cargo.toml` and `Cargo.lock` on `main`, or push a matching `vX.Y.Z` tag. The workflow can also be started manually from the Actions tab.
