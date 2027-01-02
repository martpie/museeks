use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, Stream, StreamConfig};
use log::{info, warn};
use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::{HeapCons, HeapProd, HeapRb};

use super::decoder::{AudioError, PlayerErrorKind};

const RINGBUF_DURATION_MS: usize = 300;
const GAIN_RAMP_MS: f32 = 5.0;

pub struct SharedAudioState {
    pub is_playing: AtomicBool,
    pub volume_bits: AtomicU32,
    pub muted: AtomicBool,
    pub flush_requested: AtomicBool,
    pub eos_buffered: AtomicBool,
    pub eos_reached: AtomicBool,
    pub frames_played: AtomicU64,
    pub device_error: AtomicBool,
}

impl SharedAudioState {
    pub fn new(volume: f32, muted: bool) -> Self {
        Self {
            is_playing: AtomicBool::new(false),
            volume_bits: AtomicU32::new(volume.clamp(0.0, 1.0).to_bits()),
            muted: AtomicBool::new(muted),
            flush_requested: AtomicBool::new(false),
            eos_buffered: AtomicBool::new(false),
            eos_reached: AtomicBool::new(false),
            frames_played: AtomicU64::new(0),
            device_error: AtomicBool::new(false),
        }
    }

    pub fn set_volume(&self, volume: f32) {
        self.volume_bits
            .store(volume.clamp(0.0, 1.0).to_bits(), Ordering::Release);
    }

    pub fn volume(&self) -> f32 {
        f32::from_bits(self.volume_bits.load(Ordering::Acquire))
    }

    pub fn set_muted(&self, muted: bool) {
        self.muted.store(muted, Ordering::Release);
    }

    pub fn set_playing(&self, playing: bool) {
        self.is_playing.store(playing, Ordering::Release);
    }

    pub fn request_flush(&self) {
        self.eos_buffered.store(false, Ordering::Release);
        self.eos_reached.store(false, Ordering::Release);
        self.frames_played.store(0, Ordering::Release);
        self.flush_requested.store(true, Ordering::Release);
    }

    pub fn frames_played(&self) -> u64 {
        self.frames_played.load(Ordering::Acquire)
    }

    pub fn reset_frames_played(&self) {
        self.frames_played.store(0, Ordering::Release);
    }
}

pub struct AudioOutput {
    _stream: Stream,
    producer: HeapProd<f32>,
    sample_rate: u32,
    channels: usize,
}

impl AudioOutput {
    pub fn open_default(shared: Arc<SharedAudioState>) -> Result<Self, AudioError> {
        let host = cpal::default_host();
        let device = host.default_output_device().ok_or_else(|| {
            AudioError::new(
                PlayerErrorKind::Device,
                "No default audio output device available",
            )
        })?;

        let supported = device.default_output_config().map_err(|err| {
            AudioError::new(
                PlayerErrorKind::Device,
                format!("Failed to query default audio output config: {}", err),
            )
        })?;

        let sample_format = supported.sample_format();
        let config: StreamConfig = supported.into();
        let sample_rate = config.sample_rate;
        let channels = (config.channels as usize).max(1);

        let frames_capacity = ((sample_rate as usize) * RINGBUF_DURATION_MS / 1000).max(4096);
        let rb = HeapRb::<f32>::new(frames_capacity * channels);
        let (producer, consumer) = rb.split();

        let shared_err = Arc::clone(&shared);
        let err_fn = move |err: cpal::Error| {
            warn!("Audio output stream error: {}", err);
            shared_err.device_error.store(true, Ordering::Release);
        };

        let stream = match sample_format {
            SampleFormat::F32 => {
                build_typed_stream::<f32>(&device, config, consumer, shared, err_fn)?
            }
            SampleFormat::I16 => {
                build_typed_stream::<i16>(&device, config, consumer, shared, err_fn)?
            }
            SampleFormat::U16 => {
                build_typed_stream::<u16>(&device, config, consumer, shared, err_fn)?
            }
            SampleFormat::I32 => {
                build_typed_stream::<i32>(&device, config, consumer, shared, err_fn)?
            }
            SampleFormat::F64 => {
                build_typed_stream::<f64>(&device, config, consumer, shared, err_fn)?
            }
            other => {
                return Err(AudioError::new(
                    PlayerErrorKind::Device,
                    format!("Unsupported output sample format: {:?}", other),
                ));
            }
        };

        stream.play().map_err(|err| {
            AudioError::new(
                PlayerErrorKind::Device,
                format!("Failed to start audio output stream: {}", err),
            )
        })?;

        info!(
            "Opened audio output stream: {} Hz, {} ch, {:?}",
            sample_rate, channels, sample_format
        );

        Ok(Self {
            _stream: stream,
            producer,
            sample_rate,
            channels,
        })
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn channels(&self) -> usize {
        self.channels
    }

    pub fn push_samples(&mut self, samples: &[f32]) -> usize {
        self.producer.push_slice(samples)
    }

    pub fn vacant_len(&self) -> usize {
        self.producer.vacant_len()
    }
}

fn build_typed_stream<T>(
    device: &cpal::Device,
    config: StreamConfig,
    mut consumer: HeapCons<f32>,
    shared: Arc<SharedAudioState>,
    err_fn: impl FnMut(cpal::Error) + Send + 'static,
) -> Result<Stream, AudioError>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = (config.channels as usize).max(1);
    let sample_rate = config.sample_rate.max(1);
    let ramp_frames = ((sample_rate as f32) * (GAIN_RAMP_MS / 1000.0)).max(1.0);
    let gain_step = 1.0 / ramp_frames;

