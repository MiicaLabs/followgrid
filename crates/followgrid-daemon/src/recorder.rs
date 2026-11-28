//! Saves a meeting's audio: mixes both sources into one mono track, encodes it and writes
//! each chunk to the blob store as it fills, so a crash loses at most the last chunk.

use followgrid_audio::{
    CaptureConfig, EncodedChunk, EncoderConfig, RecordingEncoder, TimelineMixer,
};
use followgrid_domain::{AudioSource, Clock, MeetingId};
use followgrid_store::{AudioBlob, AudioCodec, FsBlobStore, StoreHandle};
use std::sync::Arc;

/// 30 s of 20 ms frames per stored blob.
const FRAMES_PER_CHUNK: usize = 1_500;
/// How far behind the newest source time is held back for the other source to catch up.
const MIX_LAG_MS: u64 = 1_000;

pub(crate) struct Recorder {
    mixer: TimelineMixer,
    encoder: RecordingEncoder,
    frame_samples: usize,
    out: Output,
}

/// Where finished chunks go.
struct Output {
    blobs: Arc<FsBlobStore>,
    store: StoreHandle,
    clock: Arc<dyn Clock>,
    meeting_id: MeetingId,
    /// Offset of the next chunk from the start of the recording.
    next_start_ms: i64,
}

fn lane(source: AudioSource) -> usize {
    match source {
        AudioSource::Mic => 0,
        AudioSource::System => 1,
    }
}

impl Recorder {
    pub(crate) fn new(
        config: CaptureConfig,
        blobs: Arc<FsBlobStore>,
        store: StoreHandle,
        clock: Arc<dyn Clock>,
        meeting_id: MeetingId,
    ) -> Result<Self, String> {
        let encoding = EncoderConfig {
            sample_rate_hz: config.sample_rate_hz,
            frame_samples: config.frame_samples,
            ..EncoderConfig::default()
        };
        let lag = u64::from(config.sample_rate_hz) * MIX_LAG_MS / 1_000;
        Ok(Self {
            mixer: TimelineMixer::new(config.frame_samples, lag),
            encoder: RecordingEncoder::pcm(encoding, FRAMES_PER_CHUNK)
                .map_err(|e| e.to_string())?,
            frame_samples: config.frame_samples,
            out: Output {
                blobs,
                store,
                clock,
                meeting_id,
                next_start_ms: 0,
            },
        })
    }

    pub(crate) fn push(
        &mut self,
        source: AudioSource,
        start_sample: u64,
        samples: &[f32],
    ) -> Result<(), String> {
        let frames = self.mixer.push(lane(source), start_sample, samples);
        self.encode(&frames)
    }

    /// Writes everything mixed so far; used when capture pauses.
    pub(crate) fn flush(&mut self) -> Result<(), String> {
        let frames = self.mixer.flush();
        self.encode(&frames)
    }

    pub(crate) fn finish(mut self) -> Result<(), String> {
        let frames = self.mixer.finish();
        let mut out = self.out;
        for frame in frames.chunks_exact(self.frame_samples) {
            if let Some(chunk) = self.encoder.push_frame(frame).map_err(|e| e.to_string())? {
                out.write(&chunk)?;
            }
        }
        let (tail, _) = self.encoder.finish().map_err(|e| e.to_string())?;
        tail.map_or(Ok(()), |chunk| out.write(&chunk))
    }

    fn encode(&mut self, frames: &[f32]) -> Result<(), String> {
        for frame in frames.chunks_exact(self.frame_samples) {
            if let Some(chunk) = self.encoder.push_frame(frame).map_err(|e| e.to_string())? {
                self.out.write(&chunk)?;
            }
        }
        Ok(())
    }
}

