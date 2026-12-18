//! Playback of a collaboration host's live audio stream on a guest machine.
//!
//! The host sends stereo 16-bit PCM as network datagrams at its device rate. [`RemoteAudio`]
//! opens the local output device and plays those samples, resampling to the local device rate
//! and keeping a short bounded buffer so network jitter is absorbed and late audio is dropped.
//! Like the local [`Player`](super::Player), it never fails: without a usable output device it
//! simply discards the received audio.

use super::AudioConfig;
#[cfg(not(target_arch = "wasm32"))]
use crate::open_device;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

/// Bounded buffer shared by the receive side and the audio callback. The callback `try_lock`s so
/// it never waits; pushing more than the capacity drops the oldest frames.
struct Ring {
    samples: Mutex<VecDeque<f32>>,
    primed: AtomicBool,
    /// Target prefill in samples (stereo) before the stream starts playing.
    prefill: AtomicUsize,
    last_frame: Mutex<(f32, f32)>,
    resample_phase: Mutex<f64>,
}

/// Live audio received from a collaboration host, played through the local output device.
pub struct RemoteAudio {
    ring: Arc<Ring>,
    #[cfg(not(target_arch = "wasm32"))]
    _stream: Option<cpal::Stream>,
    pub device_rate: u32,
    pub silent: bool,
}

impl RemoteAudio {
    /// Open the default output device for the received stream. Never fails.
    pub fn new(cfg: &AudioConfig) -> RemoteAudio {
        let ring = Arc::new(Ring {
            samples: Mutex::new(VecDeque::with_capacity(192_000 * 2)),
            primed: AtomicBool::new(false),
            prefill: AtomicUsize::new(0),
            last_frame: Mutex::new((0.0, 0.0)),
            resample_phase: Mutex::new(0.0),
        });
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Ok((device, config, format, name)) = open_device(48_000, 2, cfg) {
                let device_rate = f64::from(config.sample_rate) as u32;
                let channels = usize::from(config.channels).max(1);
                // 50 ms of audio before playback starts, so small network gaps do not click.
                ring.prefill.store(((device_rate as usize / 20).max(128)) * 2, Ordering::Relaxed);
                let build = |kind: cpal::SampleFormat| -> Option<cpal::Stream> {
                    match kind {
                        cpal::SampleFormat::I32 => build_stream::<i32>(&device, &config, Arc::clone(&ring), channels),
                        cpal::SampleFormat::I16 => build_stream::<i16>(&device, &config, Arc::clone(&ring), channels),
                        _ => build_stream::<f32>(&device, &config, Arc::clone(&ring), channels),
                    }
                };
                if let Some(stream) = build(format) {
                    use cpal::traits::StreamTrait;
                    if stream.play().is_ok() {
                        log::info!("collab audio output: {name} @ {device_rate} Hz, {channels} ch");
                        return RemoteAudio { ring, _stream: Some(stream), device_rate, silent: false };
                    }
                }
            }
            log::warn!("collab audio: no output device; incoming stream is silent");
            RemoteAudio { ring, _stream: None, device_rate: 48_000, silent: true }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = cfg;
            RemoteAudio { ring, device_rate: 48_000, silent: true }
        }
    }

    /// Drop buffered audio and require a new prefill (used when a new stream starts).
    pub fn reset(&self) {
        if let Ok(mut q) = self.ring.samples.try_lock() {
            q.clear();
        }
        self.ring.primed.store(false, Ordering::Relaxed);
        if let Ok(mut p) = self.ring.resample_phase.try_lock() {
            *p = 0.0;
        }
    }

    /// Feed received interleaved stereo 16-bit samples at `rate`. Samples are resampled to the
    /// local device rate.
    pub fn push(&self, samples: &[i16], rate: u32) {
        if self.silent || samples.is_empty() || rate == 0 {
            return;
        }
        let src_frames = samples.len() / 2;
        let step = f64::from(rate) / f64::from(self.device_rate.max(1));
        let mut phase = self.ring.resample_phase.lock().unwrap_or_else(PoisonError::into_inner);
        let mut last = self.ring.last_frame.lock().unwrap_or_else(PoisonError::into_inner);
        let mut out = Vec::with_capacity((src_frames as f64 / step) as usize * 2 + 4);
        let grab = |i: usize, fallback: (f32, f32)| -> (f32, f32) {
            if i < src_frames { (f32::from(samples[i * 2]) / 32768.0, f32::from(samples[i * 2 + 1]) / 32768.0) } else { fallback }
        };
        let mut pos = *phase;
        while pos < src_frames as f64 {
            let i = pos.floor() as usize;
            let frac = (pos - i as f64) as f32;
            let (l0, r0) = grab(i, *last);
            let (l1, r1) = grab(i + 1, (l0, r0));
            out.push(l0 + (l1 - l0) * frac);
            out.push(r0 + (r1 - r0) * frac);
            pos += step;
        }
        *last = grab(src_frames.saturating_sub(1), *last);
        *phase = pos - src_frames as f64;
        drop(phase);
        drop(last);
        let Ok(mut ring) = self.ring.samples.try_lock() else {
            // Pushing from a network thread never contends long; skip this packet if it does.
            return;
        };
        let cap = ring.capacity();
        for s in out {
            if ring.len() + 1 > cap {
                ring.pop_front();
            }
            ring.push_back(s);
        }
        if !self.ring.primed.load(Ordering::Relaxed) && ring.len() >= self.ring.prefill.load(Ordering::Relaxed) {
            self.ring.primed.store(true, Ordering::Relaxed);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn build_stream<T>(device: &cpal::Device, config: &cpal::StreamConfig, ring: Arc<Ring>, channels: usize) -> Option<cpal::Stream>
where
    T: cpal::SizedSample + cpal::FromSample<f32>,
{
    use cpal::traits::DeviceTrait;
    let channels = channels.max(1);
    let mut scratch = vec![0.0f32; 8192 * channels];
    let stream_ring = Arc::clone(&ring);
    device
        .build_output_stream(
            *config,
            move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
                for chunk in data.chunks_mut(scratch.len()) {
                    let Some(s) = scratch.get_mut(..chunk.len()) else { return };
                    s.fill(0.0);
                    if let Ok(mut q) = stream_ring.samples.try_lock() {
                        if !stream_ring.primed.load(Ordering::Relaxed) {
                            let prefill = stream_ring.prefill.load(Ordering::Relaxed);
                            if q.len() < prefill {
                                drop(q);
                                for (o, x) in chunk.iter_mut().zip(s.iter()) {
                                    *o = T::from_sample(*x);
                                }
                                continue;
                            }
                            stream_ring.primed.store(true, Ordering::Relaxed);
                        }
                        for frame in s.chunks_mut(channels) {
                            let l = q.pop_front().unwrap_or(0.0);
                            let r = q.pop_front().unwrap_or(0.0);
                            for (c, o) in frame.iter_mut().enumerate() {
                                *o = match c {
                                    0 if channels == 1 => 0.5 * l + 0.5 * r,
                                    0 => l,
                                    1 => r,
                                    _ => 0.0,
                                };
                            }
                        }
                        if q.is_empty() {
                            stream_ring.primed.store(false, Ordering::Relaxed);
                        }
                    }
                    for (o, x) in chunk.iter_mut().zip(s.iter()) {
                        *o = T::from_sample(*x);
                    }
                }
            },
            |e: cpal::Error| log::warn!("collab audio stream error: {e}"),
            None,
        )
        .map_err(|e| log::warn!("collab audio output build failed: {e}"))
        .ok()
}
