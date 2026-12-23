use std::{
    io::{self, Write},
    process::{Command, Stdio},
};
pub fn level(ms: u64) -> Option<u8> {
    match ms {
        0 => Some(0),
        1..=60000 => Some(1),
        60001..=300000 => Some(5),
        _ => None,
    }
}
pub fn notify(minutes: u8, retro: bool) {
    eprintln!("warning minutes={minutes}");
    if retro {
        crate::retroarch::message(minutes);
    }
    std::thread::spawn(move || {
        if let Err(e) = chime(minutes) {
            eprintln!("audio unavailable: {e}")
        }
    });
}
fn chime(minutes: u8) -> io::Result<()> {
    let mut player = Command::new("aplay")
        .args([
            "-q", "-D", "pipewire", "-t", "raw", "-f", "S16_LE", "-r", "48000", "-c", "2",
        ])
        .stdin(Stdio::piped())
        .spawn()?;
    let mut data = vec![];
    for hz in [659., 784., 880., 659.].iter().take(match minutes {
        5 => 2,
        1 => 3,
        _ => 4,
    }) {
        for i in 0..9600 {
            let phase = i as f32 / 9600.;
            let v = (5000.
                * (std::f32::consts::PI * phase).sin()
                * (std::f32::consts::TAU * phase * 0.2 * hz).sin()) as i16;
            data.extend_from_slice(&v.to_le_bytes());
            data.extend_from_slice(&v.to_le_bytes());
        }
    }
    let result = player
        .stdin
        .take()
        .ok_or_else(|| io::Error::other("no audio input"))?
        .write_all(&data);
    if !player.wait()?.success() {
        return Err(io::Error::other("aplay failed"));
    }
    result
}
#[test]
fn thresholds_include_exact_boundaries() {
    assert_eq!(
        [300001, 300000, 60001, 60000, 1, 0].map(level),
        [None, Some(5), Some(5), Some(1), Some(1), Some(0)]
    );
}
