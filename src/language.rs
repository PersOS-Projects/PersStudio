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
}

impl Language {
    pub const ALL: [Self; 10] = [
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

    pub fn is_runnable(self) -> bool {
        Self::RUNNABLE.contains(&self)
    }

    pub fn from_path(path: &Path) -> Self {
        match path.extension().and_then(|ext| ext.to_str()) {
            Some("c" | "h") => Self::C,
            Some("cpp" | "cc" | "cxx" | "hpp" | "hh" | "hxx" | "ipp" | "inl" | "C" | "H") => {
                Self::Cpp
            }
            Some("py" | "pyw" | "pyi") => Self::Python,
            Some("php" | "phtml" | "php5" | "php7" | "php8") => Self::Php,
            Some("rs") => Self::Rust,
            Some("json" | "mcmeta") => Self::Json,
            Some("yaml" | "yml") => Self::Yaml,
            Some("toml") => Self::Toml,
            Some("properties") => Self::Properties,
            _ => Self::Plain,
        }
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
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Plain => "txt",
            Self::C => "c",
            Self::Cpp => "cpp",
            Self::Python => "py",
            Self::Php => "php",
            Self::Rust => "rs",
            Self::Json => "json",
            Self::Yaml => "yaml",
            Self::Toml => "toml",
            Self::Properties => "properties",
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
        }
    }

    fn vocabulary(self) -> &'static str {
        match self {
            Self::Plain | Self::Properties => "",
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
            Self::Plain | Self::Json | Self::Yaml | Self::Toml | Self::Properties => &[],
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
