use std::{fs, io, os::unix::fs::PermissionsExt, process::Command};

#[test]
fn native_gate_declines_expired_play_and_recovers_without_worker() -> io::Result<()> {
    let root = std::env::temp_dir().join(format!("leolock-native-gate-{}", std::process::id()));
    fs::create_dir(&root)?;
    let data = root.join("data");
    fs::create_dir(&data)?;
    let hook = root.join("hook");
    let stock = root.join("stock");
    let worker = root.join("leolock");
    fs::write(&stock, "#!/bin/sh\nprintf '%s' \"$3\"\n")?;
    fs::set_permissions(&stock, fs::Permissions::from_mode(0o755))?;
    fs::copy(env!("CARGO_BIN_EXE_leolock"), &worker)?;
    fs::write(
        &hook,
        include_str!("../packaging/native/LeoLockNative.sh")
            .replace("app=/run/muos/storage/application/LeoLock-Enable", "app=.")
            .replace(
                "stock=/opt/muos/script/launch/mu-general.sh",
                "stock=./stock",
            ),
    )?;
    fs::write(data.join("policy.json"), r#"{"minutes":[0,0,0,0,0,0,0]}"#)?;
    let rom = "/mnt/mmc/ROMS/gba/LeoLockNative.gba";
    let launch = |game: &str| {
        Command::new("sh")
            .current_dir(&root)
            .arg(&hook)
            .args(["LeoLockNative", "mgba_libretro.so", game])
            .output()
    };
    assert!(!launch("Other.gba")?.status.success());
    let expired = launch(rom)?;
    assert!(expired.status.success() && expired.stdout.is_empty());
    assert!(fs::read_to_string(data.join("diagnostic.log"))?.contains("launch declined"));
    fs::write(data.join("DISABLE"), "")?;
    assert_eq!(launch(rom)?.stdout, rom.as_bytes());
    fs::remove_file(data.join("DISABLE"))?;
    fs::remove_file(worker)?;
    assert_eq!(launch(rom)?.stdout, rom.as_bytes());
    fs::remove_dir_all(root)
}
