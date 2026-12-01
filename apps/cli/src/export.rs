//! `followgrid export`: a meeting as Markdown, read straight from the database.

use followgrid_domain::{MeetingId, MeetingSummary, render_markdown};
use followgrid_store::ReadOnlyStore;

/// The Markdown the desktop app copies for `meeting_id`.
pub fn markdown(store: &ReadOnlyStore, meeting_id: &str) -> Result<String, String> {
    let id = MeetingId::new(meeting_id).map_err(|err| err.to_string())?;
    let read = |err: followgrid_store::StoreError| format!("cannot read the meeting: {err}");
    let meeting = store
        .get_meeting(&id)
        .map_err(read)?
        .ok_or_else(|| format!("no meeting {id}"))?;
    // A stored body this build cannot read costs the export its summary, not the rest.
    let summary = store
        .latest_summary(&id)
        .map_err(read)?
        .and_then(|stored| serde_json::from_str::<MeetingSummary>(&stored.content_json).ok());
    let notes = store.list_notes(&id).map_err(read)?;
    let segments = store.list_segments(&id).map_err(read)?;
    Ok(render_markdown(
        &meeting,
        summary.as_ref(),
        &notes,
        &segments,
    ))
}

#[cfg(test)]
mod tests;
