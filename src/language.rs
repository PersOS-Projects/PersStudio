use std::{collections::BTreeSet, ops::Range, path::Path};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Language {
    #[default]
    Plain,
    C,
    Cpp,
    Python,
    Php,
    Rust,
    Json,
    Yaml,
    Toml,
    Properties,
    Extra(&'static ExtraLanguage),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ExtraLanguage {
    name: &'static str,
    tag: &'static str,
    extensions: &'static [&'static str],
    filenames: &'static [&'static str],
    syntax: &'static str,
    starter: &'static str,
}

const EXTRA: &[ExtraLanguage] = &[
    ExtraLanguage::new(
        "Bash / Shell",
        "SH",
        &["sh", "bash", "zsh"],
        "Bourne Again Shell (bash)",
        "#!/usr/bin/env bash\nprintf '%s\\n' 'Hello from PersStudio!'\n",
    )
    .with_filenames(&[".bashrc", ".bash_profile", ".zshrc", ".profile"]),
    ExtraLanguage::new(
        "C#",
        "C#",
        &["cs"],
        "C#",
        "Console.WriteLine(\"Hello from PersStudio!\");\n",
    ),
    ExtraLanguage::new(
        "CSS",
        "CSS",
        &["css"],
        "CSS",
        "body {\n    color: #233831;\n}\n",
    ),
    ExtraLanguage::new(
        "Dart",
        "DT",
        &["dart"],
        "Dart",
        "void main() {\n  print('Hello from PersStudio!');\n}\n",
    ),
    ExtraLanguage::new(
        "Dockerfile",
        "DKR",
        &["dockerfile", "containerfile"],
        "Dockerfile",
        "FROM scratch\n",
    )
    .with_filenames(&["Dockerfile", "Containerfile"]),
    ExtraLanguage::new(
        "Fish",
        "FSH",
        &["fish"],
        "Fish",
        "echo 'Hello from PersStudio!'\n",
    ),
    ExtraLanguage::new(
        "Go",
        "GO",
        &["go"],
        "Go",
        "package main\n\nimport \"fmt\"\n\nfunc main() {\n\tfmt.Println(\"Hello from PersStudio!\")\n}\n",
    ),
    ExtraLanguage::new(
        "HTML",
        "HTM",
        &["html", "htm"],
        "HTML",
        "<!doctype html>\n<html lang=\"en\">\n    <meta charset=\"utf-8\">\n    <title>PersStudio</title>\n    <h1>Hello from PersStudio!</h1>\n</html>\n",
    ),
    ExtraLanguage::new(
        "INI",
        "INI",
        &["ini", "cfg"],
        "INI",
        "[settings]\nenabled=true\n",
    ),
    ExtraLanguage::new(
        "Java",
        "JV",
        &["java"],
        "Java",
        "class Main {\n    public static void main(String[] args) {\n        System.out.println(\"Hello from PersStudio!\");\n    }\n}\n",
    ),
    ExtraLanguage::new(
        "JavaScript",
        "JS",
        &["js", "mjs", "cjs"],
        "JavaScript",
        "console.log('Hello from PersStudio!');\n",
    ),
    ExtraLanguage::new(
        "JSX",
        "JSX",
        &["jsx"],
        "TypeScriptReact",
        "export default function App() {\n    return <h1>Hello from PersStudio!</h1>;\n}\n",
    ),
    ExtraLanguage::new(
        "Kotlin",
        "KT",
        &["kt", "kts"],
        "Kotlin",
        "fun main() {\n    println(\"Hello from PersStudio!\")\n}\n",
    ),
    ExtraLanguage::new(
        "Lua",
        "LUA",
        &["lua"],
        "Lua",
        "print('Hello from PersStudio!')\n",
    ),
    ExtraLanguage::new(
        "Makefile",
        "MK",
        &["mk", "mak", "makefile"],
        "Makefile",
        ".PHONY: all\nall:\n\t@echo 'Hello from PersStudio!'\n",
    )
    .with_filenames(&["Makefile", "GNUmakefile"]),
    ExtraLanguage::new(
        "Markdown",
        "MD",
        &["md", "markdown", "mdown"],
        "Markdown",
        "# Hello from PersStudio!\n",
    ),
    ExtraLanguage::new(
        "Ruby",
        "RB",
        &["rb", "rake", "gemspec"],
        "Ruby",
        "puts 'Hello from PersStudio!'\n",
    )
    .with_filenames(&["Gemfile", "Rakefile"]),
    ExtraLanguage::new(
        "SCSS",
        "SCS",
        &["scss"],
        "SCSS",
        "$ink: #233831;\n\nbody { color: $ink; }\n",
    ),
    ExtraLanguage::new(
        "SQL",
        "SQL",
        &["sql"],
        "SQL",
        "SELECT 'Hello from PersStudio!' AS greeting;\n",
    ),
    ExtraLanguage::new(
        "Svelte",
        "SV",
        &["svelte"],
        "Svelte",
        "<script>\n    const greeting = 'Hello from PersStudio!';\n</script>\n\n<h1>{greeting}</h1>\n",
    ),
    ExtraLanguage::new(
        "Swift",
        "SW",
        &["swift"],
        "Swift",
        "print(\"Hello from PersStudio!\")\n",
    ),
    ExtraLanguage::new(
        "TSX",
        "TSX",
        &["tsx"],
        "TypeScriptReact",
        "export default function App() {\n    return <h1>Hello from PersStudio!</h1>;\n}\n",
    ),
    ExtraLanguage::new(
        "TypeScript",
        "TS",
        &["ts", "mts", "cts"],
        "TypeScript",
        "const greeting: string = 'Hello from PersStudio!';\nconsole.log(greeting);\n",
    ),
    ExtraLanguage::new(
        "Vue",
        "VUE",
        &["vue"],
        "Vue Component",
        "<template>\n    <h1>Hello from PersStudio!</h1>\n</template>\n",
    ),
    ExtraLanguage::new(
        "XML",
        "XML",
        &["xml", "xsd", "xsl", "xslt", "xhtml", "svg"],
        "XML",
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<message>Hello from PersStudio!</message>\n",
    ),
    ExtraLanguage::new(
        "Zig",
        "ZIG",
        &["zig"],
        "Zig",
        "const std = @import(\"std\");\n\npub fn main() void {\n    std.debug.print(\"Hello from PersStudio!\\n\", .{});\n}\n",
    ),
];

