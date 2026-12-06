//! The folder view: folders, and the files the spreadsheet opens.

use std::path::{Path, PathBuf};

/// The files the spreadsheet opens: its own `.ff`, and the office formats it
/// reads without writing them.
pub const OWN_EXTENSION: &str = "ff";
pub const OFFICE_EXTENSIONS: [&str; 3] = ["ods", "xlsx", "xls"];

/// The folder a fresh install opens on: the home folder, as in the text
/// editor.
pub const DEFAULT_FOLDER: &str = "~";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub is_dir: bool,
}

fn extension(name: &str) -> Option<String> {
    Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
}

/// A `.ff` file, by its name.
pub fn is_own(name: &str) -> bool {
    extension(name).as_deref() == Some(OWN_EXTENSION)
}

/// A `.ods`, `.xlsx` or `.xls` file, by its name.
pub fn is_office(name: &str) -> bool {
    extension(name).is_some_and(|e| OFFICE_EXTENSIONS.contains(&e.as_str()))
}

pub fn is_spreadsheet(name: &str) -> bool {
    is_own(name) || is_office(name)
}

/// The folders and spreadsheets in `dir`: folders first, then files, each in
/// the order people count (`natord`), case ignored. Hidden entries are left
/// out, and a link counts as what it points to.
pub fn list(dir: &Path) -> std::io::Result<Vec<Entry>> {
    let mut folders = Vec::new();
    let mut files = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let Ok(entry) = entry else { continue };
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let Ok(meta) = std::fs::metadata(entry.path()) else {
            continue;
        };
        if meta.is_dir() {
            folders.push(name);
        } else if is_spreadsheet(&name) {
            files.push(name);
        }
    }
    folders.sort_by(|a, b| natord::compare_ignore_case(a, b));
    files.sort_by(|a, b| natord::compare_ignore_case(a, b));
    Ok(folders
        .into_iter()
        .map(|name| Entry { name, is_dir: true })
        .chain(files.into_iter().map(|name| Entry {
            name,
            is_dir: false,
        }))
        .collect())
}

/// The folder a setting names: as written when absolute, under the home
/// folder otherwise (`~/` included). Blank is the default.
pub fn resolve_folder(setting: &str, home: Option<&Path>) -> PathBuf {
    let setting = setting.trim();
    let setting = if setting.is_empty() {
        DEFAULT_FOLDER
    } else {
        setting
    };
    let under_home = |rest: &str| match home {
        Some(home) => home.join(rest),
        None => PathBuf::from(rest),
    };
    if setting == "~" {
        return under_home("");
    }
    if let Some(rest) = setting.strip_prefix("~/") {
        under_home(rest)
    } else if Path::new(setting).is_absolute() {
        PathBuf::from(setting)
    } else {
        under_home(setting)
    }
}

/// The name a new spreadsheet gets from what was typed: `.ff` added unless it
/// is already there. `None` for a name that is no name.
pub fn new_file_name(typed: &str) -> Option<String> {
    let name = typed.trim();
    if name.is_empty() || name.contains(['/', '\\']) || name == "." || name == ".." {
        return None;
    }
    Some(if is_own(name) {
        name.to_owned()
    } else {
        format!("{name}.{OWN_EXTENSION}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_lists_folders_then_spreadsheets_in_counting_order() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path();
        for f in [
            "b10.ff",
            "b9.FF",
            "a.xlsx",
            "notes.txt",
            ".hidden.ff",
            "c.ods",
            "d.xls",
        ] {
            std::fs::write(p.join(f), b"").unwrap();
        }
        std::fs::create_dir(p.join("Zeta")).unwrap();
        std::fs::create_dir(p.join("alpha")).unwrap();
        std::fs::create_dir(p.join(".git")).unwrap();
        let names: Vec<(String, bool)> = list(p)
            .unwrap()
            .into_iter()
            .map(|e| (e.name, e.is_dir))
            .collect();
        assert_eq!(
            names,
            [
                ("alpha".into(), true),
                ("Zeta".into(), true),
                ("a.xlsx".into(), false),
                ("b9.FF".into(), false),
                ("b10.ff".into(), false),
                ("c.ods".into(), false),
                ("d.xls".into(), false),
            ]
        );
    }

    #[test]
    fn the_folder_setting_is_under_home_unless_absolute() {
        let home = Path::new("/home/u");
        assert_eq!(
            resolve_folder("", Some(home)),
            home.join(""),
            "home, at first"
        );
        assert_eq!(resolve_folder("Sheets", Some(home)), home.join("Sheets"));
        assert_eq!(resolve_folder("~/a/b", Some(home)), home.join("a/b"));
        assert_eq!(resolve_folder("~", Some(home)), home.join(""));
        assert_eq!(
            resolve_folder("/srv/x", Some(home)),
            PathBuf::from("/srv/x")
        );
    }

    #[test]
    fn a_typed_name_becomes_a_ff_file() {
        assert_eq!(new_file_name("budget").as_deref(), Some("budget.ff"));
        assert_eq!(new_file_name(" budget.ff ").as_deref(), Some("budget.ff"));
        assert_eq!(new_file_name("2026.q1").as_deref(), Some("2026.q1.ff"));
        assert_eq!(new_file_name(""), None);
        assert_eq!(new_file_name("a/b"), None);
        assert_eq!(new_file_name(".."), None);
    }
}
