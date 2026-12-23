use libpulse_binding::{
    error::PAErr,
    sample::{Format, Spec},
    stream::Direction,
};
use libpulse_simple_binding::Simple;
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

const RATE: u32 = 48_000;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum ChimeSound {
    #[default]
    Chime,
    Bell,
    Digital,
    Soft,
}

impl ChimeSound {
    pub const OPTIONS: [(Self, &'static str); 4] = [
        (Self::Chime, "Chime"),
        (Self::Bell, "Bell"),
        (Self::Digital, "Digital"),
        (Self::Soft, "Soft"),
    ];
}

fn tone(time: f32, frequency: f32, duration: f32, peak: f32) -> f32 {
    if !(0.0..duration).contains(&time) {
        return 0.;
    }
    let attack = 0.015_f32.min(duration * 0.2);
    let gain = if time < attack {
        peak * time / attack
    } else {
        peak * (0.001_f32 / peak).powf((time - attack) / (duration - attack))
    };
    gain * (TAU * frequency * time).sin()
}

fn samples(sound: ChimeSound, volume: u8) -> Vec<u8> {
    let scale = (volume.min(100) as f32 / 100.).powi(2);
    let duration_ms: u32 = match sound {
        ChimeSound::Chime => 360,
        ChimeSound::Bell => 650,
        ChimeSound::Digital => 420,
        ChimeSound::Soft => 560,
    };
    (0..RATE * duration_ms / 1000)
        .flat_map(|frame| {
            let t = frame as f32 / RATE as f32;
            let sample = match sound {
                ChimeSound::Chime => {
                    tone(t, 660., 0.22, 0.14) + tone(t - 0.14, 880., 0.22, 0.14)
                }
                ChimeSound::Bell => {
                    tone(t, 523.25, 0.65, 0.12)
                        + tone(t, 1046.5, 0.45, 0.06)
                        + tone(t, 1568., 0.30, 0.03)
                }
                ChimeSound::Digital => {
                    tone(t, 1000., 0.09, 0.12)
                        + tone(t - 0.14, 1000., 0.09, 0.12)
                        + tone(t - 0.28, 1000., 0.12, 0.12)
                }
                ChimeSound::Soft => {
                    tone(t, 587.33, 0.24, 0.10)
                        + tone(t - 0.16, 440., 0.24, 0.10)
                        + tone(t - 0.32, 349.23, 0.24, 0.10)
                }
            };
            (sample * scale).to_le_bytes()
        })
        .collect()
}

pub fn play(sound: ChimeSound, volume: u8) -> Result<(), PAErr> {
    if volume == 0 {
        return Ok(());
    }
    let spec = Spec {
        format: Format::F32le,
        channels: 1,
        rate: RATE,
    };
    let stream = Simple::new(
        None,
        "Tomate",
        Direction::Playback,
        None,
        "Timer complete",
        &spec,
        None,
        None,
    )?;
    stream.write(&samples(sound, volume))?;
    stream.drain()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_chime_sound_produces_distinct_non_empty_samples() {
        let all: Vec<Vec<u8>> = ChimeSound::OPTIONS
            .into_iter()
            .map(|(sound, _)| samples(sound, 100))
            .collect();
        for (i, a) in all.iter().enumerate() {
            assert!(!a.is_empty());
            for (j, b) in all.iter().enumerate() {
                if i != j {
                    assert_ne!(a, b);
                }
            }
        }
    }

    #[test]
    fn volume_scales_sample_amplitude_and_zero_is_silent() {
        let peak = |vol| {
            samples(ChimeSound::Chime, vol)
                .chunks_exact(4)
                .map(|c| f32::from_le_bytes(c.try_into().unwrap()).abs())
                .fold(0.0_f32, f32::max)
        };
        assert_eq!(peak(0), 0.0);
        assert!(peak(50) > 0.0);
        assert!(peak(50) < peak(100));
    }
}
