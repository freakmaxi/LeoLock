use std::{fs, io, os::unix::fs::PermissionsExt, process::Command};

#[test]
fn routes_only_exact_assignments_and_honors_recovery() -> io::Result<()> {
    let root = std::env::temp_dir().join(format!("leo-routes-{}", std::process::id()));
    fs::create_dir(&root)?;
    fs::create_dir(root.join("data"))?;
    fs::create_dir(root.join("gba"))?;
    let rom = "/mnt/mmc/ROMS/gba/A & B.zip";
    let hook = include_str!("../packaging/family/library.sh")
        .replace("@ROM@", rom)
        .replace("@NAME@", "A & B")
        .replace("@CORE@", "mgba")
        .replace("@SYSTEM@", "gba")
        .replace("/run/muos/storage/application/LeoLock", ".")
        .replace("/opt/muos/share/info/content", ".")
        .replace("/opt/muos/script/launch", ".");
    fs::write(root.join("route"), hook)?;
    for host in ["mu", "lr"] {
        let path = root.join(format!("{host}-general.sh"));
        fs::write(&path, format!("#!/bin/sh\nprintf '%s' '{host}'\n"))?;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755))?;
    }
    fs::copy(env!("CARGO_BIN_EXE_leolock"), root.join("leolock"))?;
    fs::write(
        root.join("data/policy.json"),
        r#"{"minutes":[0,0,0,0,0,0,0]}"#,
    )?;
    let run = |path: &str| {
        Command::new("sh")
            .current_dir(&root)
            .args(["route", "A & B", "mgba_libretro.so", path])
            .output()
    };
    for (tag, host) in [("mu-mgba", "mu"), ("mgba", "lr"), ("ext-mgba", "")] {
        fs::write(
            root.join("gba/A & B.cfg"),
            format!("A & B\nmgba_libretro.so\nGBA\nGBA\n0\n{tag}\n"),
        )?;
        assert!(!run("other")?.status.success());
        let result = run(rom)?;
        if host.is_empty() {
            assert!(!result.status.success());
            continue;
        }
        assert!(result.status.success() && result.stdout.is_empty());
        fs::write(root.join("data/DISABLE"), "")?;
        assert_eq!(run(rom)?.stdout, host.as_bytes());
        fs::remove_file(root.join("data/DISABLE"))?;
    }
    assert_eq!(
        fs::read_to_string(root.join("data/diagnostic.log"))?
            .matches("library launch declined")
            .count(),
        2
    );
    fs::remove_dir_all(root)
}
