//! Tests for `xapu`/`XAudio2` stereo mixer + XMA2 packet headers (`AUD-01`) and
//! `bink2` header + BT.709 YUV420→RGBA8 conversion (`VID-01`).

use cp_hle::{AudioMixer, Bink2Header, XmaPacketHeader, yuv420_to_rgba8};

#[test]
fn audio_mixer_mixes_pcm16_and_f32_voices_and_parses_xma2_header()
-> Result<(), Box<dyn std::error::Error>> {
    // XMA2 packet header: frame_count=3, frame_offset_bits=64, metadata=1, skip=2
    let word: u32 = (3 << 26) | (64 << 11) | (1 << 8) | 2;
    let hdr = XmaPacketHeader::parse(&word.to_be_bytes())?;
    assert_eq!(hdr.frame_count, 3);
    assert_eq!(hdr.frame_offset_bits, 64);
    assert_eq!(hdr.metadata, 1);
    assert_eq!(hdr.packet_skip_count, 2);

    let mut mixer = AudioMixer::new();
    let v0 = mixer.create_voice();
    let v1 = mixer.create_voice();
    if let Some(voice) = mixer.voice_mut(v0) {
        voice.submit_pcm16(&[16_384, -16_384]); // [+0.5, -0.5]
        voice.set_playing(true);
    }
    if let Some(voice) = mixer.voice_mut(v1) {
        voice.submit_f32(&[0.25, 0.25]);
        voice.set_gain(1.0);
        voice.set_playing(true);
    }
    let out = mixer.mix_stereo_frames(1);
    assert_eq!(out.len(), 2);
    assert!((out[0] - 0.75).abs() < 1e-4);
    assert!((out[1] - (-0.25)).abs() < 1e-4);
    Ok(())
}

#[test]
fn parses_bink2_header_and_converts_bt709_yuv420_to_rgba8() -> Result<(), Box<dyn std::error::Error>> {
    let mut hdr_bytes = vec![0u8; 36];
    hdr_bytes[0..4].copy_from_slice(b"KB2i");
    hdr_bytes[8..12].copy_from_slice(&120u32.to_le_bytes()); // frame_count
    hdr_bytes[20..24].copy_from_slice(&1920u32.to_le_bytes()); // width
    hdr_bytes[24..28].copy_from_slice(&1080u32.to_le_bytes()); // height
    hdr_bytes[28..32].copy_from_slice(&60u32.to_le_bytes()); // fps_num
    hdr_bytes[32..36].copy_from_slice(&1u32.to_le_bytes()); // fps_den

    let hdr = Bink2Header::parse(&hdr_bytes)?;
    assert_eq!(hdr.frame_count, 120);
    assert_eq!((hdr.width, hdr.height), (1920, 1080));
    assert_eq!(hdr.frame_duration_us(), 16_666);

    // Pure white in limited-range YUV: Y=235, U=128, V=128 -> RGBA (255, 255, 255, 255)
    let rgba = yuv420_to_rgba8(&[235, 235, 235, 235], &[128], &[128], [2, 2]);
    assert_eq!(rgba.len(), 4);
    assert_eq!(rgba[0], [255, 255, 255, 255]);
    Ok(())
}
