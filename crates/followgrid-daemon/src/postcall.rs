//! Transcription of a finished call from its spooled channels, on a thread of its own.

use crate::error::DaemonWarning;
use crate::event_loop::{EventHub, Warnings};
use crate::index_job::IndexJob;
use crate::spool::Spool;
use crate::summary_job::SummaryJob;
use followgrid_domain::{Meeting, MeetingStatus, SttProvider, SttRequest};
use followgrid_protocol::{Event, Warning};
use followgrid_store::{Gc, StoreHandle};
use std::sync::Arc;

/// Audio sent per request: 10 minutes at 16 kHz, a 19.2 MB WAV, under common 25 MB limits.
const CHUNK_SAMPLES: usize = 10 * 60 * 16_000;
/// A chunk whose every sample is quieter than this is silence and is not sent.
const SILENCE: f32 = 1e-4;

pub(crate) struct PostCall {
    pub(crate) store: StoreHandle,
    pub(crate) gc: Gc,
    pub(crate) spool: Arc<Spool>,
    pub(crate) stt: Arc<dyn SttProvider>,
    pub(crate) hub: EventHub,
    pub(crate) warnings: Warnings,
    pub(crate) summary: SummaryJob,
    pub(crate) index: Option<IndexJob>,
}

impl PostCall {
    /// Uploads each channel, stores the segments, then marks the meeting ready. The spooled audio
    /// is removed whatever the outcome, so a failed upload leaves a meeting without a transcript
    /// (and, under `zero_audio`, with its audio kept) rather than raw channels on disk.
    pub(crate) fn run(self, mut meeting: Meeting) {
        let transcribed = match self.transcribe(&meeting) {
            Ok(()) => {
                if let Err(err) = self.gc.complete_transcription(&meeting.id) {
                    self.warn(DaemonWarning::Maintenance(err.to_string()));
                }
                true
            }
            Err(message) => {
                self.warn(DaemonWarning::Transcription(message));
                false
            }
        };
        if let Err(err) = self.spool.remove(&meeting.id) {
            self.warn(DaemonWarning::Maintenance(err.to_string()));
        }
        meeting.status = MeetingStatus::Ready;
        if let Err(err) = self.store.upsert_meeting(&meeting) {
            self.warn(DaemonWarning::Maintenance(err.to_string()));
        }
        if transcribed {
            if let Some(index) = &self.index {
                index.spawn(meeting.id.clone());
            }
            self.summary.spawn(meeting.id);
        }
    }

    fn transcribe(&self, meeting: &Meeting) -> Result<(), String> {
        let id = &meeting.id;
        for source in self.spool.channels(id) {
            let total = self
                .spool
                .len_samples(id, source)
                .map_err(|e| e.to_string())?;
            let mut start = 0;
            while start < total {
                let samples = self
                    .spool
                    .read(id, source, start, CHUNK_SAMPLES)
                    .map_err(|e| e.to_string())?;
                if samples.is_empty() {
                    break;
                }
                if samples.iter().any(|s| s.abs() >= SILENCE) {
                    let request = SttRequest {
                        meeting_id: id,
                        source,
                        offset_ms: i64::try_from(start / 16).unwrap_or(i64::MAX),
                        samples: &samples,
                    };
                    let segments = self.stt.transcribe(&request).map_err(|e| e.to_string())?;
                    if !segments.is_empty() {
                        self.store
                            .insert_segments(segments)
                            .map_err(|e| e.to_string())?;
                    }
                }
                start += samples.len() as u64;
            }
        }
        Ok(())
    }

    fn warn(&self, warning: DaemonWarning) {
        // Stored first: a client that reads the list on this event must find the warning in it.
        let event = Event::Warning(Warning::from(&warning));
        self.warnings.push(warning);
        self.hub.publish(&event);
    }
}
