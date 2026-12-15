use std::{
    collections::HashMap,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use crate::language::Language;

const MAX_FILE_BYTES: u64 = 8 * 1024 * 1024;

pub struct Document {
    pub id: u64,
    pub path: Option<PathBuf>,
    pub language: Language,
    pub text: String,
    saved: String,
    disk_version: Option<String>,
    pub crlf: bool,
    bom: bool,
    pub line_column: (usize, usize),
}

impl Document {
    pub fn new(id: u64, language: Language) -> Self {
        Self {
            id,
            path: None,
            language,
            text: language.starter().to_owned(),
            saved: String::new(),
            disk_version: None,
            crlf: cfg!(windows),
            bom: false,
            line_column: (1, 1),
        }
    }

    pub fn open(id: u64, path: PathBuf) -> io::Result<Self> {
        let original = read_text(&path)?;
        let bom = original.starts_with('\u{feff}');
        let contents = original.strip_prefix('\u{feff}').unwrap_or(&original);
        let crlf = contents.contains("\r\n") && !contents.replace("\r\n", "").contains('\n');
        let text = contents.replace("\r\n", "\n");
        Ok(Self {
            id,
            language: Language::from_path(&path),
            path: Some(path),
            saved: text.clone(),
            text,
            disk_version: Some(original),
            crlf,
            bom,
            line_column: (1, 1),
        })
    }

    pub fn name(&self) -> String {
        self.path
            .as_deref()
            .map(file_name)
            .unwrap_or_else(|| format!("Untitled.{}", self.language.extension()))
    }

    pub fn dirty(&self) -> bool {
        self.text != self.saved
    }

    pub fn save(&mut self, path: PathBuf) -> io::Result<()> {
        if self.path.as_ref() == Some(&path)
            && let Some(original) = &self.disk_version
        {
            if !self.dirty() {
                return Ok(());
            }
            if read_text(&path)? != *original {
                return Err(io::Error::other(
                    "The file changed on disk. Use Save As to keep your edits in a different file.",
                ));
            }
        }
        let body = if self.crlf {
            self.text.replace('\n', "\r\n")
        } else {
            self.text.clone()
        };
        let contents = if self.bom {
            format!("\u{feff}{body}")
        } else {
            body
        };
        let parent = path
            .parent()
            .ok_or_else(|| io::Error::other("The file has no parent folder."))?;
        let mut output = tempfile::NamedTempFile::new_in(parent)?;
        if path.exists() {
            let permissions = fs::metadata(&path)?.permissions();
            if permissions.readonly() {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "The file is read-only.",
                ));
            }
            output.as_file().set_permissions(permissions)?;
        }
        output.write_all(contents.as_bytes())?;
        output.as_file().sync_all()?;
        output.persist(&path).map_err(|error| error.error)?;
        self.saved.clone_from(&self.text);
        self.disk_version = Some(contents);
        // Preserve a manually chosen language when saving back to the same file.
        if self.path.as_ref() != Some(&path) {
            self.language = Language::from_path(&path);
        }
        self.path = Some(path);
        Ok(())
    }
}

fn read_text(path: &Path) -> io::Result<String> {
    if !fs::metadata(path)?.is_file() {
        return Err(io::Error::other("Select a regular text file."));
    }
    let file = File::open(path)?;
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(io::Error::other(
            "The editor supports text files up to 8 MiB.",
        ));
    }
    if bytes.contains(&0) {
        return Err(io::Error::other("This file contains binary data."));
    }
    String::from_utf8(bytes).map_err(|_| io::Error::other("This file is not UTF-8 text."))
}

pub fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

#[derive(Clone)]
pub struct Entry {
    pub path: PathBuf,
    pub directory: bool,
}

pub struct Workspace {
    pub root: PathBuf,
    directories: HashMap<PathBuf, Result<Vec<Entry>, String>>,
}

impl Workspace {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            directories: HashMap::new(),
        }
    }

    pub fn refresh(&mut self) {
        self.directories.clear();
    }

    pub fn entries(&mut self, path: &Path) -> Result<&[Entry], &str> {
        let result = self
            .directories
            .entry(path.to_owned())
            .or_insert_with(|| read_entries(path).map_err(|error| error.to_string()));
        result.as_deref().map_err(String::as_str)
    }
}

fn read_entries(path: &Path) -> io::Result<Vec<Entry>> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        if entry.file_name() == ".git" {
            continue;
        }
        entries.push(Entry {
            path: entry.path(),
            directory: entry.file_type()?.is_dir(),
        });
    }
    entries.sort_by_cached_key(|entry| (!entry.directory, file_name(&entry.path).to_lowercase()));
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_preserves_bom_and_crlf_and_protects_external_edits() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("hello.py");
        fs::write(&path, "\u{feff}print(1)\r\n").unwrap();
        let mut document = Document::open(0, path.clone()).unwrap();
        document.text.push_str("print(2)\n");
        document.save(path.clone()).unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "\u{feff}print(1)\r\nprint(2)\r\n"
        );
        assert!(!document.dirty());
        document.text.push_str("print(3)\n");
        fs::write(&path, "changed by another editor").unwrap();
        assert!(document.save(path.clone()).is_err());
        assert!(document.dirty());
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "changed by another editor"
        );
    }
}
