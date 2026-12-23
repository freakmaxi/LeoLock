// One disposable mGBA session only. Never open a replacement command pipe.
use crate::pickles::{self, Sample};
use std::{
    fs::{self, File},
    io::{self, Write},
    os::unix::fs::{FileTypeExt, MetadataExt, OpenOptionsExt},
    path::Path,
    thread,
    time::{Duration, Instant},
};
const ROOT: &str = "/run/muos/pickles";
#[derive(Clone, Copy, PartialEq)]
pub enum Game {
    Trial2,
    Family,
    Kart,
    Native,
    A,
    B,
}
impl Game {
    pub fn name(self) -> &'static str {
        match self {
            Self::Trial2 => "LeoLockTrial2",
            Self::Family => "LeoLockFamily",
            Self::Kart => "Mario Kart - Super Circuit",
            Self::Native => "LeoLockNative",
            Self::A => "LeoLockQuotaA",
            Self::B => "LeoLockQuotaB",
        }
    }
    pub fn rom(self) -> String {
        format!(
            "/mnt/mmc/ROMS/gba/{}.{}",
            self.name(),
            if self == Self::Kart { "zip" } else { "gba" }
        )
    }
    fn state(self) -> std::path::PathBuf {
        Path::new("/run/muos/storage/pickles/state/mgba/gba").join(self.name())
    }
    pub fn verify(self) -> io::Result<&'static str> {
        let crc = match self {
            Self::Family => option_env!("LEOLOCK_FAMILY_CRC"),
            Self::Kart => {
                require(Path::new(&self.rom()).is_file(), "game missing")?;
                return Ok("observe-only");
            }
            Self::Native => option_env!("LEOLOCK_NATIVE_CRC"),
            Self::Trial2 => option_env!("LEOLOCK_ROM_CRC"),
            Self::A => option_env!("LEOLOCK_A_CRC"),
            Self::B => option_env!("LEOLOCK_B_CRC"),
        }
        .ok_or_else(|| io::Error::other("no matching cartridge configured"))?;
        let rom = self.rom();
        require(
            fs::metadata(&rom)?.len() == 32768
                && format!("{:08X}", crc32fast::hash(&fs::read(rom)?)) == crc,
            "unexpected trial ROM",
        )?;
        Ok(crc)
    }
}
fn require(ok: bool, msg: &'static str) -> io::Result<()> {
    if ok {
        Ok(())
    } else {
        Err(io::Error::other(msg))
    }
}

pub(crate) fn valid_state(bytes: &[u8]) -> bool {
    if bytes.len() < 32 || &bytes[..6] != b"PKST\x01\0" {
        return false;
    }
    let word = |i: usize| u32::from_le_bytes(bytes[i..i + 4].try_into().expect("checked header"));
    let n = word(8) as usize;
    let extra = word(12) as usize;
    n > 0
        && extra <= 16 * 1024 * 1024
        && bytes.len() == 32 + n + extra
        && bytes[6] == u8::from(extra > 0)
        && bytes[7] == 0
        && crc32fast::hash(&bytes[32..32 + n]) == word(16)
        && (extra == 0 || crc32fast::hash(&bytes[32 + n..]) == word(20))
}

fn manifest_ok(text: &str, crc: &str, slot: &str) -> bool {
    let mut section = false;
    let mut game = false;
    let mut core = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            section = line == slot;
        } else if section {
            game |= line.strip_prefix("crc=") == Some(crc);
            core |= line == "core=mGBA";
        }
    }
    game && core
}

fn fresh(dir: &Path) -> io::Result<()> {
    quick_slot_empty(dir)?;
    require(!has_auto(dir)?, "autosave predates trial")
}

fn has_auto(dir: &Path) -> io::Result<bool> {
    let ini = dir.join("states.ini");
    Ok(dir.join("autosave.state").try_exists()?
        || dir.join("autosave.png").try_exists()?
        || (ini.try_exists()? && fs::read_to_string(ini)?.contains("[autosave]")))
}