impl ExtraLanguage {
    const fn new(
        name: &'static str,
        tag: &'static str,
        extensions: &'static [&'static str],
        syntax: &'static str,
        starter: &'static str,
    ) -> Self {
        Self {
            name,
            tag,
            extensions,
            filenames: &[],
            syntax,
            starter,
        }
    }

    const fn with_filenames(mut self, filenames: &'static [&'static str]) -> Self {
        self.filenames = filenames;
        self
    }

    pub fn syntax(&self) -> &'static str {
        self.syntax
    }

    pub fn tag(&self) -> &'static str {
        self.tag
    }
}

impl Language {
    const CORE: [Self; 10] = [
        Self::Plain,
        Self::C,
        Self::Cpp,
        Self::Python,
        Self::Php,
        Self::Rust,
        Self::Json,
        Self::Yaml,
        Self::Toml,
        Self::Properties,
    ];
    pub const RUNNABLE: [Self; 5] = [Self::C, Self::Cpp, Self::Python, Self::Php, Self::Rust];

    pub fn all() -> impl Iterator<Item = Self> {
        Self::CORE.into_iter().chain(EXTRA.iter().map(Self::Extra))
    }

    pub fn is_runnable(self) -> bool {
        Self::RUNNABLE.contains(&self)
    }

    pub fn from_path(path: &Path) -> Self {
        let filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        if let Some(extra) = EXTRA.iter().find(|mode| {
            mode.filenames
                .iter()
                .any(|name| name.eq_ignore_ascii_case(filename))
        }) {
            return Self::Extra(extra);
        }
        let extension = path
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or_default();
        if matches!(extension, "C" | "H") {
            return Self::Cpp;
        }
        Self::all()
            .find(|mode| {
                mode.extensions()
                    .iter()
                    .any(|ext| ext.eq_ignore_ascii_case(extension))
            })
            .unwrap_or_default()
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Plain => "Plain Text",
            Self::C => "C",
            Self::Cpp => "C++",
            Self::Python => "Python",
            Self::Php => "PHP",
            Self::Rust => "Rust",
            Self::Json => "JSON",
            Self::Yaml => "YAML",
            Self::Toml => "TOML",
            Self::Properties => "Properties",
            Self::Extra(extra) => extra.name,
        }
    }

    pub fn extension(self) -> &'static str {
        self.extensions()[0]
    }

    fn extensions(self) -> &'static [&'static str] {
        match self {
            Self::Plain => &["txt"],
            Self::C => &["c", "h"],
            Self::Cpp => &["cpp", "cc", "cxx", "hpp", "hh", "hxx", "ipp", "inl"],
            Self::Python => &["py", "pyw", "pyi"],
            Self::Php => &["php", "phtml", "php5", "php7", "php8"],
            Self::Rust => &["rs"],
            Self::Json => &["json", "mcmeta"],
            Self::Yaml => &["yaml", "yml"],
            Self::Toml => &["toml"],
            Self::Properties => &["properties"],
            Self::Extra(extra) => extra.extensions,
        }
    }

    pub fn starter(self) -> &'static str {
        match self {
            Self::Plain => "",
            Self::C => {
                "#include <stdio.h>\n\nint main(void) {\n    puts(\"Hello from PersStudio!\");\n    return 0;\n}\n"
            }
            Self::Cpp => {
                "#include <iostream>\n\nint main() {\n    std::cout << \"Hello from PersStudio!\\n\";\n    return 0;\n}\n"
            }
            Self::Python => {
                "def main():\n    print(\"Hello from PersStudio!\")\n\n\nif __name__ == \"__main__\":\n    main()\n"
            }
            Self::Php => "<?php\n\necho \"Hello from PersStudio!\\n\";\n",
            Self::Rust => "fn main() {\n    println!(\"Hello from PersStudio!\");\n}\n",
            Self::Json => "{}\n",
            Self::Yaml => "# YAML configuration\n",
            Self::Toml => "# TOML configuration\n",
            Self::Properties => "# Server properties\n",
            Self::Extra(extra) => extra.starter,
        }
    }

    fn vocabulary(self) -> &'static str {
        match self {
            Self::Plain | Self::Properties | Self::Extra(_) => "",
            Self::Json | Self::Yaml => "true false null",
            Self::Toml => "true false",
            Self::C => {
                "alignas alignof auto bool break case char const continue default do double else enum extern false float for free goto if include int long malloc memcpy NULL printf puts realloc return scanf short signed sizeof static stderr stdin stdout strlen struct switch true typedef union unsigned void volatile while"
            }
            Self::Cpp => {
                "alignas auto bool break case catch char class concept const constexpr continue default delete do double else enum explicit false float for friend if include int long namespace new nullptr operator override private protected public return short signed sizeof static std string struct switch template this throw true try typedef typename union unsigned using vector virtual void volatile while cout cerr cin endl size_t unique_ptr shared_ptr make_unique make_shared"
            }
            Self::Python => {
                "and as assert async await break case class continue def del elif else except False finally for from global if import in is lambda match None nonlocal not or pass raise return True try while with yield abs bool bytes dict enumerate filter float input int isinstance len list map max min open print range repr reversed set sorted str sum super tuple type zip"
            }
            Self::Php => {
                "array as break case catch class const continue declare echo else elseif enum extends false finally fn for foreach function if implements include interface match namespace new null private protected public readonly require return static switch throw trait true try use while yield array_keys count empty filter_var isset json_decode json_encode printf strlen trim var_dump"
            }
            Self::Rust => {
                "as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait true type unsafe use where while assert assert_eq dbg derive eprintln format panic print println todo unreachable Box Err None Ok Option Result Some String Vec Default Iterator IntoIterator From Into clone collect iter unwrap expect"
            }
        }
    }

    fn snippets(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Plain
            | Self::Json
            | Self::Yaml
            | Self::Toml
            | Self::Properties
            | Self::Extra(_) => &[],
            Self::C => &[
                ("main", "int main(void) {\n    $0\n    return 0;\n}"),
                ("printf", "printf($0);"),
            ],
            Self::Cpp => &[
                ("main", "int main() {\n    $0\n    return 0;\n}"),
                ("cout", "cout << $0;"),
            ],
            Self::Python => &[
                ("def", "def $0():\n    pass"),
                ("print", "print($0)"),
                ("main", "if __name__ == \"__main__\":\n    $0"),
            ],
            Self::Php => &[
                ("echo", "echo $0;"),
                ("function", "function $0() {\n    \n}"),
            ],
            Self::Rust => &[
                ("main", "fn main() {\n    $0\n}"),
                ("println", "println!($0);"),
                ("eprintln", "eprintln!($0);"),
            ],
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Suggestion<'a> {
    pub label: &'a str,
    pub snippet: Option<&'static str>,
}

