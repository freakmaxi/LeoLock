#![cfg(feature = "panel")]
use std::{io, process::Command, time::Instant};

#[test]
fn expired_screen_keeps_presenting_until_timeout_without_button_presses() -> io::Result<()> {
    let start = Instant::now();
    let out = Command::new(env!("CARGO_BIN_EXE_leolock"))
        .env("SDL_VIDEODRIVER", "dummy")
        .arg("--expired")
        .output()?;
    let log = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{log}");
    assert!(log.contains("--expired submitted 3 frames"), "{log}");
    let count: u64 = log
        .split_whitespace()
        .rev()
        .nth(1)
        .expect("frame count")
        .parse()
        .expect("number");
    assert!(count >= 10, "{log}");
    assert!(start.elapsed().as_secs() >= 4);
    Ok(())
}
#[test]
fn warnings_draw_without_input_and_return_automatically() -> io::Result<()> {
    for action in ["--five", "--one"] {
        let out = Command::new(env!("CARGO_BIN_EXE_leolock"))
            .env("SDL_VIDEODRIVER", "dummy")
            .arg(action)
            .output()?;
        let log = String::from_utf8_lossy(&out.stderr);
        assert!(
            out.status.success() && log.contains(&format!("{action} submitted 3 frames")),
            "{log}"
        );
    }
    Ok(())
}
