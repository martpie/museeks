use std::path::PathBuf;

use crate::libs::audio::decoder::{PlayerErrorKind, TrackDecoder, remix_channels};
use crate::libs::audio::resampler::AudioResampler;
use crate::libs::audio::timestretch::{TimeStretcher, normalize_playback_rate};

#[test]
fn decodes_mp3_test_asset() {
    let mp3_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../src/__tests__/assets/whiskey-blues.mp3");
    let mut decoder = TrackDecoder::open(&mp3_path).expect("should open mp3 asset");
    let spec = decoder.spec();
    assert!(spec.sample_rate > 0);
    assert!(spec.channels >= 1);

    let mut buf = Vec::new();
    let mut total_samples = 0usize;
    let mut packets = 0usize;
    while packets < 20 {
        match decoder.decode_next(&mut buf).expect("decode packet") {
            Some((rate, ch)) => {
                assert_eq!(rate, spec.sample_rate);
                assert!(ch >= 1);
                total_samples += buf.len();
                packets += 1;
            }
            None => break,
        }
    }
    assert!(total_samples > 0);

    let landed = decoder.seek(1.0).expect("seek should succeed");
    assert!(landed >= 0.0);
    let after_seek = decoder
        .decode_next(&mut buf)
        .expect("decode after seek should succeed");
    assert!(after_seek.is_some());
}

#[test]
fn open_missing_file_returns_not_found() {
    let err = TrackDecoder::open(PathBuf::from("/nonexistent/museeks-missing.mp3").as_path())
        .err()
        .expect("missing file should fail");
    assert_eq!(err.kind, PlayerErrorKind::NotFound);
}

#[test]
fn opus_decoder_is_registered_in_symphonia_codec_registry() {
    use symphonia::core::codecs::audio::well_known::CODEC_ID_OPUS;
    use symphonia::core::codecs::audio::{AudioCodecParameters, AudioDecoderOptions};
    use symphonia::core::codecs::registry::CodecRegistry;
    use symphonia::core::common::Tier;
    use symphonia::core::packet::PacketRef;
    use symphonia::core::units::{Duration, Timestamp};
    use symphonia_opus::OpusDecoder;

    let mut codecs = CodecRegistry::new();
    symphonia::default::register_enabled_codecs(&mut codecs);
    codecs.register_audio_decoder_at_tier::<OpusDecoder>(Tier::Fallback);

    let opus_head: [u8; 19] = [
        b'O', b'p', b'u', b's', b'H', b'e', b'a', b'd', 1, 2, 0x38, 0x01, 0x80, 0xBB, 0x00, 0x00,
        0x00, 0x00, 0,
    ];
    let mut params = AudioCodecParameters::new();
    params
        .for_codec(CODEC_ID_OPUS)
        .with_extra_data(Box::new(opus_head));

    let mut decoder = codecs
        .make_audio_decoder(&params, &AudioDecoderOptions::default())
        .expect("OpusDecoder should instantiate");
    let packet_bytes = [0xFCu8, 0xFF, 0xFE];
    let packet = PacketRef::new(
        0,
        Timestamp::from(0u32),
        Duration::from(960u64),
        &packet_bytes,
    );
    let decoded = decoder.decode_ref(&packet).expect("decode opus frame");
    assert_eq!(decoded.frames(), 960);
}

#[test]
fn resampler_passthrough_and_rate_conversion() {
    let input: Vec<f32> = (0..4410 * 2)
        .map(|i| ((i as f32) * 0.01).sin() * 0.5)
        .collect();

    let mut passthrough = AudioResampler::new(44_100, 44_100, 2);
    let mut out = Vec::new();
    passthrough.process(&input, &mut out);
    assert_eq!(out, input);

    let mut upsampler = AudioResampler::new(44_100, 48_000, 2);
    let mut resampled = Vec::new();
    let mut chunk_out = Vec::new();
    for chunk in input.chunks(512 * 2) {
        upsampler.process(chunk, &mut chunk_out);
        resampled.extend_from_slice(&chunk_out);
    }
    upsampler.flush(&mut chunk_out);
    resampled.extend_from_slice(&chunk_out);

    let out_frames = resampled.len() / 2;
    let expected = (4410.0 * 48_000.0 / 44_100.0) as usize;
    assert!(
        (out_frames as isize - expected as isize).unsigned_abs() < 400,
        "expected ~{} frames, got {}",
        expected,
        out_frames
    );
    assert!(resampled.iter().all(|s| s.is_finite()));
}

#[test]
fn timestretcher_passthrough_and_speed_ratios() {
    assert_eq!(normalize_playback_rate(None), 1.0);
    assert_eq!(normalize_playback_rate(Some(0.1)), 1.0);
    assert_eq!(normalize_playback_rate(Some(10.0)), 1.0);
    assert_eq!(normalize_playback_rate(Some(f32::NAN)), 1.0);
    assert_eq!(normalize_playback_rate(Some(1.5)), 1.5);

    let sr = 48_000u32;
    let channels = 2usize;
    let frames = sr as usize;
    let mut sine = Vec::with_capacity(frames * channels);
    for i in 0..frames {
        let v = (2.0 * std::f32::consts::PI * 440.0 * i as f32 / sr as f32).sin() * 0.5;
        sine.push(v);
        sine.push(v);
    }

    let mut unity = TimeStretcher::new(sr, channels, 1.0);
    let mut out = Vec::new();
    unity.process(&sine, &mut out);
    assert_eq!(out.len(), sine.len());

    for rate in [0.5f32, 1.5, 2.0, 5.0] {
        let mut stretcher = TimeStretcher::new(sr, channels, rate);
        let mut collected = Vec::new();
        let mut tmp = Vec::new();
        for chunk in sine.chunks(1024 * channels) {
            stretcher.process(chunk, &mut tmp);
            collected.extend_from_slice(&tmp);
        }
        stretcher.flush(&mut tmp);
        collected.extend_from_slice(&tmp);

        let out_frames = collected.len() / channels;
        let expected_frames = (frames as f64 / rate as f64) as usize;
        let tolerance = (expected_frames as f64 * 0.20).max(2048.0) as usize;
        assert!(
            (out_frames as isize - expected_frames as isize).unsigned_abs() <= tolerance,
            "rate {}: expected ~{} frames, got {}",
            rate,
            expected_frames,
            out_frames
        );
        assert!(collected.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
    }
}

#[test]
fn remix_channels_handles_mono_stereo_and_surround() {
    let mut out = Vec::new();
    remix_channels(&[0.5, -0.5], 1, 2, &mut out);
    assert_eq!(out, vec![0.5, 0.5, -0.5, -0.5]);

    remix_channels(&[0.2, 0.6, -0.4, 0.0], 2, 1, &mut out);
    assert_eq!(out, vec![0.4, -0.2]);

    remix_channels(&[0.2, 0.3, 0.4, 0.0, 0.1, 0.1], 6, 2, &mut out);
    assert_eq!(out.len(), 2);
    assert!(out.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
}
