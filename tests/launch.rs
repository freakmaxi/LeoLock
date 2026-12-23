// Release builds ignore the test launcher.
#![cfg(debug_assertions)]
use std::{
    fs, io,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread::sleep,
    time::Duration,
};

fn prepare(name: &str, launcher: &str) -> io::Result<PathBuf> {
    let root = std::env::temp_dir().join(format!("leolock-{name}-{}", std::process::id()));
    fs::create_dir_all(root.join("data"))?;
    let path = root.join("mu-general.sh");
    fs::write(&path, format!("#!/bin/sh\n{launcher}\n"))?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))?;
    Ok(root)
}
fn worker(root: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_leolock"));
    command
        .env("LEOLOCK_TEST_LAUNCH", root)
        .arg(root.join("data"))
        .arg(root.join("now.json"))
        .args(["--library", "mu", "Test", "mgba_libretro.so"])
        .arg("/mnt/mmc/ROMS/gba/Test.zip");
    command
}

#[test]
fn library_route_passes_on_the_launcher_exit_code() -> io::Result<()> {
    // Pickles exits with 64 to ask muOS for a switch to another game.
    for code in [0, 64] {
        let root = prepare(&format!("code-{code}"), &format!("exit {code}"))?;
        assert_eq!(worker(&root).output()?.status.code(), Some(code));
        fs::remove_dir_all(root)?;
    }
    Ok(())
}

#[test]
fn failed_checkpoint_keeps_counting_a_running_game() -> io::Result<()> {
    let root = prepare(
        "checkpoint",
        "while [ ! -e \"${0%/*}/stop\" ]; do sleep 0.1; done",
    )?;
    let data = root.join("data");
    let mut played = 0;
    let mut play = |paused: u8, steps: u32| -> io::Result<()> {
        for _ in 0..steps {
            played += u64::from(paused == 0);
            let text = serde_json::json!({"name":"Test","folder":"gba","core":"mgba","menu":0,"paused":paused,"played":played,"updated":chrono::Utc::now().timestamp()});
            fs::write(root.join("now.tmp"), text.to_string())?;
            fs::rename(root.join("now.tmp"), root.join("now.json"))?;
            sleep(Duration::from_secs(1));
        }
        Ok(())
    };
    let child = worker(&root).stderr(Stdio::piped()).spawn()?;
    play(0, 3)?;
    fs::set_permissions(&data, fs::Permissions::from_mode(0o555))?;
    play(1, 2)?;
    let missing = !data.join("usage.json").exists();
    play(0, 3)?;
    fs::set_permissions(&data, fs::Permissions::from_mode(0o755))?;
    fs::write(root.join("stop"), "")?;
    let out = child.wait_with_output()?;
    let log = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success() && missing, "{log}");
    assert!(log.contains("checkpoint failed, still counting"), "{log}");
    let ledger: serde_json::Value = serde_json::from_slice(&fs::read(data.join("usage.json"))?)?;
    let total: u64 = ledger["milliseconds"]
        .as_object()
        .expect("map")
        .values()
        .filter_map(|v| v.as_u64())
        .sum();
    // About two seconds on each side of the pause.
    assert!((3000..=5000).contains(&total), "{total} {log}");
    fs::remove_dir_all(root)
}
