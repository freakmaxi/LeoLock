// Device-only, explicit Applications actions. No boot integration.
use crate::{quota::Policy, trial::Game};
use std::{
    fs::{self, File},
    io::{self, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::Path,
};

const SCRIPT: &[u8] = include_bytes!("../packaging/native/LeoLockNative.sh");
const HOOK: &str = "LeoLockNative.sh";
pub(crate) const OVERRIDES: &str = "/opt/muos/share/info/override";
const APP: &str = "/run/muos/storage/application/LeoLock-Enable";
const POLICY: &[u8] = b"{\"minutes\":[3,3,3,3,3,3,3],\"extra_minutes\":{}}\n";

pub(crate) fn check_owned(path: &Path, script: &[u8]) -> io::Result<bool> {
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e),
    };
    if !meta.is_file() || meta.len() != script.len() as u64 || fs::read(path)? != script {
        return Err(io::Error::other(
            "foreign or changed override, left untouched",
        ));
    }
    Ok(true)
}

#[cfg(target_os = "linux")]
fn publish(tmp: &Path, path: &Path) -> io::Result<()> {
    use rustix::fs::{CWD, RenameFlags, renameat_with};
    renameat_with(CWD, tmp, CWD, path, RenameFlags::NOREPLACE)?;
    Ok(())
}
#[cfg(not(target_os = "linux"))]
fn publish(tmp: &Path, path: &Path) -> io::Result<()> {
    fs::hard_link(tmp, path)?;
    fs::remove_file(tmp)
}

fn update(root: &Path, enable: bool) -> io::Result<()> {
    set_hook(root, HOOK, SCRIPT, enable)
}
pub(crate) fn set_hook(
    root: &Path,
    file_name: &str,
    script: &[u8],
    enable: bool,
) -> io::Result<()> {
    let path = root.join(file_name);
    let exists = check_owned(&path, script)?;
    if !enable {
        if exists {
            fs::remove_file(path)?;
            File::open(root)?.sync_all()?;
        }
        return Ok(());
    }
    if exists {
        if fs::metadata(path)?.permissions().mode() & 0o111 == 0 {
            return Err(io::Error::other("override not executable"));
        }
        return Ok(());
    }
    if !root.try_exists()? {
        fs::create_dir(root)?;
    }
    // Publish complete content with no replacement, even on a racing install.
    let tmp = root.join(format!(".leolock-{}.tmp", std::process::id()));
    let mut file = File::options()
        .create_new(true)
        .write(true)
        .mode(0o755)
        .open(&tmp)?;
    let result = (|| -> io::Result<()> {
        file.write_all(script)?;
        file.sync_all()?;
        publish(&tmp, &path)
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(tmp);
        return Err(e);
    }
    File::open(root)?.sync_all()
}

pub fn setup(enable: bool) -> io::Result<()> {
    let root = Path::new(OVERRIDES);
    eprintln!(
        "{} enable={enable} target={OVERRIDES}/{HOOK}",
        chrono::Local::now()
    );
    if enable {
        let app = Path::new(APP);
        let local = fs::canonicalize("leolock")?;
        use std::os::unix::fs::MetadataExt;
        let here = fs::metadata(local)?;
        let mounted = fs::metadata(app.join("leolock"))?;
        if (here.dev(), here.ino()) != (mounted.dev(), mounted.ino()) {
            return Err(io::Error::other("wrong application storage card"));
        }
        if !app.join("leolock").is_file()
            || !Path::new("/opt/muos/script/launch/mu-general.sh").is_file()
        {
            return Err(io::Error::other(
                "application storage or muOS launcher unavailable",
            ));
        }
        Game::Native.verify()?;
        let data = app.join("data");
        if data.join("DISABLE").try_exists()? {
            return Err(io::Error::other("DISABLE present"));
        }
        let policy = data.join("policy.json");
        if !policy.try_exists()? {
            let mut f = File::create_new(policy)?;
            f.write_all(POLICY)?;
            f.sync_all()?;
        }
        Policy::load(&data)?;
    }
    update(root, enable)?;
    eprintln!("completed enable={enable}");
    Ok(())
}

#[cfg(feature = "panel")]
fn route(game: Game) -> io::Result<String> {
    let mode = match game {
        Game::Family => "--family",
        Game::Kart => "--kart",
        _ => return Err(io::Error::other("unsupported game")),
    };
    let title = game.name();

    let script = include_str!("../packaging/family/route.sh")
        .replace("@TITLE@", title)
        .replace("@FILE@", game.rom().rsplit('/').next().expect("fixed path"))
        .replace("@MODE@", mode);
    Ok(script)
}
#[cfg(feature = "panel")]
pub fn family_hook(game: Game, change: Option<bool>) -> io::Result<bool> {
    let script = route(game)?;
    let file = format!("{}.sh", game.name());
    let root = Path::new(OVERRIDES);
    if let Some(enable) = change {
        if enable {
            game.verify()?;
            let app = Path::new("/run/muos/storage/application/LeoLock");
            use std::os::unix::fs::MetadataExt;
            let here = fs::metadata("leolock")?;
            let mounted = fs::metadata(app.join("leolock"))?;
            if (here.dev(), here.ino()) != (mounted.dev(), mounted.ino())
                || !app.join("data/policy.json").is_file()
                || app.join("data/DISABLE").try_exists()?
            {
                return Err(io::Error::other("check storage and DISABLE"));
            }
        }
        set_hook(root, &file, script.as_bytes(), enable)?;
    }
    check_owned(&root.join(file), script.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "panel")]
    #[test]
    fn family_routes_are_explicit_and_decline_unrelated_files() -> io::Result<()> {
        use std::process::Command;
        assert!(route(Game::Native).is_err());
        let root = std::env::temp_dir().join(format!("family-routes-{}", std::process::id()));
        fs::create_dir(&root)?;
        for (game, flag) in [(Game::Family, "--family"), (Game::Kart, "--kart")] {
            let script = route(game)?
                .replace("app=/run/muos/storage/application/LeoLock", "app=.")
                .replace(
                    "stock=/opt/muos/script/launch/mu-general.sh",
                    "stock=/bin/echo",
                );
            assert!(script.contains(flag));
            let launch = |file: &str| {
                Command::new("sh")
                    .current_dir(&root)
                    .args(["-c", &script, "hook", game.name(), "mgba_libretro.so", file])
                    .output()
            };
            let normal = launch(&game.rom())?;
            assert!(normal.status.success());
            assert!(String::from_utf8_lossy(&normal.stdout).contains(&game.rom()));
            assert!(!launch("different.zip")?.status.success());
        }
        fs::remove_dir_all(root)
    }
    #[test]
    fn install_remove_and_conflict_preserve_foreign_files() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("native-{}", std::process::id()));
        fs::create_dir(&root)?;
        let file = root.join(HOOK);
        update(&root, true)?;
        update(&root, true)?;
        assert_eq!(fs::read(&file)?, SCRIPT);
        update(&root, false)?;
        update(&root, false)?;
        assert!(!file.exists());
        fs::write(&file, b"another launcher")?;
        assert!(update(&root, true).is_err());
        assert!(update(&root, false).is_err());
        assert_eq!(fs::read(&file)?, b"another launcher");
        fs::remove_file(&file)?;
        std::os::unix::fs::symlink("missing", &file)?;
        assert!(update(&root, true).is_err());
        assert!(update(&root, false).is_err());
        fs::remove_dir_all(root)
    }
}
