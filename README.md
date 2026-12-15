# PersStudio

PersStudio is a native Rust code editor for C, C++, Python, and Rust. Open a project folder to browse its files, edit in tabs, and use the built-in terminal without leaving the editor.

## Build and launch

Install Rust 1.88 or later, then run from the project directory:

```sh
cargo run --locked --release
```

You can also open a folder or file at launch with `cargo run --locked --release -- path/to/project`. On Linux, PersStudio uses OpenGL and the desktop file chooser portal. A working `xdg-desktop-portal` backend is needed for file dialogs. Drag and drop works for opening files and folders as well.

## Edit and run

- PersStudio detects syntax from the filename. Use the language picker in the status bar to set it manually. The welcome screen includes one starter file per language.
- Type at least two characters to see completions. Suggestions include keywords, snippets, and identifiers from open files of the same language. Use **↑** and **↓** to select a suggestion and **Tab** to insert it. **Tab** indents when there is no suggestion.
- **Run** saves the active file if needed, then opens the program in the **Run** terminal. Python uses Python 3, C and C++ compile the active source file with GCC, Clang, or the system compiler, and Rust uses Cargo inside a project or `rustc` for a standalone source file. Install the matching tools and put them on `PATH`. Use the **Shell** tab for custom build commands and multi-file C or C++ projects.
- The **Shell** starts in your project folder. Use **Restart Shell** to start a new shell in the current folder. Click the terminal to type and scroll to see recent output. On Windows and Linux, **Ctrl+Shift+C** copies the visible terminal output and **Ctrl+V** pastes. On macOS, use **⌘+Shift+C** and **⌘+V**.
- The editor supports UTF-8 files up to 8 MiB. Syntax highlighting is enabled for files up to 256 KiB. File saves preserve UTF-8 BOMs and uniform CRLF line endings.

| Shortcut | Action |
| --- | --- |
| `Ctrl+N` | New file |
| `Ctrl+O` | Open file |
| `Ctrl+Shift+O` | Open project folder |
| `Ctrl+S` | Save |
| `Ctrl+Shift+S` | Save As |
| `Ctrl+W` | Close tab |
| `Ctrl+Space` | Show suggestions |
| `Tab` / `Shift+Tab` | Accept suggestion or indent / outdent |
| `Ctrl` + backtick | Toggle the terminal |
| `F5` | Run current file |

Use ⌘ in place of Ctrl for the file shortcuts on macOS.
