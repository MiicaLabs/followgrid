//! A meeting's Markdown, and writing it as a new file in a folder the user picked.

use crate::docx::docx_of;
use crate::error::DaemonError;
use followgrid_domain::{
    Block, ExportOptions, Line, Meeting, MeetingId, MeetingSummary, build_document,
    export_file_name_as, lines_of, markdown_of, pdf_of, pdf_text,
};
use followgrid_protocol::ExportFormatDto;
use followgrid_store::MAX_PAGE_LIMIT;
use followgrid_store::StoreHandle;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

/// Names tried before giving up: the file, then ` (2)` to ` (99)`.
const MAX_NAMES: u32 = 99;

/// The meeting and its document under `options`; `NotFound` for an unknown meeting.
fn document(
    store: &StoreHandle,
    id: &MeetingId,
    options: &ExportOptions,
) -> Result<(Meeting, Vec<Block>), DaemonError> {
    let meeting = store
        .get_meeting(id)?
        .ok_or_else(|| DaemonError::NotFound {
            entity: "meeting",
            id: id.to_string(),
        })?;
    // A stored body this build cannot read costs the export its summary, not the rest.
    let summary = store
        .latest_summary(id)?
        .and_then(|stored| serde_json::from_str::<MeetingSummary>(&stored.content_json).ok());
    let notes = store.list_notes(id)?;
    let segments = store.list_segments(id)?;
    let cards = if options.actions {
        store.list_action_cards_page(id, MAX_PAGE_LIMIT, 0)?
    } else {
        Vec::new()
    };
    let blocks = build_document(
        &meeting,
        summary.as_ref(),
        &notes,
        &segments,
        &cards,
        options,
    );
    Ok((meeting, blocks))
}

/// The meeting and its Markdown; `NotFound` for an unknown meeting.
pub(crate) fn markdown(
    store: &StoreHandle,
    id: &MeetingId,
    options: &ExportOptions,
) -> Result<(Meeting, String), DaemonError> {
    let (meeting, blocks) = document(store, id, options)?;
    let text = markdown_of(&meeting, &blocks);
    Ok((meeting, text))
}

/// What the PDF or DOCX file of the meeting will say, line by line.
pub(crate) fn preview(
    store: &StoreHandle,
    id: &MeetingId,
    options: &ExportOptions,
    format: ExportFormatDto,
) -> Result<Vec<Line>, DaemonError> {
    let (_, blocks) = document(store, id, options)?;
    let mut lines = lines_of(&blocks);
    if format == ExportFormatDto::Pdf {
        for line in &mut lines {
            line.text = pdf_text(&line.text);
        }
    }
    Ok(lines)
}

/// The file name and bytes of the meeting in `format`.
pub(crate) fn file(
    store: &StoreHandle,
    id: &MeetingId,
    options: &ExportOptions,
    format: ExportFormatDto,
) -> Result<(String, Vec<u8>), DaemonError> {
    let (meeting, blocks) = document(store, id, options)?;
    let (extension, bytes) = match format {
        ExportFormatDto::Md => ("md", markdown_of(&meeting, &blocks).into_bytes()),
        ExportFormatDto::Pdf => ("pdf", pdf_of(&meeting.title, &blocks)),
        ExportFormatDto::Docx => ("docx", docx_of(&blocks)),
    };
    Ok((export_file_name_as(&meeting, extension), bytes))
}

/// Writes `bytes` to `dir/file_name`, or to `dir/<name> (2).<ext>` and so on when the name is taken.
/// An existing file is never opened for writing, and `dir` must already exist.
pub(crate) fn write_new(dir: &Path, file_name: &str, bytes: &[u8]) -> Result<PathBuf, DaemonError> {
    let (stem, extension) = file_name.rsplit_once('.').unwrap_or((file_name, ""));
    let dot = if extension.is_empty() { "" } else { "." };
    for n in 1..=MAX_NAMES {
        let path = if n == 1 {
            dir.join(file_name)
        } else {
            dir.join(format!("{stem} ({n}){dot}{extension}"))
        };
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                if let Err(error) = file.write_all(bytes) {
                    drop(file);
                    // Do not leave half a file behind under the name just claimed.
                    let _ = fs::remove_file(&path);
                    return Err(error.into());
                }
                return Ok(path);
            }
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error.into()),
        }
    }
    Err(DaemonError::InvalidArgument {
        field: "folder",
        reason: format!("{MAX_NAMES} files already have this name"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_taken_name_gets_a_number_and_the_first_file_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let first = write_new(dir.path(), "2023-11-14 Weekly.md", b"one").unwrap();
        let second = write_new(dir.path(), "2023-11-14 Weekly.md", b"two").unwrap();
        let third = write_new(dir.path(), "2023-11-14 Weekly.md", b"three").unwrap();
        assert_eq!(first, dir.path().join("2023-11-14 Weekly.md"));
        assert_eq!(second, dir.path().join("2023-11-14 Weekly (2).md"));
        assert_eq!(third, dir.path().join("2023-11-14 Weekly (3).md"));
        assert_eq!(fs::read_to_string(first).unwrap(), "one");
        assert_eq!(fs::read_to_string(second).unwrap(), "two");
    }

    #[test]
    fn a_missing_folder_is_an_error_and_nothing_is_created() {
        let dir = tempfile::tempdir().unwrap();
        let gone = dir.path().join("gone");
        assert!(matches!(
            write_new(&gone, "x.md", b"text"),
            Err(DaemonError::Io(_))
        ));
        assert!(!gone.exists());
    }

    #[test]
    fn running_out_of_names_is_an_error_not_an_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        for _ in 0..MAX_NAMES {
            write_new(dir.path(), "x.md", b"old").unwrap();
        }
        assert!(write_new(dir.path(), "x.md", b"new").is_err());
        assert!(
            fs::read_dir(dir.path())
                .unwrap()
                .all(|e| fs::read_to_string(e.unwrap().path()).unwrap() == "old")
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_symlink_in_the_way_is_not_followed() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("target.txt");
        fs::write(&target, "keep").unwrap();
        std::os::unix::fs::symlink(&target, dir.path().join("x.md")).unwrap();
        let written = write_new(dir.path(), "x.md", b"new").unwrap();
        assert_eq!(written, dir.path().join("x (2).md"));
        assert_eq!(fs::read_to_string(target).unwrap(), "keep");
    }
}
