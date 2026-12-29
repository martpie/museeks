use std::fs::File;
use std::io;
use std::path::Path;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::codecs::registry::CodecRegistry;
use symphonia::core::common::Tier;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::{Duration as SymphoniaDuration, Time, TimeBase};
use symphonia_opus::OpusDecoder;
use thiserror::Error;
use ts_rs::TS;

const MAX_CONSECUTIVE_DECODE_ERRORS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/generated/typings.ts")]
pub enum PlayerErrorKind {
    Aborted,
    Corrupt,
    NotFound,
    UnsupportedFormat,
    Device,
    Unknown,
}

#[derive(Debug, Error)]
#[error("{message}")]
pub struct AudioError {
    pub kind: PlayerErrorKind,
    pub message: String,
}

impl AudioError {
    pub fn new(kind: PlayerErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AudioSpecInfo {
    pub sample_rate: u32,
    pub channels: usize,
    pub duration_secs: Option<f64>,
}

fn codec_registry() -> &'static CodecRegistry {
    static REGISTRY: OnceLock<CodecRegistry> = OnceLock::new();
    REGISTRY.get_or_init(|| {
        let mut codecs = CodecRegistry::new();
        symphonia::default::register_enabled_codecs(&mut codecs);
        codecs.register_audio_decoder_at_tier::<OpusDecoder>(Tier::Fallback);
        codecs
    })
}

pub struct TrackDecoder {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track_id: u32,
    time_base: Option<TimeBase>,
    spec: AudioSpecInfo,
    consecutive_errors: usize,
}

impl TrackDecoder {
    pub fn open(path: &Path) -> Result<Self, AudioError> {
        let file = File::open(path).map_err(|err| {
            let kind = match err.kind() {
                io::ErrorKind::NotFound => PlayerErrorKind::NotFound,
                _ => PlayerErrorKind::Unknown,
            };
            AudioError::new(kind, format!("Failed to open {}: {}", path.display(), err))
        })?;

        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }

        let mss = MediaSourceStream::new(Box::new(file), Default::default());

        let format = symphonia::default::get_probe()
            .probe(
                &hint,
                mss,
                FormatOptions::default(),
                MetadataOptions::default(),
            )
            .map_err(|err| map_symphonia_error(err, path))?;

        let track = format
            .default_track(TrackType::Audio)
            .or_else(|| format.first_track_known_codec(TrackType::Audio))
            .ok_or_else(|| {
                AudioError::new(
                    PlayerErrorKind::UnsupportedFormat,
                    format!("No supported audio track in {}", path.display()),
                )
            })?;

        let track_id = track.id;
        let time_base = track.time_base;
        let codec_params = track
            .codec_params
            .as_ref()
            .and_then(|p| p.audio())
            .ok_or_else(|| {
                AudioError::new(
                    PlayerErrorKind::UnsupportedFormat,
                    format!("Missing audio codec parameters in {}", path.display()),
                )
            })?
            .clone();

        let duration_secs = compute_duration_secs(
            time_base,
            track.duration,
            track.num_frames,
            codec_params.sample_rate,
        );

        let decoder = codec_registry()
            .make_audio_decoder(&codec_params, &AudioDecoderOptions::default())
            .map_err(|err| map_symphonia_error(err, path))?;

        let sample_rate = codec_params.sample_rate.unwrap_or(48_000);
        let channels = codec_params
            .channels
            .as_ref()
            .map(|c| c.count())
            .unwrap_or(2)
            .max(1);

        Ok(Self {
            format,
            decoder,
            track_id,
            time_base,
            spec: AudioSpecInfo {
                sample_rate,
                channels,
                duration_secs,
            },
            consecutive_errors: 0,
        })
    }

    pub fn spec(&self) -> AudioSpecInfo {
        self.spec
    }

    pub fn decode_next(&mut self, out: &mut Vec<f32>) -> Result<Option<(u32, usize)>, AudioError> {
        out.clear();

        loop {
            let packet = match self.format.next_packet() {
                Ok(Some(packet)) => packet,
                Ok(None) => return Ok(None),
                Err(SymphoniaError::IoError(err))
                    if err.kind() == io::ErrorKind::UnexpectedEof =>
                {
                    return Ok(None);
                }
                Err(SymphoniaError::ResetRequired) => {
                    self.decoder.reset();
                    continue;
                }
                Err(err) => {
                    return Err(AudioError::new(
                        PlayerErrorKind::Corrupt,
                        format!("Demux error: {}", err),
                    ));
                }
            };

            if packet.track_id != self.track_id {
                continue;
            }

            match self.decoder.decode(&packet) {
                Ok(decoded) => {
                    self.consecutive_errors = 0;
                    if decoded.frames() == 0 {
                        continue;
                    }
                    let rate = decoded.spec().rate();
                    let channels = decoded.spec().channels().count().max(1);
                    self.spec.sample_rate = rate;
                    self.spec.channels = channels;
                    decoded.copy_to_vec_interleaved::<f32>(out);
                    return Ok(Some((rate, channels)));
                }
                Err(SymphoniaError::DecodeError(msg)) => {
                    self.consecutive_errors += 1;
                    if self.consecutive_errors > MAX_CONSECUTIVE_DECODE_ERRORS {
                        return Err(AudioError::new(
                            PlayerErrorKind::Corrupt,
                            format!("Repeated decode errors: {}", msg),
                        ));
                    }
                }
                Err(SymphoniaError::ResetRequired) => {
                    self.decoder.reset();
                }
                Err(SymphoniaError::IoError(err))
                    if err.kind() == io::ErrorKind::UnexpectedEof =>
                {
                    return Ok(None);
                }
                Err(err) => {
                    return Err(AudioError::new(
                        PlayerErrorKind::Corrupt,
                        format!("Decode error: {}", err),
                    ));
                }
            }
        }
    }

