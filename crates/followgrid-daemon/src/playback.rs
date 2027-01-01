//! A meeting's recorded audio as one WAV, readable by byte range for the player.

use crate::error::DaemonError;
use followgrid_audio::CaptureConfig;
use followgrid_domain::MeetingId;
use followgrid_store::{AudioCodec, FsBlobStore, StoreHandle};
use std::sync::Arc;

pub(crate) const HEADER_BYTES: u64 = 44;

pub const WAV_MIME: &str = "audio/wav";

/// Where a stored chunk sits in the track.
struct Part {
    start: u64,
    len: u64,
    hash: String,
}

/// The PCM chunks of a meeting laid out on its timeline; a stretch without a chunk is
/// silence. Chunks are read from the blob store only when a range asks for them.
pub struct MeetingAudio {
    blobs: Arc<FsBlobStore>,
    parts: Vec<Part>,
    data_len: u64,
    rate_hz: u32,
}

impl MeetingAudio {
    /// `None` when the meeting has no playable audio: nothing recorded, or only Opus, which
    /// this build cannot decode.
    pub(crate) fn open(
        store: &StoreHandle,
        blobs: Arc<FsBlobStore>,
        id: &MeetingId,
    ) -> Result<Option<Self>, DaemonError> {
        let rate_hz = CaptureConfig::default().sample_rate_hz;
        let bytes_per_ms = u64::from(rate_hz) * 2 / 1_000;
        let mut rows = store.list_audio_blobs(id)?;
        rows.retain(|b| b.codec == AudioCodec::PcmS16le);
        rows.sort_by_key(|b| b.start_ms);
        let mut parts: Vec<Part> = Vec::new();
        let mut data_len = 0;
        for row in rows {
            // Sample-aligned, and never over the previous chunk.
            let start =
                (u64::try_from(row.start_ms).unwrap_or(0) * bytes_per_ms).max(data_len) & !1;
            let len = row.size_bytes & !1;
            if len == 0 {
                continue;
            }
            data_len = start + len;
            parts.push(Part {
                start,
                len,
                hash: row.sha256,
            });
        }
        if parts.is_empty() {
            return Ok(None);
        }
        Ok(Some(Self {
            blobs,
            parts,
            data_len,
            rate_hz,
        }))
    }

    /// Size of the whole WAV file in bytes.
    #[must_use]
    pub fn len(&self) -> u64 {
        HEADER_BYTES + self.data_len
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        false
    }

    pub(crate) fn rate_hz(&self) -> u32 {
        self.rate_hz
    }

    fn header(&self) -> [u8; 44] {
        let data = u32::try_from(self.data_len).unwrap_or(u32::MAX);
        let riff = data.saturating_add(36);
        let byte_rate = self.rate_hz * 2;
        let mut h = [0u8; 44];
        h[0..4].copy_from_slice(b"RIFF");
        h[4..8].copy_from_slice(&riff.to_le_bytes());
        h[8..16].copy_from_slice(b"WAVEfmt ");
        h[16..20].copy_from_slice(&16u32.to_le_bytes());
        h[20..22].copy_from_slice(&1u16.to_le_bytes()); // PCM
        h[22..24].copy_from_slice(&1u16.to_le_bytes()); // mono
        h[24..28].copy_from_slice(&self.rate_hz.to_le_bytes());
        h[28..32].copy_from_slice(&byte_rate.to_le_bytes());
        h[32..34].copy_from_slice(&2u16.to_le_bytes()); // block align
        h[34..36].copy_from_slice(&16u16.to_le_bytes());
        h[36..40].copy_from_slice(b"data");
        h[40..44].copy_from_slice(&data.to_le_bytes());
        h
    }

    /// The bytes of the WAV in `start..end`; `end` may not pass [`MeetingAudio::len`].
    pub fn read(&self, start: u64, end: u64) -> Result<Vec<u8>, DaemonError> {
        if start > end || end > self.len() {
            return Err(DaemonError::InvalidArgument {
                field: "range",
                reason: "outside the audio".to_owned(),
            });
        }
        let mut out = Vec::with_capacity(usize::try_from(end - start).unwrap_or(0));
        if start < HEADER_BYTES {
            let header = self.header();
            let to = end.min(HEADER_BYTES);
            out.extend_from_slice(
                &header[usize::try_from(start).unwrap_or(0)..usize::try_from(to).unwrap_or(0)],
            );
        }
        let (from, to) = (
            start.max(HEADER_BYTES) - HEADER_BYTES,
            end.max(HEADER_BYTES) - HEADER_BYTES,
        );
        let mut cursor = from;
        for part in &self.parts {
            if cursor >= to {
                break;
            }
            let part_end = part.start + part.len;
            if part_end <= cursor {
                continue;
            }
            if part.start > cursor {
                let silence = part.start.min(to) - cursor;
                out.resize(out.len() + usize::try_from(silence).unwrap_or(0), 0);
                cursor += silence;
                if cursor >= to {
                    break;
                }
            }
            let chunk = self.blobs.get_blob(&part.hash)?;
            let wanted_from = usize::try_from(cursor - part.start).unwrap_or(0);
            let wanted_to = usize::try_from(part_end.min(to) - part.start).unwrap_or(0);
            // A blob shorter than its row says (corrupt or replaced) plays as silence.
            let available = chunk
                .get(wanted_from..wanted_to.min(chunk.len()))
                .unwrap_or_default();
            out.extend_from_slice(available);
            out.resize(out.len() + (wanted_to - wanted_from - available.len()), 0);
            cursor = part_end.min(to);
        }
        // Past the last chunk of the requested range there is nothing but the end of the file.
        out.resize(usize::try_from(end - start).unwrap_or(0), 0);
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use followgrid_domain::{Meeting, RetentionPolicy};
    use followgrid_store::AudioBlob;

    /// 96 bytes per millisecond at 48 kHz mono 16 bit.
    const MS: usize = 96;

    struct Fixture {
        _dir: tempfile::TempDir,
        store: StoreHandle,
        blobs: Arc<FsBlobStore>,
        id: MeetingId,
    }

    fn fixture() -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let store = StoreHandle::open_default(dir.path().join("db.sqlite")).unwrap();
        let id = MeetingId::new("m-1").unwrap();
        store
            .upsert_meeting(&Meeting::start(id.clone(), "t", 0, RetentionPolicy::Keep))
            .unwrap();
        let blobs = Arc::new(FsBlobStore::new(dir.path().join("data")));
        Fixture {
            _dir: dir,
            store,
            blobs,
            id,
        }
    }