fn quick_slot_empty(dir: &Path) -> io::Result<()> {
    let ini = dir.join("states.ini");
    require(
        !dir.join("quicksave.state").try_exists()?
            && !dir.join("quicksave.png").try_exists()?
            && (!ini.try_exists()? || !fs::read_to_string(ini)?.contains("[quicksave]")),
        "existing quicksave",
    )
}

// The trial started with empty slots. Pickles can autosave on idle.
fn check_session_auto(dir: &Path, crc: &str) -> io::Result<()> {
    if has_auto(dir)? {
        require(
            manifest_ok(
                &fs::read_to_string(dir.join("states.ini"))?,
                crc,
                "[autosave]",
            ) && checked_file(&dir.join("autosave.state"))?,
            "unverified session autosave",
        )?;
        eprintln!("verified automatic save created during trial");
    }
    Ok(())
}

fn checked_file(path: &Path) -> io::Result<bool> {
    require(
        fs::metadata(path)?.len() <= 32 * 1024 * 1024,
        "oversized state",
    )?;
    Ok(valid_state(&fs::read(path)?))
}

fn verified(dir: &Path, crc: &str) -> io::Result<bool> {
    let path = dir.join("quicksave.state");
    let ini = dir.join("states.ini");
    if !path.try_exists()? || !ini.try_exists()? {
        return Ok(false);
    }
    Ok(manifest_ok(&fs::read_to_string(ini)?, crc, "[quicksave]") && checked_file(&path)?)
}