fn identifier_char(ch: char) -> bool {
    ch == '_' || ch.is_alphanumeric()
}

pub fn prefix_at(text: &str, char_index: usize) -> (Range<usize>, &str) {
    let caret = byte_index(text, char_index);
    let start = text[..caret]
        .rfind(|ch| !identifier_char(ch))
        .map_or(0, |index| {
            index + text[index..].chars().next().unwrap().len_utf8()
        });
    let prefix = &text[start..caret];
    let end = text[caret..]
        .find(|ch| !identifier_char(ch))
        .map_or(text.len(), |end| caret + end);
    (start..end, prefix)
}

pub fn byte_index(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map_or(text.len(), |(index, _)| index)
}

pub fn suggestions<'a>(
    language: Language,
    texts: impl IntoIterator<Item = &'a str>,
    prefix: &str,
) -> Vec<Suggestion<'a>> {
    if language == Language::Plain {
        return Vec::new();
    }
    let matches = |word: &str| word != prefix && word.starts_with(prefix);
    let mut result: Vec<_> = language
        .snippets()
        .iter()
        .filter(|(label, _)| matches(label))
        .map(|&(label, snippet)| Suggestion {
            label,
            snippet: Some(snippet),
        })
        .collect();
    let mut words = BTreeSet::new();
    words.extend(
        language
            .vocabulary()
            .split_whitespace()
            .filter(|word| matches(word)),
    );
    if !prefix.is_empty() {
        for text in texts {
            // Cap the work for exceptionally large buffers while the editor is repainting.
            let mut end = text.len().min(256 * 1024);
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            words.extend(text[..end].split(|ch| !identifier_char(ch)).filter(|word| {
                word.chars()
                    .next()
                    .is_some_and(|ch| ch == '_' || ch.is_alphabetic())
                    && matches(word)
            }));
        }
    }
    words.retain(|word| !result.iter().any(|entry| entry.label == *word));
    let mut words: Vec<_> = words.into_iter().collect();
    words.sort_by_key(|word| (word.len(), *word));
    result.extend(
        words
            .into_iter()
            .take(7 - result.len())
            .map(|label| Suggestion {
                label,
                snippet: None,
            }),
    );
    result
}

