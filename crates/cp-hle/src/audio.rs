//! Pure zero-`unsafe` Xbox audio mixer & XMA2 packet framing (`xapu.dll` / `XAudio2`) (`AUD-01`).

use std::collections::VecDeque;

/// Standard Xbox Series output sample rate (48 kHz).
pub const XBOX_SAMPLE_RATE: u32 = 48_000;

/// Parsed 32-bit big-endian Xbox XMA2 packet header (2048-byte packets).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XmaPacketHeader {
    /// Number of XMA frames beginning in this packet (`0..=63`).
    pub frame_count: u8,
    /// Bit offset to the first complete frame inside the packet payload.
    pub frame_offset_bits: u16,
    /// Packet metadata / stream selector (`0..=7`).
    pub metadata: u8,
    /// Number of packets to skip before the next packet of this stream.
    pub packet_skip_count: u8,
}

impl XmaPacketHeader {
    /// Parses a 4-byte big-endian XMA2 packet header.
    ///
    /// # Errors
    /// Returns an error string if `bytes.len() < 4`.
    pub fn parse(bytes: &[u8]) -> Result<Self, &'static str> {
        let raw: [u8; 4] = bytes
            .get(0..4)
            .ok_or("XMA2 packet header truncated")?
            .try_into()
            .map_err(|_| "XMA2 packet header truncated")?;
        let word = u32::from_be_bytes(raw);
        Ok(Self {
            frame_count: ((word >> 26) & 0x3F) as u8,
            frame_offset_bits: ((word >> 11) & 0x7FFF) as u16,
            metadata: ((word >> 8) & 0x7) as u8,
            packet_skip_count: (word & 0xFF) as u8,
        })
    }
}

/// Single `XAudio2` / `xapu` source voice holding queued stereo `f32` samples.
#[derive(Debug, Clone)]
pub struct AudioVoice {
    gain: f32,
    playing: bool,
    samples: VecDeque<f32>,
}

impl AudioVoice {
    /// Creates a new stopped voice with unit gain (`1.0`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            gain: 1.0,
            playing: false,
            samples: VecDeque::new(),
        }
    }

    /// Sets linear voice gain (clamped to `[0.0, 4.0]`).
    pub fn set_gain(&mut self, gain: f32) {
        self.gain = gain.clamp(0.0, 4.0);
    }

    /// Starts or stops playback on this voice.
    pub fn set_playing(&mut self, playing: bool) {
        self.playing = playing;
    }

    /// Submits interleaved stereo signed 16-bit PCM samples, normalizing to `[-1.0, 1.0]`.
    pub fn submit_pcm16(&mut self, pcm: &[i16]) {
        for &s in pcm {
            self.samples.push_back(f32::from(s) / 32_768.0);
        }
    }

    /// Submits interleaved stereo `f32` samples.
    pub fn submit_f32(&mut self, data: &[f32]) {
        self.samples.extend(data.iter().copied());
    }

    /// Returns the number of queued scalar samples remaining.
    #[must_use]
    pub fn queued_samples(&self) -> usize {
        self.samples.len()
    }
}

impl Default for AudioVoice {
    fn default() -> Self {
        Self::new()
    }
}

/// Multi-voice stereo `f32` mixer producing PipeWire/ALSA-ready frames at 48 kHz.
#[derive(Debug, Default)]
pub struct AudioMixer {
    voices: Vec<AudioVoice>,
    master_gain: f32,
}

impl AudioMixer {
    /// Creates a stereo mixer with unity master gain (`1.0`).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            voices: Vec::new(),
            master_gain: 1.0,
        }
    }

    /// Creates a new source voice and returns its handle index.
    pub fn create_voice(&mut self) -> usize {
        let id = self.voices.len();
        self.voices.push(AudioVoice::new());
        id
    }

    /// Returns mutable access to voice `id`.
    pub fn voice_mut(&mut self, id: usize) -> Option<&mut AudioVoice> {
        self.voices.get_mut(id)
    }

    /// Mixes `frames` stereo pairs (`frames * 2` `f32` samples) across all active voices,
    /// applying voice & master gain and clamping to `[-1.0, 1.0]`.
    #[must_use]
    pub fn mix_stereo_frames(&mut self, frames: usize) -> Vec<f32> {
        let count = frames.saturating_mul(2);
        let mut out = vec![0.0_f32; count];
        for voice in &mut self.voices {
            if !voice.playing {
                continue;
            }
            for dst in &mut out {
                if let Some(s) = voice.samples.pop_front() {
                    *dst += s * voice.gain;
                } else {
                    break;
                }
            }
        }
        for s in &mut out {
            *s = (*s * self.master_gain).clamp(-1.0, 1.0);
        }
        out
    }
}
