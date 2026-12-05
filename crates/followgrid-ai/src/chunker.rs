//! Cuts a channel into chunks of about 30 s at its pauses: a pure planner that groups speech
//! spans, a Silero-based streaming chunker, the VAD file shipped inside the app, and a fake
//! chunker for tests.

use crate::error::AiError;
use crate::stt::{VAD_BUFFER_SECONDS, VadConfig, in_windows, probe_vad, vad_model_config};
use followgrid_domain::{Chunk, Chunker, Result as DomainResult, SampleReader};
use sherpa_onnx::{VadModelConfig, VoiceActivityDetector};
use std::fs;
use std::io;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

const RATE: u64 = 16_000;
/// A chunk closes once adding the next speech span would pass this length.
const TARGET: u64 = 30 * RATE;
/// A chunk never grows past this.
const MAX: u64 = 40 * RATE;
/// A chunk shorter than this keeps growing (up to `MAX`) instead of closing.
const MIN: u64 = 5 * RATE;
/// Samples read and fed to the VAD at a time (10 s): the bound on what is held in memory.
pub const READ_WINDOW: usize = 10 * RATE as usize;

/// Half-open range of sample indexes.
pub type Span = (u64, u64);

/// Groups speech spans, in order, into chunk ranges. One chunk is held back so a short tail can
/// be merged into it.
#[derive(Debug, Default)]
pub struct ChunkPlanner {
    held: Option<Span>,
    current: Option<Span>,
}

impl ChunkPlanner {
    /// Adds the next speech span; returns a chunk range once it is final.
    pub fn push(&mut self, span: Span) -> Option<Span> {
        let Some(current) = self.current else {
            self.current = Some(span);
            return None;
        };
        let extent = span.1.saturating_sub(current.0);
        let length = current.1.saturating_sub(current.0);
        if extent > MAX || (extent > TARGET && length >= MIN) {
            self.current = Some(span);
            return self.held.replace(current);
        }
        self.current = Some((current.0, span.1));
        None
    }

    /// The ranges still pending once the channel ended. A tail under 5 s joins the previous
    /// chunk when the result stays under 40 s.
    pub fn finish(&mut self) -> Vec<Span> {
        match (self.held.take(), self.current.take()) {
            (Some(held), Some(tail))
                if tail.1 - tail.0 < MIN && tail.1.saturating_sub(held.0) <= MAX =>
            {
                vec![(held.0, tail.1)]
            }
            (held, tail) => held.into_iter().chain(tail).collect(),
        }
    }
}

/// Reads exactly `len` samples from `start` unless the channel ends first.
fn read_range(reader: &mut dyn SampleReader, start: u64, len: u64) -> DomainResult<Vec<f32>> {
    let mut samples = Vec::new();
    while (samples.len() as u64) < len {
        let want = usize::try_from(len - samples.len() as u64).unwrap_or(usize::MAX);
        let block = reader.read(start + samples.len() as u64, want)?;
        if block.is_empty() {
            break;
        }
        samples.extend(block);
    }
    Ok(samples)
}

/// Silero VAD finds the speech runs as the channel streams by; the planner groups them.
pub struct SherpaChunker {
    vad: VadModelConfig,
}

impl SherpaChunker {
    /// Fails now when the VAD file cannot be loaded.
    pub fn new(vad_file: &Path, config: &VadConfig) -> Result<Self, AiError> {
        config.validate()?;
        let vad = vad_model_config(vad_file, config)?;
        probe_vad(&vad)?;
        Ok(Self { vad })
    }
}

impl Chunker for SherpaChunker {
    fn run(
        &self,
        reader: &mut dyn SampleReader,
        from: u64,
        emit: &mut dyn FnMut(Chunk) -> DomainResult<ControlFlow<()>>,
    ) -> DomainResult<()> {
        // One detector per run: its state never carries speech from another channel.
        let vad = VoiceActivityDetector::create(&self.vad, VAD_BUFFER_SECONDS)
            .ok_or(AiError::Runtime("the VAD rejected its model file"))?;
        let mut planner = ChunkPlanner::default();
        let mut position = from;
        let mut cut =
            |reader: &mut dyn SampleReader, span: Span| -> DomainResult<ControlFlow<()>> {
                let samples = read_range(reader, span.0, span.1 - span.0)?;
                emit(Chunk {
                    start_sample: span.0,
                    samples,
                })
            };
        loop {
            let block = reader.read(position, READ_WINDOW)?;
            let done = block.is_empty();
            if done {
                vad.flush();
            } else {
                position += block.len() as u64;
                in_windows(&block, |window| vad.accept_waveform(window));
            }
            // Popping what is finished keeps the detector's queue short for any length.
            while let Some(run) = vad.front() {
                let start = from + u64::try_from(run.start()).unwrap_or(0);
                let end = start + run.samples().len() as u64;
                drop(run);
                vad.pop();
                if let Some(span) = planner.push((start, end))
                    && cut(reader, span)?.is_break()
                {
                    return Ok(());
                }
            }
            if done {
                break;
            }
        }
        for span in planner.finish() {
            if cut(reader, span)?.is_break() {
                break;
            }
        }
        Ok(())
    }
}

