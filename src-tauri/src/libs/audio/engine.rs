use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use log::{info, warn};

use super::decoder::{AudioError, PlayerErrorKind, TrackDecoder, remix_channels};
use super::output::{AudioOutput, SharedAudioState};
use super::resampler::AudioResampler;
use super::timestretch::{TimeStretcher, normalize_playback_rate};

const TIME_UPDATE_INTERVAL: Duration = Duration::from_millis(200);
const DEVICE_RETRY_INITIAL_MS: u64 = 200;
const DEVICE_RETRY_MAX_MS: u64 = 2000;
const MAX_DEVICE_RECOVERY_ATTEMPTS: u32 = 8;

#[derive(Debug)]
pub enum EngineCommand {
    Load { path: PathBuf, autoplay: bool },
    Play,
    Pause,
    Stop,
    Seek(f64),
    SetVolume(f32),
    SetMuted(bool),
    SetPlaybackRate(f32),
    Shutdown,
}

#[derive(Debug, Clone)]
pub enum EngineEvent {
    Playing,
    Paused,
    Stopped,
    Ended,
    TimeUpdate(f64),
    Error {
        kind: PlayerErrorKind,
        message: String,
    },
}

pub struct AudioEngine {
    tx: Sender<EngineCommand>,
    shared: Arc<SharedAudioState>,
    thread: Option<JoinHandle<()>>,
}

impl AudioEngine {
    pub fn spawn(
        volume: f32,
        muted: bool,
        playback_rate: f32,
        on_event: impl Fn(EngineEvent) + Send + 'static,
    ) -> Self {
        let (tx, rx) = mpsc::channel();
        let shared = Arc::new(SharedAudioState::new(volume, muted));
        let shared_thread = Arc::clone(&shared);
        let initial_rate = normalize_playback_rate(Some(playback_rate));

        let thread = thread::Builder::new()
            .name("museeks-audio".to_string())
            .spawn(move || {
                let mut runner = AudioThread::new(
                    rx,
                    shared_thread,
                    initial_rate,
                    Box::new(on_event),
                );
                runner.run();
            })
            .expect("Failed to spawn museeks-audio thread");

        Self {
            tx,
            shared,
            thread: Some(thread),
        }
    }