    pub fn seek(&mut self, seconds: f64) -> Result<f64, AudioError> {
        let clamped = match self.spec.duration_secs {
            Some(dur) if dur > 0.0 => seconds.clamp(0.0, dur),
            _ => seconds.max(0.0),
        };

        let target_time = Time::try_from_secs_f64(clamped).unwrap_or(Time::ZERO);

        let seeked = self
            .format
            .seek(
                SeekMode::Accurate,
                SeekTo::Time {
                    time: target_time,
                    track_id: Some(self.track_id),
                },
            )
            .or_else(|_| {
                self.format.seek(
                    SeekMode::Coarse,
                    SeekTo::Time {
                        time: target_time,
                        track_id: Some(self.track_id),
                    },
                )
            })
            .map_err(|err| {
                AudioError::new(PlayerErrorKind::Corrupt, format!("Seek failed: {}", err))
            })?;

        self.decoder.reset();
        self.consecutive_errors = 0;

        let landed = self
            .time_base
            .and_then(|tb| tb.calc_time(seeked.actual_ts))
            .map(|t| t.as_secs_f64())
            .unwrap_or(clamped);

        Ok(landed)
    }
}

fn compute_duration_secs(
    time_base: Option<TimeBase>,
    duration: Option<SymphoniaDuration>,
    num_frames: Option<u64>,
    sample_rate: Option<u32>,
) -> Option<f64> {
    if let (Some(tb), Some(dur)) = (time_base, duration)
        && let Some(t) = tb.calc_duration(dur)
    {
        return Some(t.as_secs_f64());
    }

    if let (Some(frames), Some(rate)) = (num_frames, sample_rate)
        && rate > 0
    {
        return Some(frames as f64 / rate as f64);
    }

    None
}

fn map_symphonia_error(err: SymphoniaError, path: &Path) -> AudioError {
    let kind = match &err {
        SymphoniaError::IoError(io_err) if io_err.kind() == io::ErrorKind::NotFound => {
            PlayerErrorKind::NotFound
        }
        SymphoniaError::Unsupported(_) => PlayerErrorKind::UnsupportedFormat,
        SymphoniaError::DecodeError(_) => PlayerErrorKind::Corrupt,
        _ => PlayerErrorKind::Corrupt,
    };
    AudioError::new(kind, format!("Failed to decode {}: {}", path.display(), err))
}

pub fn remix_channels(input: &[f32], src_ch: usize, dst_ch: usize, out: &mut Vec<f32>) {
    out.clear();
    if src_ch == 0 || dst_ch == 0 || input.is_empty() {
        return;
    }

    if src_ch == dst_ch {
        out.extend_from_slice(input);
        return;
    }

    let frames = input.len() / src_ch;
    out.reserve(frames * dst_ch);

    match (src_ch, dst_ch) {
        (1, _) => {
            for &s in &input[..frames] {
                out.push(s);
                out.push(s);
                for _ in 2..dst_ch {
                    out.push(0.0);
                }
            }
        }
        (_, 1) => {
            let inv = 1.0 / src_ch as f32;
            for frame in input.chunks_exact(src_ch) {
                let sum: f32 = frame.iter().sum();
                out.push(sum * inv);
            }
        }
        (src, 2) if src > 2 => {
            let center_gain = std::f32::consts::FRAC_1_SQRT_2;
            for frame in input.chunks_exact(src) {
                let mut left = frame[0];
                let mut right = frame[1];
                if src >= 3 {
                    let center = frame[2] * center_gain;
                    left += center;
                    right += center;
                }
                if src >= 6 {
                    left += frame[4] * center_gain;
                    right += frame[5] * center_gain;
                }
                if src >= 8 {
                    left += frame[6] * center_gain;
                    right += frame[7] * center_gain;
                }
                out.push(left.clamp(-1.0, 1.0));
                out.push(right.clamp(-1.0, 1.0));
            }
        }
        _ => {
            for frame in input.chunks_exact(src_ch) {
                for ch in 0..dst_ch {
                    out.push(frame.get(ch).copied().unwrap_or(0.0));
                }
            }
        }
    }
}