/// Cuts every `chunk_samples` with no VAD; for tests of the code that consumes chunks.
#[derive(Debug, Clone, Copy)]
pub struct FakeChunker {
    pub chunk_samples: usize,
}

impl Chunker for FakeChunker {
    fn run(
        &self,
        reader: &mut dyn SampleReader,
        from: u64,
        emit: &mut dyn FnMut(Chunk) -> DomainResult<ControlFlow<()>>,
    ) -> DomainResult<()> {
        let mut position = from;
        loop {
            let samples = read_range(reader, position, self.chunk_samples as u64)?;
            if samples.is_empty() {
                return Ok(());
            }
            let start_sample = position;
            position += samples.len() as u64;
            if emit(Chunk {
                start_sample,
                samples,
            })?
            .is_break()
            {
                return Ok(());
            }
        }
    }
}

/// The Silero VAD model, shipped with the app so it never depends on an installed model.
const SILERO_VAD: &[u8] = include_bytes!("../assets/silero_vad.onnx");
const SILERO_VAD_FILE: &str = "silero_vad.onnx";

/// Makes the embedded VAD file available under `dir` (the runtime loads a path, not bytes);
/// rewritten when absent or different, left alone otherwise.
pub fn ensure_vad_file(dir: &Path) -> io::Result<PathBuf> {
    write_if_different(dir, SILERO_VAD_FILE, SILERO_VAD)
}