impl Output {
    fn write(&mut self, chunk: &EncodedChunk) -> Result<(), String> {
        let start_ms = self.next_start_ms;
        let end_ms = start_ms + i64::try_from(chunk.duration_ms).unwrap_or(i64::MAX - start_ms);
        self.next_start_ms = end_ms;
        // Digital silence is not stored: the gap between rows says as much, and identical
        // chunks would collapse onto one row.
        if chunk.data.iter().all(|b| *b == 0) {
            return Ok(());
        }
        let sha256 = self
            .blobs
            .put_blob(&chunk.data)
            .map_err(|e| e.to_string())?;
        let now = self.clock.now_ms();
        self.store
            .register_audio_blob(&AudioBlob {
                meeting_id: self.meeting_id.clone(),
                sha256,
                size_bytes: chunk.data.len() as u64,
                codec: AudioCodec::parse(chunk.codec).map_err(|e| e.to_string())?,
                start_ms,
                end_ms,
                is_encrypted: self.blobs.is_encrypting(),
                created_at_ms: now,
                last_accessed_ms: now,
            })
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::FakeClock;
    use followgrid_domain::{Meeting, RetentionPolicy};

    const RATE: usize = 48_000;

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

    fn recorder(f: &Fixture, blobs: Arc<FsBlobStore>) -> Recorder {
        Recorder::new(
            CaptureConfig::default(),
            blobs,
            f.store.clone(),
            FakeClock::new(1_000),
            f.id.clone(),
        )
        .unwrap()
    }

    /// A tone that never repeats exactly, so no two chunks share a hash.
    fn tone(from: usize, seconds: usize) -> Vec<f32> {
        (from..from + seconds * RATE)
            .map(|i| (i as f32 * 0.001).sin() * 0.5)
            .collect()
    }

    fn pcm(samples: &[f32]) -> Vec<u8> {
        samples
            .iter()
            .flat_map(|s| ((s.clamp(-1.0, 1.0) * 32_767.0).round() as i16).to_le_bytes())
            .collect()
    }

    #[test]
    fn chunks_are_registered_in_order_and_hold_the_audio() {
        let f = fixture();
        let mut rec = recorder(&f, f.blobs.clone());
        let audio = tone(0, 70);
        for (i, second) in audio.chunks(RATE).enumerate() {
            rec.push(AudioSource::Mic, (i * RATE) as u64, second)
                .unwrap();
            rec.push(AudioSource::System, (i * RATE) as u64, &vec![0.0; RATE])
                .unwrap();
        }
        rec.finish().unwrap();

        let rows = f.store.list_audio_blobs(&f.id).unwrap();
        let spans: Vec<_> = rows.iter().map(|r| (r.start_ms, r.end_ms)).collect();
        assert_eq!(spans, [(0, 30_000), (30_000, 60_000), (60_000, 70_000)]);
        assert!(rows.iter().all(|r| r.codec == AudioCodec::PcmS16le));
        let stored: Vec<u8> = rows
            .iter()
            .flat_map(|r| f.blobs.get_blob(&r.sha256).unwrap())
            .collect();
        assert_eq!(stored, pcm(&audio));
    }

    #[test]
    fn silence_is_not_stored_and_later_rows_keep_their_offsets() {
        let f = fixture();
        let mut rec = recorder(&f, f.blobs.clone());
        let mut audio = tone(0, 30);
        audio.extend(vec![0.0; 30 * RATE]);
        audio.extend(tone(60 * RATE, 30));
        for (i, second) in audio.chunks(RATE).enumerate() {
            rec.push(AudioSource::Mic, (i * RATE) as u64, second)
                .unwrap();
        }
        rec.finish().unwrap();

        let rows = f.store.list_audio_blobs(&f.id).unwrap();
        let spans: Vec<_> = rows.iter().map(|r| (r.start_ms, r.end_ms)).collect();
        assert_eq!(spans, [(0, 30_000), (60_000, 90_000)]);
    }

    #[test]
    fn a_failed_write_is_an_error_and_registers_nothing() {
        let f = fixture();
        // A blob root that sits below a regular file cannot be created.
        let file = f._dir.path().join("not-a-dir");
        std::fs::write(&file, b"x").unwrap();
        let mut rec = recorder(&f, Arc::new(FsBlobStore::new(file.join("data"))));
        let audio = tone(0, 31);
        let failed = audio
            .chunks(RATE)
            .enumerate()
            .map(|(i, s)| rec.push(AudioSource::Mic, (i * RATE) as u64, s))
            .find(Result::is_err);
        assert!(failed.is_some());
        assert!(f.store.list_audio_blobs(&f.id).unwrap().is_empty());
    }
}
