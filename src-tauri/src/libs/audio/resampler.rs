use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{
    Async, Fft, FixedAsync, FixedSync, Indexing, Resampler, SincInterpolationParameters,
    SincInterpolationType, WindowFunction,
};

const CHUNK_SIZE: usize = 1024;

enum ResamplerImpl {
    Passthrough,
    Fft(Fft<f32>),
    Sinc(Async<f32>),
}

pub struct AudioResampler {
    inner: ResamplerImpl,
    channels: usize,
    input_rate: u32,
    output_rate: u32,
    pending: Vec<f32>,
    scratch_out: Vec<f32>,
}

impl AudioResampler {
    pub fn new(input_rate: u32, output_rate: u32, channels: usize) -> Self {
        let channels = channels.max(1);
        if input_rate == output_rate || input_rate == 0 || output_rate == 0 {
            return Self {
                inner: ResamplerImpl::Passthrough,
                channels,
                input_rate,
                output_rate,
                pending: Vec::new(),
                scratch_out: Vec::new(),
            };
        }

        let inner = match Fft::<f32>::new(
            input_rate as usize,
            output_rate as usize,
            CHUNK_SIZE,
            channels,
            FixedSync::Input,
        ) {
            Ok(fft) => ResamplerImpl::Fft(fft),
            Err(_) => {
                let ratio = output_rate as f64 / input_rate as f64;
                let params = SincInterpolationParameters {
                    sinc_len: 128,
                    f_cutoff: Some(0.95),
                    interpolation: SincInterpolationType::Cubic,
                    oversampling_factor: 128,
                    window: WindowFunction::BlackmanHarris2,
                };
                match Async::<f32>::new_sinc(ratio, 1.1, &params, CHUNK_SIZE, channels, FixedAsync::Input) {
                    Ok(sinc) => ResamplerImpl::Sinc(sinc),
                    Err(_) => ResamplerImpl::Passthrough,
                }
            }
        };

        Self {
            inner,
            channels,
            input_rate,
            output_rate,
            pending: Vec::new(),
            scratch_out: Vec::new(),
        }
    }

    pub fn matches(&self, input_rate: u32, output_rate: u32, channels: usize) -> bool {
        self.input_rate == input_rate
            && self.output_rate == output_rate
            && self.channels == channels.max(1)
    }

    pub fn process(&mut self, input: &[f32], out: &mut Vec<f32>) {
        out.clear();
        if input.is_empty() {
            return;
        }

        if matches!(self.inner, ResamplerImpl::Passthrough) {
            out.extend_from_slice(input);
            return;
        }

        self.pending.extend_from_slice(input);
        let ch = self.channels;

        loop {
            let needed_frames = self.input_frames_next();
            let available_frames = self.pending.len() / ch;
            if available_frames < needed_frames {
                break;
            }

            let out_frames_max = self.output_frames_max();
            self.scratch_out.resize(out_frames_max * ch, 0.0);

            let input_samples = needed_frames * ch;
            let result = {
                let in_adapter =
                    InterleavedSlice::new(&self.pending[..input_samples], ch, needed_frames);
                let out_adapter = InterleavedSlice::new_mut(
                    &mut self.scratch_out[..out_frames_max * ch],
                    ch,
                    out_frames_max,
                );
                match (in_adapter, out_adapter) {
                    (Ok(in_ad), Ok(mut out_ad)) => {
                        process_inner(&mut self.inner, &in_ad, &mut out_ad, None)
                    }
                    _ => None,
                }
            };

            if let Some((used_in, produced_out)) = result {
                let consumed_samples = (used_in * ch).min(self.pending.len());
                self.pending.drain(..consumed_samples);
                out.extend_from_slice(&self.scratch_out[..produced_out * ch]);
            } else {
                break;
            }
        }
    }

    pub fn flush(&mut self, out: &mut Vec<f32>) {
        out.clear();
        if matches!(self.inner, ResamplerImpl::Passthrough) {
            return;
        }

        let ch = self.channels;
        let remaining_frames = self.pending.len() / ch;
        if remaining_frames == 0 {
            return;
        }

        let needed_frames = self.input_frames_next();
        let required_samples = needed_frames * ch;
        if self.pending.len() < required_samples {
            self.pending.resize(required_samples, 0.0);
        }

        let out_frames_max = self.output_frames_max();
        self.scratch_out.resize(out_frames_max * ch, 0.0);

        let indexing = Indexing {
            input_offset: 0,
            output_offset: 0,
            partial_len: Some(remaining_frames),
            active_channels_mask: None,
        };

        let result = {
            let in_adapter =
                InterleavedSlice::new(&self.pending[..required_samples], ch, needed_frames);
            let out_adapter = InterleavedSlice::new_mut(
                &mut self.scratch_out[..out_frames_max * ch],
                ch,
                out_frames_max,
            );
            match (in_adapter, out_adapter) {
                (Ok(in_ad), Ok(mut out_ad)) => {
                    process_inner(&mut self.inner, &in_ad, &mut out_ad, Some(&indexing))
                }
                _ => None,
            }
        };

        self.pending.clear();
        if let Some((_, produced_out)) = result {
            let expected_frames = ((remaining_frames as f64) * (self.output_rate as f64)
                / (self.input_rate as f64))
                .ceil() as usize;
            let keep_frames = produced_out.min(expected_frames);
            out.extend_from_slice(&self.scratch_out[..keep_frames * ch]);
        }
    }

    pub fn reset(&mut self) {
        self.pending.clear();
        match &mut self.inner {
            ResamplerImpl::Passthrough => {}
            ResamplerImpl::Fft(r) => r.reset(),
            ResamplerImpl::Sinc(r) => r.reset(),
        }
    }

    fn input_frames_next(&self) -> usize {
        match &self.inner {
            ResamplerImpl::Passthrough => 0,
            ResamplerImpl::Fft(r) => r.input_frames_next(),
            ResamplerImpl::Sinc(r) => r.input_frames_next(),
        }
    }

    fn output_frames_max(&self) -> usize {
        match &self.inner {
            ResamplerImpl::Passthrough => 0,
            ResamplerImpl::Fft(r) => r.output_frames_max(),
            ResamplerImpl::Sinc(r) => r.output_frames_max(),
        }
    }
}

fn process_inner(
    inner: &mut ResamplerImpl,
    in_ad: &InterleavedSlice<&[f32]>,
    out_ad: &mut InterleavedSlice<&mut [f32]>,
    indexing: Option<&Indexing>,
) -> Option<(usize, usize)> {
    match inner {
        ResamplerImpl::Passthrough => None,
        ResamplerImpl::Fft(r) => r.process_into_buffer(in_ad, out_ad, indexing).ok(),
        ResamplerImpl::Sinc(r) => r.process_into_buffer(in_ad, out_ad, indexing).ok(),
    }
}
