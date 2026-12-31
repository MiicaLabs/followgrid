//! Per-channel audio waiting for its transcription.
//!
//! The recorded track mixes both channels, so each call keeps each channel here as raw 16 kHz
//! mono signed 16-bit little-endian samples, one file per channel, positioned by offset from
//! the start of the recording. The files stay until the transcript is published, so a call
//! that could not be transcribed can be later; they also go with the meeting and with its
//! audio retention.

use followgrid_audio::{EchoMask, Loudness};
use followgrid_domain::{
    AudioSource, DomainError, MeetingId, Result as DomainResult, SampleReader,
};
use followgrid_os::create_private_dir;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::PathBuf;

/// Samples per millisecond at the speech rate (16 kHz).
const SAMPLES_PER_MS: u64 = 16;
const BYTES_PER_SAMPLE: u64 = 2;
/// Samples held at a time while a channel is measured (10 s).
const LOUDNESS_BLOCK: usize = 160_000;

const CHANNELS: [(AudioSource, &str); 2] = [
    (AudioSource::Mic, "mic.pcm"),
    (AudioSource::System, "system.pcm"),
];

pub(crate) struct Spool {
    root: PathBuf,
}

impl Spool {
    pub(crate) fn new(root: PathBuf) -> Self {
        Self { root }
    }

    fn file(&self, id: &MeetingId, source: AudioSource) -> PathBuf {
        let name = CHANNELS
            .iter()
            .find(|(s, _)| *s == source)
            .map_or("other.pcm", |(_, n)| n);
        self.root.join(id.as_str()).join(name)
    }

    /// Writes `samples` at `offset_ms`; a gap before it becomes silence. Audio that would land
    /// before the end of the file (a block boundary that is not a whole millisecond) is appended
    /// instead, so nothing already written is overwritten.
    pub(crate) fn write(
        &self,
        id: &MeetingId,
        source: AudioSource,
        offset_ms: i64,
        samples: &[f32],
    ) -> io::Result<()> {
        let path = self.file(id, source);
        if let Some(dir) = path.parent() {
            create_private_dir(&self.root)?;
            create_private_dir(dir)?;
        }
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path)?;
        let len = file.metadata()?.len();
        let wanted = u64::try_from(offset_ms).unwrap_or(0) * SAMPLES_PER_MS * BYTES_PER_SAMPLE;
        let at = wanted.max(len);
        if at > len {
            file.set_len(at)?;
        }
        file.seek(SeekFrom::Start(at))?;
        let mut bytes = Vec::with_capacity(samples.len() * 2);
        for sample in samples {
            let pcm = (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16;
            bytes.extend_from_slice(&pcm.to_le_bytes());
        }
        file.write_all(&bytes)
    }

    /// Channels that have audio, in a fixed order.
    pub(crate) fn channels(&self, id: &MeetingId) -> Vec<AudioSource> {
        CHANNELS
            .iter()
            .filter(|(s, _)| self.file(id, *s).is_file())
            .map(|(s, _)| *s)
            .collect()
    }

    pub(crate) fn len_samples(&self, id: &MeetingId, source: AudioSource) -> io::Result<u64> {
        Ok(fs::metadata(self.file(id, source))?.len() / BYTES_PER_SAMPLE)
    }

    /// Up to `count` samples from sample `start`.
    pub(crate) fn read(
        &self,
        id: &MeetingId,
        source: AudioSource,
        start: u64,
        count: usize,
    ) -> io::Result<Vec<f32>> {
        let mut file = File::open(self.file(id, source))?;
        file.seek(SeekFrom::Start(start * BYTES_PER_SAMPLE))?;
        let mut bytes = Vec::new();
        file.take(count as u64 * BYTES_PER_SAMPLE)
            .read_to_end(&mut bytes)?;
        Ok(bytes
            .chunks_exact(2)
            .map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32_768.0)
            .collect())
    }

    /// What the microphone only heard from the speakers. Empty unless both channels were kept.
    pub(crate) fn echo(&self, id: &MeetingId) -> io::Result<EchoMask> {
        if self.channels(id).len() < CHANNELS.len() {
            return Ok(EchoMask::default());
        }
        Ok(EchoMask::new(
            &self.loudness(id, AudioSource::Mic)?,
            &self.loudness(id, AudioSource::System)?,
        ))
    }

    fn loudness(&self, id: &MeetingId, source: AudioSource) -> io::Result<Loudness> {
        let mut loudness = Loudness::default();
        let mut start = 0;
        loop {
            let block = self.read(id, source, start, LOUDNESS_BLOCK)?;
            if block.is_empty() {
                return Ok(loudness);
            }
            loudness.push(&block);
            start += block.len() as u64;
        }
    }

    /// Removes one meeting's files; nothing to remove is not an error.
    pub(crate) fn remove(&self, id: &MeetingId) -> io::Result<()> {
        match fs::remove_dir_all(self.root.join(id.as_str())) {
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }

    /// Removes every meeting's files that `keep` refuses; a name that is not a meeting id goes.
    pub(crate) fn retain(&self, keep: impl Fn(&MeetingId) -> bool) -> io::Result<()> {
        let entries = match fs::read_dir(&self.root) {
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
            other => other?,
        };
        for entry in entries {
            let entry = entry?;
            let kept = entry
                .file_name()
                .to_str()
                .and_then(|name| MeetingId::new(name).ok())
                .is_some_and(|id| keep(&id));
            if !kept {
                let path = entry.path();
                if path.is_dir() {
                    fs::remove_dir_all(path)?;
                } else {
                    fs::remove_file(path)?;
                }
            }
        }
        Ok(())
    }
}

