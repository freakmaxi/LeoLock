use std::{
    fs, io,
    process::{self, Command},
    thread::sleep,
    time::Duration,
};

#[test]
fn locks_flushes_restarts_and_preserves_invalid_state() -> io::Result<()> {
    let dir = std::env::temp_dir().join(format!("leolock-test-{}", process::id()));
    fs::create_dir(&dir)?;
    let source = dir.join("now.json");
    let disabled = dir.join("DISABLE");
    let ledger = dir.join("usage.json");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_leolock"));
    cmd.arg(&dir).arg(&source);
    let publish = |played| {
        fs::write(&source,serde_json::json!({"name":"A","folder":"B","core":"C","menu":0,"paused":0,"played":played}).to_string())
    };
    publish(0)?;
    let mut child = cmd.spawn()?;
    sleep(Duration::from_millis(400));
    let duplicate = cmd.output()?;
    publish(1)?;
    sleep(Duration::from_millis(1100));
    fs::write(&disabled, "")?;
    assert!(child.wait()?.success());
    assert!(!duplicate.status.success());
    assert!(cmd.status()?.success());
    let saved = fs::read(&ledger)?;
    let value: serde_json::Value = serde_json::from_slice(&saved)?;
    assert_eq!(
        value["milliseconds"]
            .as_object()
            .expect("map")
            .values()
            .next(),
        Some(&serde_json::json!(1000))
    );
    fs::remove_file(&disabled)?;
    let mut restarted = cmd.spawn()?;
    sleep(Duration::from_millis(500));
    fs::write(&disabled, "")?;
    assert!(restarted.wait()?.success());
    assert_eq!(fs::read(&ledger)?, saved);
    fs::remove_file(&disabled)?;
    fs::write(&ledger, "broken")?;
    assert!(!cmd.output()?.status.success());
    assert_eq!(fs::read(&ledger)?, b"broken");
    fs::remove_dir_all(dir)
}

#[test]
fn diagnostic_records_pause_without_content_names() -> io::Result<()> {
    let dir = std::env::temp_dir().join(format!("leolock-diag-{}", process::id()));
    fs::create_dir(&dir)?;
    let source = dir.join("now.json");
    let publish = |paused| {
        fs::write(&source,serde_json::json!({"name":"PrivateTitle","folder":"PrivateFolder","core":"C","menu":0,"paused":paused,"played":12}).to_string())
    };
    publish(0)?;
    let mut child = Command::new(env!("CARGO_BIN_EXE_leolock"))
        .arg(&dir)
        .arg(&source)
        .arg("--diagnostic")
        .spawn()?;
    sleep(Duration::from_millis(500));
    publish(1)?;
    sleep(Duration::from_millis(1100));
    fs::write(dir.join("DISABLE"), "")?;
    assert!(child.wait()?.success());
    let log = fs::read_to_string(dir.join("sessions.log"))?;
    assert!(!log.contains("Private"));
    let rows: Vec<serde_json::Value> = log
        .lines()
        .map(serde_json::from_str)
        .collect::<Result<_, _>>()?;
    assert_eq!(rows[0]["status"], "active flags");
    assert_eq!(rows[1]["status"], "paused");
    assert_eq!(rows[2]["status"], "disabled");
    assert_eq!(rows[2]["run_ms"], 0);
    assert!(dir.join("environment.json").exists());
    fs::remove_dir_all(dir)
}

#[test]
fn exhausted_shared_quota_blocks_both_launchers_before_rom_access() -> io::Result<()> {
    let dir = std::env::temp_dir().join(format!("leolock-gate-{}", process::id()));
    fs::create_dir(&dir)?;
    let day = chrono::Local::now().date_naive().to_string();
    fs::write(dir.join("policy.json"), r#"{"minutes":[3,3,3,3,3,3,3]}"#)?;
    let ledger = serde_json::json!({"version":1,"milliseconds":{(day):180000}}).to_string();
    fs::write(dir.join("usage.json"), &ledger)?;
    for flag in ["--quota-a", "--quota-b"] {
        let output = Command::new(env!("CARGO_BIN_EXE_leolock"))
            .arg(&dir)
            .arg(dir.join("now.json"))
            .arg(flag)
            .output()?;
        assert!(output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("launch declined"));
    }
    assert_eq!(fs::read_to_string(dir.join("usage.json"))?, ledger);
    fs::remove_dir_all(dir)
}