fn write_if_different(dir: &Path, name: &str, bytes: &[u8]) -> io::Result<PathBuf> {
    let path = dir.join(name);
    if fs::read(&path).is_ok_and(|current| current == bytes) {
        return Ok(path);
    }
    fs::create_dir_all(dir)?;
    // A rename keeps a half-written file from ever being read as the model.
    let tmp = dir.join(format!("{name}.tmp"));
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, &path)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: u64 = RATE;

    fn plan(spans: &[Span]) -> Vec<Span> {
        let mut planner = ChunkPlanner::default();
        let mut out: Vec<Span> = spans.iter().filter_map(|s| planner.push(*s)).collect();
        out.extend(planner.finish());
        out
    }

    #[test]
    fn no_spans_make_no_chunks() {
        assert!(plan(&[]).is_empty());
    }

    #[test]
    fn one_short_span_is_one_chunk() {
        assert_eq!(plan(&[(S, 2 * S)]), vec![(S, 2 * S)]);
    }

    #[test]
    fn a_span_of_exactly_thirty_seconds_stays_whole() {
        assert_eq!(plan(&[(0, 30 * S)]), vec![(0, 30 * S)]);
    }

    #[test]
    fn many_short_spans_group_up_to_the_target() {
        let spans: Vec<Span> = (0..20).map(|i| (i * 4 * S, i * 4 * S + 3 * S)).collect();
        let chunks = plan(&spans);
        assert!(chunks.len() > 1);
        assert!(chunks.iter().all(|c| c.1 - c.0 <= MAX));
        // Every span sits inside exactly one chunk, in order.
        for span in &spans {
            let hits = chunks
                .iter()
                .filter(|c| c.0 <= span.0 && span.1 <= c.1)
                .count();
            assert_eq!(hits, 1);
        }
        assert!(chunks.windows(2).all(|w| w[0].1 <= w[1].0));
    }

    #[test]
    fn a_gap_longer_than_the_target_cuts_there() {
        let chunks = plan(&[(0, 10 * S), (100 * S, 110 * S)]);
        assert_eq!(chunks, vec![(0, 10 * S), (100 * S, 110 * S)]);
    }

    #[test]
    fn a_short_tail_joins_the_previous_chunk_when_it_fits() {
        // 28 s + a 2 s tail starting 3 s later: 33 s total, under 40 s.
        let chunks = plan(&[(0, 28 * S), (31 * S, 33 * S)]);
        assert_eq!(chunks, vec![(0, 33 * S)]);
    }

    #[test]
    fn a_short_tail_that_would_pass_the_maximum_stays_apart() {
        let chunks = plan(&[(0, 29 * S), (45 * S, 47 * S)]);
        assert_eq!(chunks, vec![(0, 29 * S), (45 * S, 47 * S)]);
    }

    #[test]
    fn a_group_shorter_than_the_minimum_keeps_growing() {
        // 3 s then 28 s later would pass the target, but 3 s < 5 s so it grows (extent 33 s).
        let chunks = plan(&[(0, 3 * S), (30 * S, 33 * S)]);
        assert_eq!(chunks, vec![(0, 33 * S)]);
    }

    struct Pcm(Vec<f32>);

    impl SampleReader for Pcm {
        fn read(&mut self, start: u64, max: usize) -> DomainResult<Vec<f32>> {
            let start = usize::try_from(start).unwrap().min(self.0.len());
            Ok(self.0[start..(start + max).min(self.0.len())].to_vec())
        }
    }

    #[test]
    fn the_fake_chunker_cuts_at_absolute_positions_from_the_resume_point() {
        let mut reader = Pcm((0..25).map(|i| i as f32).collect());
        let mut seen = Vec::new();
        FakeChunker { chunk_samples: 10 }
            .run(&mut reader, 5, &mut |c| {
                seen.push((c.start_sample, c.samples.len()));
                Ok(ControlFlow::Continue(()))
            })
            .unwrap();
        assert_eq!(seen, vec![(5, 10), (15, 10)]);
    }

    #[test]
    fn the_fake_chunker_stops_when_emit_breaks() {
        let mut reader = Pcm(vec![0.0; 100]);
        let mut count = 0;
        FakeChunker { chunk_samples: 10 }
            .run(&mut reader, 0, &mut |_| {
                count += 1;
                Ok(ControlFlow::Break(()))
            })
            .unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn the_vad_file_is_written_rewritten_when_wrong_and_left_alone_when_right() {
        let dir = tempfile::tempdir().unwrap();
        let path = write_if_different(dir.path(), "v.onnx", b"abc").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"abc");
        fs::write(&path, b"corrupt").unwrap();
        write_if_different(dir.path(), "v.onnx", b"abc").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"abc");
        let before = fs::metadata(&path).unwrap().modified().unwrap();
        write_if_different(dir.path(), "v.onnx", b"abc").unwrap();
        assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), before);
        assert!(!dir.path().join("v.onnx.tmp").exists());
    }

    #[test]
    fn the_embedded_vad_loads_in_the_runtime_and_cuts_silence_into_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let file = ensure_vad_file(dir.path()).unwrap();
        let chunker = SherpaChunker::new(&file, &VadConfig::default()).unwrap();
        // Two minutes of digital silence: bounded reads, no speech, no chunk.
        let mut reader = Pcm(vec![0.0; 120 * RATE as usize]);
        let mut chunks = 0;
        chunker
            .run(&mut reader, 0, &mut |_| {
                chunks += 1;
                Ok(ControlFlow::Continue(()))
            })
            .unwrap();
        assert_eq!(chunks, 0);
    }

    #[test]
    fn a_missing_or_corrupt_vad_file_fails_the_probe() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("none.onnx");
        assert!(SherpaChunker::new(&missing, &VadConfig::default()).is_err());
        let corrupt = dir.path().join("bad.onnx");
        fs::write(&corrupt, b"abc").unwrap();
        assert!(SherpaChunker::new(&corrupt, &VadConfig::default()).is_err());
    }

    /// Wraps a reader and keeps the largest request it was given.
    struct Counting<'a> {
        inner: Pcm,
        largest: &'a std::cell::Cell<usize>,
    }

    impl SampleReader for Counting<'_> {
        fn read(&mut self, start: u64, max: usize) -> DomainResult<Vec<f32>> {
            self.largest.set(self.largest.get().max(max));
            self.inner.read(start, max)
        }
    }

    #[test]
    fn a_long_channel_is_read_in_bounded_windows() {
        let dir = tempfile::tempdir().unwrap();
        let file = ensure_vad_file(dir.path()).unwrap();
        let chunker = SherpaChunker::new(&file, &VadConfig::default()).unwrap();
        let largest = std::cell::Cell::new(0);
        // Ten minutes: far more than one window, never requested whole.
        let mut reader = Counting {
            inner: Pcm(vec![0.0; 600 * RATE as usize]),
            largest: &largest,
        };
        chunker
            .run(&mut reader, 0, &mut |_| Ok(ControlFlow::Continue(())))
            .unwrap();
        assert_eq!(largest.get(), READ_WINDOW);
    }

    /// `FOLLOWGRID_TEST_STT_WAV=<file.wav> cargo test -p followgrid-ai -- --ignored
    /// --nocapture real_chunker`: cuts a real recording with the embedded VAD.
    #[test]
    #[ignore = "needs a 16 kHz mono WAV with speech on disk"]
    fn real_chunker_cuts_a_recording() {
        let wave =
            sherpa_onnx::Wave::read(&std::env::var("FOLLOWGRID_TEST_STT_WAV").unwrap()).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let file = ensure_vad_file(dir.path()).unwrap();
        let chunker = SherpaChunker::new(&file, &VadConfig::default()).unwrap();
        let mut reader = Pcm(wave.samples().to_vec());
        let mut chunks = Vec::new();
        chunker
            .run(&mut reader, 0, &mut |c| {
                chunks.push((c.start_sample, c.samples.len() as u64));
                Ok(ControlFlow::Continue(()))
            })
            .unwrap();
        println!("{} chunks: {chunks:?}", chunks.len());
        assert!(!chunks.is_empty());
        assert!(chunks.iter().all(|c| c.1 <= MAX));
        assert!(chunks.windows(2).all(|w| w[0].0 + w[0].1 <= w[1].0));
    }
}