    pub fn send(&self, cmd: EngineCommand) {
        if let EngineCommand::SetVolume(vol) = &cmd {
            self.shared.set_volume(*vol);
        } else if let EngineCommand::SetMuted(muted) = &cmd {
            self.shared.set_muted(*muted);
        }
        let _ = self.tx.send(cmd);
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        let _ = self.tx.send(EngineCommand::Shutdown);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

struct AudioThread {
    rx: Receiver<EngineCommand>,
    shared: Arc<SharedAudioState>,
    on_event: Box<dyn Fn(EngineEvent) + Send>,

    output: Option<AudioOutput>,
    decoder: Option<TrackDecoder>,
    current_path: Option<PathBuf>,
    resampler: Option<AudioResampler>,
    stretcher: Option<TimeStretcher>,

    playback_rate: f32,
    is_playing: bool,
    decoder_eof: bool,
    base_pos_secs: f64,
    duration_secs: Option<f64>,
    last_time_emit: Instant,

    decode_buf: Vec<f32>,
    remix_buf: Vec<f32>,
    resample_buf: Vec<f32>,
    stretch_buf: Vec<f32>,
    pending_out: Vec<f32>,
    pending_offset: usize,

    recovery_attempts: u32,
    next_recovery_at: Option<Instant>,
}

impl AudioThread {
    fn new(
        rx: Receiver<EngineCommand>,
        shared: Arc<SharedAudioState>,
        playback_rate: f32,
        on_event: Box<dyn Fn(EngineEvent) + Send>,
    ) -> Self {
        Self {
            rx,
            shared,
            on_event,
            output: None,
            decoder: None,
            current_path: None,
            resampler: None,
            stretcher: None,
            playback_rate,
            is_playing: false,
            decoder_eof: false,
            base_pos_secs: 0.0,
            duration_secs: None,
            last_time_emit: Instant::now(),
            decode_buf: Vec::new(),
            remix_buf: Vec::new(),
            resample_buf: Vec::new(),
            stretch_buf: Vec::new(),
            pending_out: Vec::new(),
            pending_offset: 0,
            recovery_attempts: 0,
            next_recovery_at: None,
        }
    }

    fn run(&mut self) {
        loop {
            if !self.is_playing && self.next_recovery_at.is_none() {
                match self.rx.recv() {
                    Ok(EngineCommand::Shutdown) | Err(_) => break,
                    Ok(cmd) => self.handle_command(cmd),
                }
                continue;
            }

            let mut should_shutdown = false;
            loop {
                match self.rx.try_recv() {
                    Ok(EngineCommand::Shutdown) => {
                        should_shutdown = true;
                        break;
                    }
                    Ok(cmd) => self.handle_command(cmd),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        should_shutdown = true;
                        break;
                    }
                }
            }
            if should_shutdown {
                break;
            }

            if self.shared.device_error.swap(false, Ordering::AcqRel) {
                self.begin_device_recovery();
            }

            if let Some(retry_at) = self.next_recovery_at {
                if Instant::now() >= retry_at {
                    self.try_recover_device();
                } else {
                    thread::sleep(Duration::from_millis(20));
                    continue;
                }
            }

            if !self.is_playing {
                continue;
            }

            if self.shared.eos_reached.load(Ordering::Acquire) {
                self.handle_track_ended();
                continue;
            }

            let progressed = self.pump_audio();

            if self.last_time_emit.elapsed() >= TIME_UPDATE_INTERVAL {
                self.emit_time_update();
            }

            if !progressed {
                thread::sleep(Duration::from_millis(10));
            }
        }

        self.shared.set_playing(false);
        self.output = None;
    }

    fn handle_command(&mut self, cmd: EngineCommand) {
        match cmd {
            EngineCommand::Load { path, autoplay } => self.load_track(path, autoplay),
            EngineCommand::Play => self.play(),
            EngineCommand::Pause => self.pause(),
            EngineCommand::Stop => self.stop(),
            EngineCommand::Seek(secs) => self.seek(secs),
            EngineCommand::SetVolume(vol) => self.shared.set_volume(vol),
            EngineCommand::SetMuted(muted) => self.shared.set_muted(muted),
            EngineCommand::SetPlaybackRate(rate) => self.set_playback_rate(rate),
            EngineCommand::Shutdown => {}
        }
    }

    fn ensure_output(&mut self) -> Result<(), AudioError> {
        if self.output.is_some() {
            return Ok(());
        }
        let output = AudioOutput::open_default(Arc::clone(&self.shared))?;
        self.output = Some(output);
        self.recovery_attempts = 0;
        self.next_recovery_at = None;
        Ok(())
    }

    fn load_track(&mut self, path: PathBuf, autoplay: bool) {
        self.clear_pipeline();
        self.is_playing = false;
        self.shared.set_playing(false);
        self.shared.request_flush();
        self.base_pos_secs = 0.0;
        self.duration_secs = None;
        self.decoder_eof = false;
        self.decoder = None;
        self.current_path = None;

        match TrackDecoder::open(&path) {
            Ok(decoder) => {
                self.duration_secs = decoder.spec().duration_secs;
                self.decoder = Some(decoder);
                self.current_path = Some(path);
                self.emit_time_update();

                if autoplay {
                    self.play();
                } else {
                    (self.on_event)(EngineEvent::Paused);
                }
            }
            Err(err) => {
                (self.on_event)(EngineEvent::Error {
                    kind: err.kind,
                    message: err.message,
                });
            }
        }
    }

    fn play(&mut self) {
        if self.decoder.is_none() {
            return;
        }
        if let Err(err) = self.ensure_output() {
            self.is_playing = false;
            self.shared.set_playing(false);
            (self.on_event)(EngineEvent::Error {
                kind: err.kind,
                message: err.message,
            });
            return;
        }

        if self.decoder_eof && self.shared.eos_reached.load(Ordering::Acquire) {
            self.seek(0.0);
        }

        self.is_playing = true;
        self.shared.set_playing(true);
        self.last_time_emit = Instant::now();
        (self.on_event)(EngineEvent::Playing);
    }

    fn pause(&mut self) {
        if !self.is_playing {
            return;
        }
        self.base_pos_secs = self.current_position_secs();
        self.shared.reset_frames_played();
        self.is_playing = false;
        self.shared.set_playing(false);
        self.emit_time_update();
        (self.on_event)(EngineEvent::Paused);
    }

    fn stop(&mut self) {
        self.is_playing = false;
        self.shared.set_playing(false);
        self.shared.request_flush();
        self.clear_pipeline();
        self.decoder = None;
        self.current_path = None;
        self.decoder_eof = false;
        self.base_pos_secs = 0.0;
        self.duration_secs = None;
        self.next_recovery_at = None;
        self.recovery_attempts = 0;
        self.emit_time_update();
        (self.on_event)(EngineEvent::Stopped);
    }

    fn seek(&mut self, seconds: f64) {
        let Some(decoder) = self.decoder.as_mut() else {
            return;
        };

        let target = if seconds.is_finite() {
            seconds.max(0.0)
        } else {
            0.0
        };

        match decoder.seek(target) {
            Ok(landed) => {
                self.clear_pipeline();
                self.shared.request_flush();
                self.decoder_eof = false;
                self.base_pos_secs = landed;
                self.emit_time_update();
            }
            Err(err) => {
                warn!("Seek error: {}", err);
            }
        }
    }

    fn set_playback_rate(&mut self, rate: f32) {
        let normalized = normalize_playback_rate(Some(rate));
        if (self.playback_rate - normalized).abs() < 1e-4 {
            return;
        }

        let current_pos = self.current_position_secs();
        self.playback_rate = normalized;

        if let Some(stretcher) = self.stretcher.as_mut() {
            stretcher.set_rate(normalized);
        }

        if self.decoder.is_some() {
            self.seek(current_pos);
        }
    }

    fn begin_device_recovery(&mut self) {
        if self.output.is_none() && self.next_recovery_at.is_some() {
            return;
        }
        warn!("Audio output device disconnected or errored; attempting recovery");
        let saved_pos = self.current_position_secs();
        self.base_pos_secs = saved_pos;
        self.shared.set_playing(false);
        self.shared.request_flush();
        self.output = None;
        self.clear_pipeline();
        self.recovery_attempts = 0;
        self.next_recovery_at = Some(Instant::now() + Duration::from_millis(DEVICE_RETRY_INITIAL_MS));
    }

    fn try_recover_device(&mut self) {
        self.recovery_attempts += 1;
        match AudioOutput::open_default(Arc::clone(&self.shared)) {
            Ok(output) => {
                info!("Audio output device recovered on attempt {}", self.recovery_attempts);
                self.output = Some(output);
                self.next_recovery_at = None;
                self.recovery_attempts = 0;
                self.resampler = None;
                self.stretcher = None;

                let resume_pos = self.base_pos_secs;
                if let Some(decoder) = self.decoder.as_mut() {
                    if let Ok(landed) = decoder.seek(resume_pos) {
                        self.base_pos_secs = landed;
                    }
                    self.decoder_eof = false;
                }
                if self.is_playing {
                    self.shared.set_playing(true);
                }
            }
            Err(err) => {
                if self.recovery_attempts >= MAX_DEVICE_RECOVERY_ATTEMPTS {
                    warn!("Audio device recovery exhausted: {}", err);
                    self.next_recovery_at = None;
                    self.is_playing = false;
                    self.shared.set_playing(false);
                    (self.on_event)(EngineEvent::Error {
                        kind: PlayerErrorKind::Device,
                        message: err.message,
                    });
                } else {
                    let backoff = (DEVICE_RETRY_INITIAL_MS * (1u64 << self.recovery_attempts.min(4)))
                        .min(DEVICE_RETRY_MAX_MS);
                    self.next_recovery_at = Some(Instant::now() + Duration::from_millis(backoff));
                }
            }
        }
    }

    fn handle_track_ended(&mut self) {
        self.is_playing = false;
        self.shared.set_playing(false);
        self.shared.eos_reached.store(false, Ordering::Release);
        self.shared.eos_buffered.store(false, Ordering::Release);
        if let Some(dur) = self.duration_secs {
            self.base_pos_secs = dur;
        }
        self.shared.reset_frames_played();
        self.emit_time_update();
        (self.on_event)(EngineEvent::Ended);
    }

    fn pump_audio(&mut self) -> bool {
        let Some(output) = self.output.as_mut() else {
            return false;
        };

        let mut made_progress = false;

        if self.pending_offset < self.pending_out.len() {
            let written = output.push_samples(&self.pending_out[self.pending_offset..]);
            self.pending_offset += written;
            if written > 0 {
                made_progress = true;
            }
            if self.pending_offset >= self.pending_out.len() {
                self.pending_out.clear();
                self.pending_offset = 0;
            } else {
                return made_progress;
            }
        }

        if self.decoder_eof {
            if !self.shared.eos_buffered.load(Ordering::Acquire) {
                self.shared.eos_buffered.store(true, Ordering::Release);
            }
            return made_progress;
        }

        let out_rate = output.sample_rate();
        let out_channels = output.channels();
        if output.vacant_len() < out_channels * 512 {
            return made_progress;
        }

        let Some(decoder) = self.decoder.as_mut() else {
            return made_progress;
        };

        match decoder.decode_next(&mut self.decode_buf) {
            Ok(Some((src_rate, src_channels))) => {
                remix_channels(&self.decode_buf, src_channels, out_channels, &mut self.remix_buf);

                let need_new_resampler = self
                    .resampler
                    .as_ref()
                    .is_none_or(|r| !r.matches(src_rate, out_rate, out_channels));
                if need_new_resampler {
                    self.resampler = Some(AudioResampler::new(src_rate, out_rate, out_channels));
                }

                self.resampler
                    .as_mut()
                    .unwrap()
                    .process(&self.remix_buf, &mut self.resample_buf);

                let need_new_stretcher = self
                    .stretcher
                    .as_ref()
                    .is_none_or(|s| !s.matches(out_rate, out_channels));
                if need_new_stretcher {
                    self.stretcher =
                        Some(TimeStretcher::new(out_rate, out_channels, self.playback_rate));
                }

                self.stretcher
                    .as_mut()
                    .unwrap()
                    .process(&self.resample_buf, &mut self.stretch_buf);

                if !self.stretch_buf.is_empty() {
                    let written = self
                        .output
                        .as_mut()
                        .unwrap()
                        .push_samples(&self.stretch_buf);
                    if written < self.stretch_buf.len() {
                        self.pending_out.clear();
                        self.pending_out
                            .extend_from_slice(&self.stretch_buf[written..]);
                        self.pending_offset = 0;
                    }
                }
                true
            }
            Ok(None) => {
                self.decoder_eof = true;
                self.flush_dsp_tail();
                if self.pending_out.is_empty() {
                    self.shared.eos_buffered.store(true, Ordering::Release);
                }
                true
            }
            Err(err) => {
                self.is_playing = false;
                self.shared.set_playing(false);
                (self.on_event)(EngineEvent::Error {
                    kind: err.kind,
                    message: err.message,
                });
                false
            }
        }
    }

    fn flush_dsp_tail(&mut self) {
        self.pending_out.clear();
        self.pending_offset = 0;

        if let Some(resampler) = self.resampler.as_mut() {
            resampler.flush(&mut self.resample_buf);
            if !self.resample_buf.is_empty() {
                if let Some(stretcher) = self.stretcher.as_mut() {
                    stretcher.process(&self.resample_buf, &mut self.stretch_buf);
                    self.pending_out.extend_from_slice(&self.stretch_buf);
                } else {
                    self.pending_out.extend_from_slice(&self.resample_buf);
                }
            }
        }

        if let Some(stretcher) = self.stretcher.as_mut() {
            stretcher.flush(&mut self.stretch_buf);
            self.pending_out.extend_from_slice(&self.stretch_buf);
        }

        if !self.pending_out.is_empty()
            && let Some(output) = self.output.as_mut()
        {
            let written = output.push_samples(&self.pending_out);
            if written >= self.pending_out.len() {
                self.pending_out.clear();
                self.pending_offset = 0;
            } else {
                self.pending_offset = written;
            }
        }
    }

    fn clear_pipeline(&mut self) {
        self.pending_out.clear();
        self.pending_offset = 0;
        if let Some(r) = self.resampler.as_mut() {
            r.reset();
        }
        if let Some(s) = self.stretcher.as_mut() {
            s.reset();
        }
    }

    fn current_position_secs(&self) -> f64 {
        let elapsed_secs = match self.output.as_ref() {
            Some(output) if output.sample_rate() > 0 => {
                (self.shared.frames_played() as f64 / output.sample_rate() as f64)
                    * (self.playback_rate as f64)
            }
            _ => 0.0,
        };
        let pos = self.base_pos_secs + elapsed_secs;
        match self.duration_secs {
            Some(dur) if dur > 0.0 => pos.clamp(0.0, dur),
            _ => pos.max(0.0),
        }
    }

    fn emit_time_update(&mut self) {
        self.last_time_emit = Instant::now();
        let pos = self.current_position_secs();
        (self.on_event)(EngineEvent::TimeUpdate(pos));
    }
}