    impl Fixture {
        /// A chunk of `ms` milliseconds starting at `start_ms`, every byte `fill`.
        fn chunk(&self, codec: AudioCodec, start_ms: i64, ms: i64, fill: u8) {
            let data = vec![fill; ms as usize * MS];
            let sha256 = self.blobs.put_blob(&data).unwrap();
            self.store
                .register_audio_blob(&AudioBlob {
                    meeting_id: self.id.clone(),
                    sha256,
                    size_bytes: data.len() as u64,
                    codec,
                    start_ms,
                    end_ms: start_ms + ms,
                    is_encrypted: false,
                    created_at_ms: 1,
                    last_accessed_ms: 1,
                })
                .unwrap();
        }

        fn open(&self) -> Option<MeetingAudio> {
            MeetingAudio::open(&self.store, Arc::clone(&self.blobs), &self.id).unwrap()
        }
    }

    #[test]
    fn the_header_describes_a_mono_48k_16_bit_track_of_the_right_size() {
        let f = fixture();
        f.chunk(AudioCodec::PcmS16le, 0, 10, 1);
        let audio = f.open().unwrap();
        assert_eq!(audio.len(), 44 + 10 * MS as u64);
        let h = audio.read(0, 44).unwrap();
        assert_eq!(&h[0..4], b"RIFF");
        assert_eq!(
            u32::from_le_bytes(h[4..8].try_into().unwrap()),
            36 + 10 * MS as u32
        );
        assert_eq!(u16::from_le_bytes(h[22..24].try_into().unwrap()), 1);
        assert_eq!(u32::from_le_bytes(h[24..28].try_into().unwrap()), 48_000);
        assert_eq!(u32::from_le_bytes(h[28..32].try_into().unwrap()), 96_000);
        assert_eq!(u16::from_le_bytes(h[34..36].try_into().unwrap()), 16);
        assert_eq!(
            u32::from_le_bytes(h[40..44].try_into().unwrap()),
            10 * MS as u32
        );
    }

    #[test]
    fn a_range_crossing_two_chunks_and_a_gap_reads_audio_then_silence() {
        let f = fixture();
        f.chunk(AudioCodec::PcmS16le, 0, 10, 1);
        f.chunk(AudioCodec::PcmS16le, 20, 10, 2);
        let audio = f.open().unwrap();
        assert_eq!(audio.len(), 44 + 30 * MS as u64);
        // From 5 ms to 25 ms of the track: half of chunk 1, the 10 ms gap, half of chunk 2.
        let start = 44 + 5 * MS as u64;
        let bytes = audio.read(start, start + 20 * MS as u64).unwrap();
        let expected: Vec<u8> = [vec![1; 5 * MS], vec![0; 10 * MS], vec![2; 5 * MS]].concat();
        assert_eq!(bytes, expected);
        // The whole file reads back as header plus data, and a range may straddle the header.
        assert_eq!(
            audio.read(0, audio.len()).unwrap().len() as u64,
            audio.len()
        );
        let across = audio.read(40, 48).unwrap();
        assert_eq!(&across[4..], &[1, 1, 1, 1]);
    }

    #[test]
    fn a_meeting_without_playable_audio_has_none() {
        let f = fixture();
        assert!(f.open().is_none());
        f.chunk(AudioCodec::Opus, 0, 10, 3);
        assert!(f.open().is_none());
    }

    #[test]
    fn a_range_past_the_end_is_refused() {
        let f = fixture();
        f.chunk(AudioCodec::PcmS16le, 0, 10, 1);
        let audio = f.open().unwrap();
        assert!(audio.read(0, audio.len() + 1).is_err());
        assert!(audio.read(10, 5).is_err());
        assert!(audio.read(audio.len(), audio.len()).unwrap().is_empty());
    }

    #[test]
    fn a_chunk_missing_from_the_blob_store_is_an_error() {
        let f = fixture();
        f.chunk(AudioCodec::PcmS16le, 0, 10, 1);
        let audio = f.open().unwrap();
        f.blobs.delete_blob(&audio.parts[0].hash).unwrap();
        assert!(audio.read(44, audio.len()).is_err());
        // The header does not need the blob.
        assert_eq!(audio.read(0, 4).unwrap(), b"RIFF");
    }
}