    let mut current_gain = 0.0f32;
    let mut scratch = vec![0.0f32; 4096 * channels];

    device
        .build_output_stream(
            config,
            move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
                if shared.flush_requested.swap(false, Ordering::AcqRel) {
                    consumer.clear();
                    current_gain = 0.0;
                }

                let playing = shared.is_playing.load(Ordering::Acquire);
                let muted = shared.muted.load(Ordering::Acquire);
                let target_gain = if playing && !muted {
                    shared.volume()
                } else {
                    0.0
                };

                let total_samples = data.len();
                let mut offset = 0usize;
                let mut frames_consumed = 0u64;

                while offset < total_samples {
                    let chunk_len = (total_samples - offset).min(scratch.len());
                    let chunk_frames = chunk_len / channels;
                    let aligned_len = chunk_frames * channels;
                    if aligned_len == 0 {
                        for out_sample in &mut data[offset..] {
                            *out_sample = T::from_sample(0.0);
                        }
                        break;
                    }

                    let should_read = playing || current_gain > 1e-5;
                    let popped = if should_read {
                        consumer.pop_slice(&mut scratch[..aligned_len])
                    } else {
                        0
                    };

                    if popped < aligned_len {
                        scratch[popped..aligned_len].fill(0.0);
                    }

                    let popped_frames = (popped / channels) as u64;
                    if playing {
                        frames_consumed += popped_frames;
                    }

                    let dst = &mut data[offset..offset + aligned_len];
                    for f in 0..chunk_frames {
                        let diff = target_gain - current_gain;
                        if diff.abs() <= gain_step {
                            current_gain = target_gain;
                        } else if diff > 0.0 {
                            current_gain += gain_step;
                        } else {
                            current_gain -= gain_step;
                        }

                        let base = f * channels;
                        for c in 0..channels {
                            let s = (scratch[base + c] * current_gain).clamp(-1.0, 1.0);
                            dst[base + c] = T::from_sample(s);
                        }
                    }

                    offset += aligned_len;
                }

                if frames_consumed > 0 {
                    shared
                        .frames_played
                        .fetch_add(frames_consumed, Ordering::Release);
                }

                if playing
                    && shared.eos_buffered.load(Ordering::Acquire)
                    && consumer.is_empty()
                {
                    shared.eos_reached.store(true, Ordering::Release);
                }
            },
            err_fn,
            None,
        )
        .map_err(|err| {
            AudioError::new(
                PlayerErrorKind::Device,
                format!("Failed to build audio output stream: {}", err),
            )
        })
}