/// One spooled channel as a pull source for the chunker.
pub(crate) struct SpoolReader<'a> {
    pub(crate) spool: &'a Spool,
    pub(crate) id: &'a MeetingId,
    pub(crate) source: AudioSource,
    /// What to leave out of the channel; empty for all but the microphone.
    pub(crate) echo: EchoMask,
}

impl SampleReader for SpoolReader<'_> {
    fn read(&mut self, start: u64, max: usize) -> DomainResult<Vec<f32>> {
        let mut samples = self
            .spool
            .read(self.id, self.source, start, max)
            .map_err(|err| DomainError::Storage(format!("spool read failed: {err}")))?;
        self.echo.apply(start, &mut samples);
        Ok(samples)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spool() -> (tempfile::TempDir, Spool, MeetingId) {
        let dir = tempfile::tempdir().unwrap();
        let spool = Spool::new(dir.path().join("spool"));
        (dir, spool, MeetingId::new("m1").unwrap())
    }

    #[test]
    fn blocks_are_stored_back_to_back_per_channel() {
        let (_dir, spool, id) = spool();
        spool
            .write(&id, AudioSource::Mic, 0, &[0.5; 16_000])
            .unwrap();
        spool
            .write(&id, AudioSource::Mic, 1_000, &[-0.5; 16_000])
            .unwrap();
        spool
            .write(&id, AudioSource::System, 0, &[0.25; 160])
            .unwrap();

        assert_eq!(spool.channels(&id), [AudioSource::Mic, AudioSource::System]);
        assert_eq!(spool.len_samples(&id, AudioSource::Mic).unwrap(), 32_000);
        assert_eq!(spool.len_samples(&id, AudioSource::System).unwrap(), 160);
        let mic = spool.read(&id, AudioSource::Mic, 15_999, 3).unwrap();
        assert_eq!(mic.len(), 3);
        assert!((mic[0] - 0.5).abs() < 1e-3 && (mic[1] + 0.5).abs() < 1e-3);
        // Reading past the end returns what exists.
        assert_eq!(
            spool.read(&id, AudioSource::Mic, 31_999, 10).unwrap().len(),
            1
        );
    }

    #[test]
    fn a_gap_is_filled_with_silence_and_an_overlap_is_appended() {
        let (_dir, spool, id) = spool();
        spool.write(&id, AudioSource::Mic, 0, &[0.5; 160]).unwrap();
        // 100 ms of audio is missing: it becomes silence.
        spool
            .write(&id, AudioSource::Mic, 110, &[0.5; 160])
            .unwrap();
        assert_eq!(
            spool.len_samples(&id, AudioSource::Mic).unwrap(),
            160 + 1_600 + 160
        );
        let gap = spool.read(&id, AudioSource::Mic, 160, 1_600).unwrap();
        assert!(gap.iter().all(|s| *s == 0.0));
        // An offset behind the end of the file does not overwrite what is there.
        spool.write(&id, AudioSource::Mic, 5, &[0.5; 160]).unwrap();
        assert_eq!(
            spool.len_samples(&id, AudioSource::Mic).unwrap(),
            160 + 1_600 + 160 + 160
        );
    }

    #[test]
    fn remove_and_sweep_delete_the_files_and_tolerate_none() {
        let (_dir, spool, id) = spool();
        spool.remove(&id).unwrap();
        spool.retain(|_| false).unwrap();

        let other = MeetingId::new("m2").unwrap();
        spool.write(&id, AudioSource::Mic, 0, &[0.1; 16]).unwrap();
        spool
            .write(&other, AudioSource::Mic, 0, &[0.1; 16])
            .unwrap();
        spool.remove(&id).unwrap();
        assert!(spool.channels(&id).is_empty());
        assert_eq!(spool.channels(&other), [AudioSource::Mic]);
        spool.retain(|id| *id == other).unwrap();
        assert_eq!(spool.channels(&other), [AudioSource::Mic]);
        spool.retain(|_| false).unwrap();
        assert!(spool.channels(&other).is_empty());
    }

    #[test]
    fn the_reader_returns_what_the_spool_holds_from_any_position() {
        let (_dir, spool, id) = spool();
        spool
            .write(&id, AudioSource::System, 0, &[0.5; 320])
            .unwrap();
        let mut reader = SpoolReader {
            spool: &spool,
            id: &id,
            source: AudioSource::System,
            echo: EchoMask::default(),
        };
        assert_eq!(reader.read(0, 100).unwrap().len(), 100);
        assert_eq!(reader.read(300, 100).unwrap().len(), 20);
        assert!(reader.read(320, 100).unwrap().is_empty());
    }
}
