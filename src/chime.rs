use libpulse_binding::{
    error::PAErr,
    sample::{Format, Spec},
    stream::Direction,
};
use libpulse_simple_binding::Simple;
use std::f32::consts::TAU;

const RATE: u32 = 48_000;

fn tone(time: f32, frequency: f32) -> f32 {
    if !(0.0..0.22).contains(&time) {
        return 0.;
    }
    let gain = if time < 0.015 {
        0.14 * time / 0.015
    } else {
        0.14 * (0.001_f32 / 0.14).powf((time - 0.015) / 0.205)
    };
    gain * (TAU * frequency * time).sin()
}

fn samples() -> Vec<u8> {
    (0..RATE * 360 / 1000)
        .flat_map(|frame| {
            let t = frame as f32 / RATE as f32;
            (tone(t, 660.) + tone(t - 0.14, 880.)).to_le_bytes()
        })
        .collect()
}

pub fn play() -> Result<(), PAErr> {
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
    stream.write(&samples())?;
    stream.drain()
}
