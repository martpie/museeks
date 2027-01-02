use std::f32::consts::PI;

pub const MIN_PLAYBACK_RATE: f32 = 0.5;
pub const MAX_PLAYBACK_RATE: f32 = 5.0;

pub fn normalize_playback_rate(rate: Option<f32>) -> f32 {
    match rate {
        Some(r) if r.is_finite() && (MIN_PLAYBACK_RATE..=MAX_PLAYBACK_RATE).contains(&r) => r,
        _ => 1.0,
    }
}

pub struct TimeStretcher {
    sample_rate: u32,
    channels: usize,
    rate: f32,
    window_frames: usize,
    synthesis_hop: usize,
    search_radius: usize,
    hann: Vec<f32>,
    input: Vec<f32>,
    overlap: Vec<f32>,
    prev_tail: Vec<f32>,
    has_prev: bool,
    analysis_pos: f64,
}

impl TimeStretcher {
    pub fn new(sample_rate: u32, channels: usize, rate: f32) -> Self {
        let channels = channels.max(1);
        let rate = normalize_playback_rate(Some(rate));
        let raw_window = ((sample_rate as f64) * 0.040).round() as usize;
        let window_frames = (raw_window.clamp(512, 4096) / 2) * 2;
        let synthesis_hop = window_frames / 2;
        let search_radius = (synthesis_hop / 2).max(16);

        let hann = (0..window_frames)
            .map(|i| 0.5 * (1.0 - (2.0 * PI * i as f32 / window_frames as f32).cos()))
            .collect();

        Self {
            sample_rate,
            channels,
            rate,
            window_frames,
            synthesis_hop,
            search_radius,
            hann,
            input: Vec::new(),
            overlap: vec![0.0; synthesis_hop * channels],
            prev_tail: vec![0.0; synthesis_hop * channels],
            has_prev: false,
            analysis_pos: 0.0,
        }
    }

    pub fn matches(&self, sample_rate: u32, channels: usize) -> bool {
        self.sample_rate == sample_rate && self.channels == channels.max(1)
    }

    pub fn set_rate(&mut self, rate: f32) {
        let normalized = normalize_playback_rate(Some(rate));
        if (self.rate - normalized).abs() > 1e-4 {
            self.rate = normalized;
            self.reset();
        }
    }

    pub fn is_passthrough(&self) -> bool {
        (self.rate - 1.0).abs() < 1e-4
    }

    pub fn reset(&mut self) {
        self.input.clear();
        self.overlap.fill(0.0);
        self.prev_tail.fill(0.0);
        self.has_prev = false;
        self.analysis_pos = 0.0;
    }

    pub fn process(&mut self, samples: &[f32], out: &mut Vec<f32>) {
        out.clear();
        if samples.is_empty() {
            return;
        }

        if self.is_passthrough() {
            out.extend_from_slice(samples);
            return;
        }

        self.input.extend_from_slice(samples);
        self.synthesize_available(out);
    }

    pub fn flush(&mut self, out: &mut Vec<f32>) {
        out.clear();
        if self.is_passthrough() {
            return;
        }

        let pad_frames = self.window_frames + self.search_radius + self.synthesis_hop;
        let available = self.input.len() / self.channels;
        if available > 0 && (self.analysis_pos as usize) < available {
            self.input
                .resize(self.input.len() + pad_frames * self.channels, 0.0);
            self.synthesize_available(out);
        }

        if self.has_prev {
            out.extend_from_slice(&self.overlap);
        }

        self.reset();
    }

    fn synthesize_available(&mut self, out: &mut Vec<f32>) {
        let ch = self.channels;
        let hop = self.synthesis_hop;
        let win = self.window_frames;
        let radius = self.search_radius;

        loop {
            let available_frames = self.input.len() / ch;
            let nominal = self.analysis_pos.round() as usize;
            let needed_end = nominal + radius + win + hop;
            if available_frames < needed_end {
                break;
            }

            let best_start = if !self.has_prev {
                nominal
            } else {
                let min_start = nominal.saturating_sub(radius);
                let max_start = nominal + radius;
                self.find_best_offset(min_start, max_start)
            };

            if !self.has_prev {
                let start_idx = best_start * ch;
                for f in 0..hop {
                    for c in 0..ch {
                        out.push(self.input[start_idx + f * ch + c]);
                    }
                }
                for f in 0..hop {
                    let w = self.hann[hop + f];
                    for c in 0..ch {
                        self.overlap[f * ch + c] =
                            self.input[start_idx + (hop + f) * ch + c] * w;
                    }
                }
                let tail_start = (best_start + hop) * ch;
                self.prev_tail
                    .copy_from_slice(&self.input[tail_start..tail_start + hop * ch]);
                self.has_prev = true;
            } else {
                let start_idx = best_start * ch;
                for f in 0..hop {
                    let w_in = self.hann[f];
                    for c in 0..ch {
                        let mixed = self.overlap[f * ch + c]
                            + self.input[start_idx + f * ch + c] * w_in;
                        out.push(mixed.clamp(-1.0, 1.0));
                    }
                }
                for f in 0..hop {
                    let w_out = self.hann[hop + f];
                    for c in 0..ch {
                        self.overlap[f * ch + c] =
                            self.input[start_idx + (hop + f) * ch + c] * w_out;
                    }
                }
                let tail_start = (best_start + hop) * ch;
                self.prev_tail
                    .copy_from_slice(&self.input[tail_start..tail_start + hop * ch]);
            }

            self.analysis_pos += (hop as f64) * (self.rate as f64);

            let current_frames = self.input.len() / ch;
            let safe_discard = (self.analysis_pos.floor() as usize)
                .saturating_sub(radius + 1)
                .min(current_frames);
            if safe_discard >= win {
                self.input.drain(..safe_discard * ch);
                self.analysis_pos -= safe_discard as f64;
            }
        }
    }

    fn find_best_offset(&self, min_start: usize, max_start: usize) -> usize {
        let ch = self.channels;
        let hop = self.synthesis_hop;
        let stride = 2usize;

        let mut best_offset = (min_start + max_start) / 2;
        let mut best_score = f32::NEG_INFINITY;

        let mut ref_energy = 0.0f32;
        let mut f = 0;
        while f < hop {
            let mut s = 0.0f32;
            for c in 0..ch {
                s += self.prev_tail[f * ch + c];
            }
            ref_energy += s * s;
            f += stride;
        }
        if ref_energy < 1e-9 {
            return best_offset;
        }

        for candidate in min_start..=max_start {
            let base = candidate * ch;
            let mut dot = 0.0f32;
            let mut cand_energy = 0.0f32;
            let mut frame = 0;
            while frame < hop {
                let mut r_sum = 0.0f32;
                let mut c_sum = 0.0f32;
                let idx = frame * ch;
                for c in 0..ch {
                    r_sum += self.prev_tail[idx + c];
                    c_sum += self.input[base + idx + c];
                }
                dot += r_sum * c_sum;
                cand_energy += c_sum * c_sum;
                frame += stride;
            }

            let denom = (ref_energy * cand_energy).sqrt();
            let score = if denom > 1e-9 { dot / denom } else { 0.0 };
            if score > best_score {
                best_score = score;
                best_offset = candidate;
            }
        }

        best_offset
    }
}