pub fn apply_suggestion(
    text: &mut String,
    range: Range<usize>,
    label: &str,
    snippet: Option<&str>,
) -> usize {
    let caret_start = text[..range.start].chars().count();
    let Some(snippet) = snippet else {
        text.replace_range(range, label);
        return caret_start + label.chars().count();
    };
    let line = text[..range.start].rsplit('\n').next().unwrap_or_default();
    let indent: String = line
        .chars()
        .take_while(|ch| matches!(ch, ' ' | '\t'))
        .collect();
    let snippet = snippet.replace('\n', &format!("\n{indent}"));
    let (before, after) = snippet.split_once("$0").unwrap_or((&snippet, ""));
    text.replace_range(range, &format!("{before}{after}"));
    caret_start + before.chars().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_language_from_extensions_and_special_filenames() {
        for (file, name) in [
            ("main.C", "C++"),
            ("main.CPP", "C++"),
            ("library.mjs", "JavaScript"),
            ("widget.TSX", "TSX"),
            ("module.cts", "TypeScript"),
            ("Dockerfile", "Dockerfile"),
            ("GNUmakefile", "Makefile"),
            (".zshrc", "Bash / Shell"),
            ("package.unknown", "Plain Text"),
        ] {
            assert_eq!(Language::from_path(Path::new(file)).name(), name, "{file}");
        }
    }

    #[test]
    fn open_with_extensions_match_the_editors_language_catalog() {
        let detected: BTreeSet<_> = Language::all()
            .flat_map(|language| language.extensions().iter().copied())
            .collect();
        let registered: BTreeSet<_> = include_str!("../packaging/windows/open-with-extensions.txt")
            .lines()
            .collect();
        assert_eq!(registered, detected);
    }

    #[test]
    fn completion_uses_character_offsets_and_replaces_the_whole_identifier() {
        let mut text = "سلام prinlnt".to_owned();
        let (range, prefix) = prefix_at(&text, 9);
        assert_eq!(prefix, "prin");
        let first = suggestions(Language::Rust, [text.as_str()], prefix).remove(0);
        assert_eq!(first.label, "println");
        let caret = apply_suggestion(&mut text, range, "println", Some("println!($0);"));
        assert_eq!(text, "سلام println!();");
        assert_eq!(&text[byte_index(&text, caret)..], ");");
    }

    #[test]
    fn multiline_snippets_keep_indentation_and_local_symbols_are_suggested() {
        let mut text = "let score_total = 10;\n    ma".to_owned();
        let (range, _) = prefix_at(&text, text.chars().count());
        apply_suggestion(&mut text, range, "main", Some("fn main() {\n    $0\n}"));
        assert!(text.ends_with("    fn main() {\n        \n    }"));
        assert_eq!(
            suggestions(Language::Rust, [text.as_str()], "score")[0].label,
            "score_total"
        );
    }
}
