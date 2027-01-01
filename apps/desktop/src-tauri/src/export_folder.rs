//! The folder of the last successful export, kept in the shell's own config folder so the
//! webview never names a path: it can only ask for "the last folder".

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const FILE: &str = "export-folder.txt";

/// The remembered folder, when one was saved and still exists as a directory.
pub fn read(config_dir: &Path) -> Option<PathBuf> {
    let text = fs::read_to_string(config_dir.join(FILE)).ok()?;
    let folder = PathBuf::from(text.trim_end_matches(['\n', '\r']));
    folder.is_dir().then_some(folder)
}

/// Remembers `folder`; the config folder is created when it is missing.
pub fn write(config_dir: &Path, folder: &Path) -> io::Result<()> {
    fs::create_dir_all(config_dir)?;
    fs::write(config_dir.join(FILE), folder.to_string_lossy().as_bytes())
}

/// The name a folder is shown under in the dialog: its last component, never the whole path.
pub fn display_name(folder: &Path) -> Option<String> {
    folder
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_folder_reads_back_and_a_missing_file_reads_as_none() {
        let config = tempfile::tempdir().unwrap();
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(read(config.path()), None);
        write(config.path(), folder.path()).unwrap();
        assert_eq!(read(config.path()).as_deref(), Some(folder.path()));
    }

    #[test]
    fn a_folder_that_is_gone_or_a_file_reads_as_none() {
        let config = tempfile::tempdir().unwrap();
        let folder = tempfile::tempdir().unwrap();
        write(config.path(), &folder.path().join("gone")).unwrap();
        assert_eq!(read(config.path()), None);
        let file = folder.path().join("a.txt");
        fs::write(&file, "x").unwrap();
        write(config.path(), &file).unwrap();
        assert_eq!(read(config.path()), None);
    }

    #[test]
    fn writing_creates_the_config_folder_and_the_name_is_the_last_component() {
        let root = tempfile::tempdir().unwrap();
        let config = root.path().join("new").join("config");
        write(&config, root.path()).unwrap();
        assert!(config.join(FILE).is_file());
        assert_eq!(
            display_name(Path::new("/Users/me/Documents/Notes")).as_deref(),
            Some("Notes")
        );
    }
}
