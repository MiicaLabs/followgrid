//! Lock-free single-producer/single-consumer sample ring over `rtrb`.
//!
//! The producer half is meant for the realtime audio callback: it never
//! allocates, locks or blocks. When the consumer falls behind, whole writes are
//! dropped (never partially stored, so frames stay aligned) and counted.

use rtrb::{Consumer, Producer, RingBuffer};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// Create a ring holding up to `capacity` samples.
#[must_use]
pub fn ring_buffer(capacity: usize) -> (RingProducer, RingConsumer) {
    let (tx, rx) = RingBuffer::new(capacity);
    let overruns = Arc::new(AtomicU64::new(0));
    (
        RingProducer {
            inner: tx,
            dropped_samples: Arc::clone(&overruns),
        },
        RingConsumer {
            inner: rx,
            dropped_samples: overruns,
        },
    )
}

/// Realtime side.
#[derive(Debug)]
pub struct RingProducer {
    inner: Producer<f32>,
    dropped_samples: Arc<AtomicU64>,
}

impl RingProducer {
    /// Store all of `samples`, or none of them when there is not enough room.
    /// Returns whether the write was accepted; a rejected write adds its length
    /// to the overrun counter.
    pub fn push_slice(&mut self, samples: &[f32]) -> bool {
        match self.inner.write_chunk_uninit(samples.len()) {
            Ok(chunk) => {
                chunk.fill_from_iter(samples.iter().copied());
                true
            }
            Err(_) => {
                self.dropped_samples
                    .fetch_add(samples.len() as u64, Ordering::Relaxed);
                false
            }
        }
    }

    /// Counts `samples` the device never delivered (a stretch with no packets) in the same
    /// counter as rejected writes, so the consumer reports them as one gap.
    pub fn note_lost(&mut self, samples: u64) {
        self.dropped_samples.fetch_add(samples, Ordering::Relaxed);
    }

    /// Free space in samples.
    #[must_use]
    pub fn free(&self) -> usize {
        self.inner.slots()
    }
}

/// Processing side.
#[derive(Debug)]
pub struct RingConsumer {
    inner: Consumer<f32>,
    dropped_samples: Arc<AtomicU64>,
}

impl RingConsumer {
    /// Fill `out` completely, or leave the ring untouched and return `false`
    /// when fewer than `out.len()` samples are buffered.
    pub fn pop_exact(&mut self, out: &mut [f32]) -> bool {
        let Ok(chunk) = self.inner.read_chunk(out.len()) else {
            return false;
        };
        let (a, b) = chunk.as_slices();
        out[..a.len()].copy_from_slice(a);
        out[a.len()..].copy_from_slice(b);
        chunk.commit_all();
        true
    }

    /// Samples currently buffered.
    #[must_use]
    pub fn available(&self) -> usize {
        self.inner.slots()
    }

    /// Total samples rejected by the producer so far.
    #[must_use]
    pub fn dropped_samples(&self) -> u64 {
        self.dropped_samples.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn push_then_pop_round_trips() {
        let (mut tx, mut rx) = ring_buffer(8);
        assert!(tx.push_slice(&[1.0, 2.0, 3.0]));
        let mut out = [0.0; 3];
        assert!(rx.pop_exact(&mut out));
        assert_eq!(out, [1.0, 2.0, 3.0]);
        assert_eq!(rx.available(), 0);
    }

    #[test]
    fn pop_exact_leaves_ring_untouched_when_short() {
        let (mut tx, mut rx) = ring_buffer(8);
        tx.push_slice(&[1.0, 2.0]);
        let mut out = [0.0; 3];
        assert!(!rx.pop_exact(&mut out));
        assert_eq!(rx.available(), 2);
    }

    #[test]
    fn wraparound_preserves_order() {
        let (mut tx, mut rx) = ring_buffer(5);
        let mut next = 0.0_f32;
        let mut expected = 0.0_f32;
        let mut out = [0.0; 3];
        // Writes of 3 into a ring of 5 force the indices to wrap repeatedly.
        for _ in 0..20 {
            let chunk = [next, next + 1.0, next + 2.0];
            next += 3.0;
            assert!(tx.push_slice(&chunk));
            assert!(rx.pop_exact(&mut out));
            for v in out {
                assert_eq!(v, expected);
                expected += 1.0;
            }
        }
        assert_eq!(rx.dropped_samples(), 0);
    }

    #[test]
    fn overrun_drops_whole_writes_and_counts_samples() {
        let (mut tx, mut rx) = ring_buffer(4);
        assert!(tx.push_slice(&[1.0, 2.0, 3.0]));
        assert!(!tx.push_slice(&[4.0, 5.0]));
        assert!(!tx.push_slice(&[6.0, 7.0, 8.0]));
        assert_eq!(rx.dropped_samples(), 5);
        // A single sample still fits; the rejected writes left no residue.
        assert!(tx.push_slice(&[9.0]));
        let mut out = [0.0; 4];
        assert!(rx.pop_exact(&mut out));
        assert_eq!(out, [1.0, 2.0, 3.0, 9.0]);
    }

    #[test]
    fn lost_samples_join_the_overrun_count() {
        let (mut tx, rx) = ring_buffer(4);
        assert!(!tx.push_slice(&[1.0; 5]));
        tx.note_lost(100);
        assert_eq!(rx.dropped_samples(), 105);
    }

    #[test]
    fn cross_thread_stream_is_lossless_when_consumer_keeps_up() {
        const FRAMES: usize = 2_000;
        const FRAME: usize = 16;
        let (mut tx, mut rx) = ring_buffer(FRAME * 8);

        let producer = thread::spawn(move || {
            let mut counter = 0.0_f32;
            let mut frame = [0.0_f32; FRAME];
            for _ in 0..FRAMES {
                for s in &mut frame {
                    *s = counter;
                    counter += 1.0;
                }
                // The producer must never block, so back-pressure is a retry here
                // purely to keep the test lossless.
                while !tx.push_slice(&frame) {
                    thread::yield_now();
                }
            }
            tx
        });

        let mut expected = 0.0_f32;
        let mut out = [0.0_f32; FRAME];
        let mut received = 0;
        while received < FRAMES {
            if rx.pop_exact(&mut out) {
                for v in out {
                    assert_eq!(v, expected);
                    expected += 1.0;
                }
                received += 1;
            } else {
                thread::yield_now();
            }
        }
        let tx = producer.join().unwrap();
        assert_eq!(tx.free(), FRAME * 8);
    }
}