pub struct Trial {
    game: Game,
    root: std::path::PathBuf,
    dir: std::path::PathBuf,
    pipe: File,
    crc: &'static str,
    warned: bool,
    last: u64,
}
impl Trial {
    pub fn arm(sample: &Sample, game: Game) -> io::Result<Self> {
        require(game != Game::Kart, "commercial games are observe-only")?;
        require(
            sample.trial_ready(game.name(), false) && sample.played <= 5,
            "expected fresh offline test cartridge on mGBA",
        )?;
        let crc = game.verify()?;
        // The basename in telemetry alone cannot distinguish another card.
        let mut matched = false;
        for entry in fs::read_dir("/proc")?.flatten() {
            if entry.file_name().to_string_lossy().parse::<u32>().is_err() {
                continue;
            }
            let Ok(command) = fs::read(entry.path().join("cmdline")) else {
                continue;
            };
            let mut args = command.split(|&b| b == 0);
            if args.next() == Some(b"/opt/muos/frontend/muxretro".as_slice()) {
                require(
                    !matched && args.nth(1) == Some(game.rom().as_bytes()),
                    "unexpected muxretro content path",
                )?;
                matched = true;
            }
        }
        require(matched, "no matching muxretro process")?;
        if game == Game::Trial2 {
            fresh(&game.state())?
        } else {
            quick_slot_empty(&game.state())?;
            check_session_auto(&game.state(), crc)?;
        }
        let path = Path::new(ROOT).join("control");
        require(
            fs::symlink_metadata(&path)?.file_type().is_fifo(),
            "expected Pickles FIFO",
        )?;
        let pipe = File::options()
            .write(true)
            .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
            .open(path)?;
        require(
            pipe.metadata()?.file_type().is_fifo(),
            "unexpected control type",
        )?;
        eprintln!("trial armed");
        Ok(Self {
            root: ROOT.into(),
            dir: game.state(),
            game,
            pipe,
            crc,
            warned: false,
            last: sample.played,
        })
    }
    fn check(&self, disabled: &Path, saved: bool) -> io::Result<Sample> {
        require(!disabled.try_exists()?, "disabled")?;
        let root = &self.root;
        let meta = fs::symlink_metadata(root.join("control"))?;
        let pinned = self.pipe.metadata()?;
        require(
            meta.dev() == pinned.dev() && meta.ino() == pinned.ino(),
            "session changed",
        )?;
        let sample = pickles::read(&root.join("now.json"))?;
        require(
            sample.active()
                && sample.trial_ready(self.game.name(), saved)
                && sample.played >= self.last
                && sample.played - self.last <= 10
                && sample.recent(),
            "unexpected or stale telemetry",
        )?;
        Ok(sample)
    }
    pub fn step(
        &mut self,
        s: &Sample,
        remaining: u64,
        delta: u64,
        disabled: &Path,
    ) -> io::Result<bool> {
        require(
            s.trial_ready(self.game.name(), false) && s.played >= self.last,
            "trial session changed",
        )?;
        self.last = s.played;
        if remaining <= 60000 && !self.warned {
            self.warned = true;
            eprintln!("one minute or less remaining");
        }
        if remaining > 0 || delta == 0 {
            return Ok(false);
        }
        let dir = &self.dir;
        quick_slot_empty(dir)?;
        check_session_auto(dir, self.crc)?;
        self.check(disabled, false)?;
        eprintln!("quota reached, requesting quicksave");
        self.pipe.write_all(b"quicksave\n")?;
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(8) {
            thread::sleep(Duration::from_millis(250));
            if disabled.try_exists()? {
                return Ok(true);
            }
            if !verified(dir, self.crc)? {
                continue;
            }
            let now = pickles::read(&self.root.join("now.json"))?;
            if now.played <= self.last || !now.trial_ready(self.game.name(), true) {
                continue;
            }
            check_session_auto(dir, self.crc)?;
            self.check(disabled, true)?;
            eprintln!("quicksave manifest and PKST checks passed, requesting quit");
            self.pipe.write_all(b"quit\n")?;
            for _ in 0..20 {
                thread::sleep(Duration::from_millis(250));
                if !self.root.join("now.json").try_exists()? {
                    eprintln!("Pickles telemetry closed");
                    return Ok(true);
                }
            }
            eprintln!("exit unconfirmed, no further action");
            return Ok(true);
        }
        Err(io::Error::other("save verification timed out, no quit"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn real_game_never_arms_commands() {
        let sample:Sample=serde_json::from_value(serde_json::json!({"name":Game::Kart.name(),"folder":"gba","core":"mgba","menu":0,"paused":0,"played":0,"netplay":0,"quicksave":0,"saves":1})).expect("fixture");
        assert!(
            matches!(Trial::arm(&sample,Game::Kart),Err(e) if e.to_string().contains("observe-only"))
        );
    }
    #[test]
    fn rejects_partial_corrupt_or_unrelated_saves() -> io::Result<()> {
        let dir = std::env::temp_dir().join(format!("leolock-state-{}", std::process::id()));
        fs::create_dir(&dir)?;
        fresh(&dir)?;
        let mut bytes = vec![0; 36];
        bytes[..6].copy_from_slice(b"PKST\x01\0");
        bytes[8] = 4;
        bytes[16..20].copy_from_slice(&crc32fast::hash(&[0; 4]).to_le_bytes());
        let file = dir.join("quicksave.state");
        fs::write(&file, &bytes)?;
        assert!(fresh(&dir).is_err());
        assert!(!verified(&dir, "ABCD")?);
        fs::write(
            dir.join("states.ini"),
            "[autosave]\ncore=mGBA\ncrc=ABCD\n[quicksave]\ncore=mGBA\ncrc=ABCD\n",
        )?;
        assert!(verified(&dir, "ABCD")?);
        assert!(!verified(&dir, "BAD")?);
        assert!(!valid_state(&bytes[..35]));
        bytes[34] = 3;
        assert!(!valid_state(&bytes));
        fs::remove_dir_all(dir)
    }
    #[test]
    fn requires_offline_trial_and_correct_slot_status() {
        let mut input = serde_json::json!({"name":"LeoLockTrial2","core":"mgba","folder":"gba","saves":1,"netplay":0,"quicksave":0,"played":1,"menu":0,"paused":0});
        let parse =
            |v: &serde_json::Value| serde_json::from_value::<Sample>(v.clone()).expect("fixture");
        assert!(parse(&input).trial_ready("LeoLockTrial2", false));
        assert!(!parse(&input).trial_ready("LeoLockTrial2", true));
        for (key, value) in [
            ("name", serde_json::json!("Other")),
            ("netplay", 1.into()),
            ("saves", 0.into()),
            ("quicksave", 1.into()),
        ] {
            let old = input[key].take();
            input[key] = value;
            assert!(!parse(&input).trial_ready("LeoLockTrial2", false));
            input[key] = old;
        }
    }
    #[test]
    fn sends_quit_only_after_confirmed_save() -> io::Result<()> {
        use std::io::Read;
        let dir = std::env::temp_dir().join(format!("leolock-pipe-{}", std::process::id()));
        fs::create_dir(&dir)?;
        let fifo = dir.join("control");
        assert!(
            std::process::Command::new("mkfifo")
                .arg(&fifo)
                .status()?
                .success()
        );
        let mut reader = File::options()
            .read(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(&fifo)?;
        let pipe = File::options()
            .write(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(&fifo)?;
        let mut trial = Trial {
            game: Game::Trial2,
            root: dir.clone(),
            dir: dir.clone(),
            pipe,
            crc: "ABCD",
            warned: false,
            last: 0,
        };
        let disabled = dir.join("DISABLE");
        let now = dir.join("now.json");
        let mut input = serde_json::json!({"name":"LeoLockTrial2","core":"mgba","folder":"gba","saves":1,"netplay":0,"quicksave":0,"played":180,"menu":0,"paused":0,"updated":chrono::Utc::now().timestamp()});
        fs::write(&now, input.to_string())?;
        let sample = pickles::read(&now)?;
        assert!(!trial.step(&sample, 60000, 1000, &disabled)?);
        assert!(trial.warned);
        fresh(&dir)?;
        let mut auto = vec![0; 36];
        auto[..6].copy_from_slice(b"PKST\x01\0");
        auto[8] = 4;
        auto[16..20].copy_from_slice(&crc32fast::hash(&[0; 4]).to_le_bytes());
        fs::write(dir.join("autosave.state"), auto)?;
        fs::write(dir.join("states.ini"), "[autosave]\ncore=mGBA\ncrc=ABCD\n")?;
        assert!(fresh(&dir).is_err());
        assert!(check_session_auto(&dir, "BAD").is_err());
        assert!(!trial.step(&sample, 1, 1000, &disabled)?);
        let worker = thread::spawn(move || trial.step(&sample, 0, 1, &disabled));
        let read_command = |file: &mut File| -> io::Result<String> {
            let mut buf = [0; 64];
            for _ in 0..100 {
                match file.read(&mut buf) {
                    Ok(n) => return Ok(String::from_utf8_lossy(&buf[..n]).into_owned()),
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(20))
                    }
                    Err(e) => return Err(e),
                }
            }
            Err(io::Error::other("no command"))
        };
        assert_eq!(read_command(&mut reader)?, "quicksave\n");
        input["played"] = 181.into();
        input["quicksave"] = 1.into();
        fs::write(&now, input.to_string())?;
        fs::write(
            dir.join("states.ini"),
            "[autosave]\ncore=mGBA\ncrc=ABCD\n[quicksave]\ncore=mGBA\ncrc=ABCD\n",
        )?;
        let mut bytes = vec![0; 36];
        bytes[..6].copy_from_slice(b"PKST\x01\0");
        bytes[8] = 4;
        fs::write(dir.join("quicksave.state"), &bytes)?;
        thread::sleep(Duration::from_millis(350));
        assert_eq!(
            reader.read(&mut [0; 16]).expect_err("no quit").kind(),
            io::ErrorKind::WouldBlock
        );
        bytes[16..20].copy_from_slice(&crc32fast::hash(&[0; 4]).to_le_bytes());
        fs::write(dir.join("quicksave.state"), bytes)?;
        assert_eq!(read_command(&mut reader)?, "quit\n");
        fs::remove_file(now)?;
        assert!(worker.join().expect("worker")?);
        fs::remove_dir_all(dir)
    }
}
