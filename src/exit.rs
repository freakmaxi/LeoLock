// Explicit parent approval is separate from launch gating.
use crate::{collection::Title, pickles, trial};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Read, Write},
    os::unix::fs::{FileTypeExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

fn ensure(ok: bool, reason: &'static str) -> io::Result<()> {
    if ok {
        Ok(())
    } else {
        Err(io::Error::other(reason))
    }
}
fn checksum(rom: &Path) -> io::Result<String> {
    let mut file = File::open(rom)?;
    let meta = file.metadata()?;
    ensure(
        meta.is_file() && (1..=64 * 1024 * 1024).contains(&meta.len()),
        "invalid ROM size",
    )?;
    let mut h = crc32fast::Hasher::new();
    let mut buf = [0; 65536];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(format!("{:08X}", h.finalize()))
}
fn permission(data: &Path, t: &Title) -> PathBuf {
    data.join(format!(
        "auto-{:08X}.json",
        crc32fast::hash(t.rom.as_bytes())
    ))
}
// RC2 stored only the first two values, as an array. Both forms load.
#[derive(Serialize, Deserialize)]
struct Approval {
    rom: String,
    crc: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    modified: i64,
}
fn approval(data: &Path, t: &Title) -> io::Result<Option<Approval>> {
    let path = permission(data, t);
    if !path.try_exists()? {
        return Ok(None);
    }
    let Ok(saved) = serde_json::from_slice::<Approval>(&fs::read(path)?) else {
        eprintln!("unreadable approval, renew it in the panel");
        return Ok(None);
    };
    ensure(saved.rom == t.rom, "approval path mismatch")?;
    Ok(Some(saved))
}
// None reports whether the approval still covers the current ROM file.
#[cfg(feature = "panel")]
pub fn authorize(data: &Path, t: &Title, change: Option<bool>) -> io::Result<bool> {
    let old = approval(data, t)?;
    let path = permission(data, t);
    if change == Some(false) {
        if path.try_exists()? {
            fs::remove_file(path)?;
            File::open(data)?.sync_all()?;
        }
        return Ok(false);
    }
    if change.is_none() && old.is_none() {
        return Ok(false);
    }
    let meta = fs::metadata(&t.rom)?;
    let (size, modified) = (meta.len(), meta.mtime());
    if change.is_none()
        && old
            .as_ref()
            .is_some_and(|a| (a.size, a.modified) == (size, modified))
    {
        return Ok(true);
    }
    let crc = checksum(Path::new(&t.rom))?;
    if change.is_none() && old.is_some_and(|a| a.crc != crc) {
        return Ok(false);
    }
    let name = path.file_name().and_then(|n| n.to_str());
    crate::panel::store(
        data,
        name.ok_or_else(|| io::Error::other("no filename"))?,
        &Approval {
            rom: t.rom.clone(),
            crc,
            size,
            modified,
        },
    )?;
    Ok(true)
}
pub fn approved(data: &Path, t: &Title) -> io::Result<Option<String>> {
    let Some(saved) = approval(data, t)? else {
        return Ok(None);
    };
    ensure(
        saved.crc == checksum(Path::new(&t.rom))?,
        "ROM changed, renew approval",
    )?;
    Ok(Some(saved.crc))
}

// Checks that fail before a save is requested have no side effects, so they
// repeat with growing pauses. Requested saves are limited.
pub struct Attempts {
    crc: String,
    saves: u8,
    delay: u64,
    next: Duration,
}
impl Attempts {
    pub fn new(crc: String) -> Self {
        Self {
            crc,
            saves: 0,
            delay: 0,
            next: Duration::ZERO,
        }
    }
    pub fn crc(&self) -> &str {
        &self.crc
    }
    pub fn due(&self, now: Duration) -> bool {
        !self.spent() && now >= self.next
    }
    pub fn spent(&self) -> bool {
        self.saves >= 3
    }
    pub fn failed(&mut self, now: Duration) {
        self.delay = (self.delay * 2).clamp(5, 60);
        self.next = now + Duration::from_secs(self.delay);
    }
}
fn paused(reason: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::Interrupted, reason)
}
// Opening the menu must not cancel an exit whose save was already requested.
fn resumed<T>(check: impl Fn() -> io::Result<T>) -> io::Result<T> {
    loop {
        match check() {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {
                thread::sleep(Duration::from_millis(250));
            }
            result => return result,
        }
    }
}
fn read(path: &Path) -> io::Result<Vec<u8>> {
    let meta = fs::symlink_metadata(path)?;
    ensure(
        meta.is_file() && meta.len() <= 32 * 1024 * 1024,
        "unsafe state file",
    )?;
    fs::read(path)
}
// The first set for a ROM holds the saves from before LeoLock and is kept.
// Later sets go to "recent", which keeps the newest versions of each file.
struct Backups {
    first: PathBuf,
    dir: PathBuf,
    used: Vec<PathBuf>,
}
impl Backups {
    const KEEP: usize = 10;
    fn open(data: &Path, crc: &str, host: &str) -> io::Result<Self> {
        let first = data.join("backups").join(crc).join(host);
        let dir = if first.try_exists()? && fs::read_dir(&first)?.next().is_some() {
            first.join("recent")
        } else {
            first.clone()
        };
        fs::create_dir_all(&dir)?;
        Ok(Self {
            first,
            dir,
            used: vec![],
        })
    }
    fn add(&mut self, path: &Path) -> io::Result<()> {
        let bytes = read(path)?;
        let name = path
            .file_name()
            .ok_or_else(|| io::Error::other("no filename"))?
            .to_string_lossy();
        let name = format!("{:08X}-{name}", crc32fast::hash(&bytes));
        let mut copy = self.dir.join(&name);
        for dir in [&self.first, &self.dir] {
            let old = dir.join(&name);
            if old.try_exists()? {
                copy = old;
                break;
            }
        }
        if !copy.try_exists()? || read(&copy)? != bytes {
            // A cut-off copy no longer has the checksum in its name.
            ensure(
                !copy.try_exists()? || crc32fast::hash(&read(&copy)?) != crc32fast::hash(&bytes),
                "backup name already used",
            )?;
            let (tmp, mut file) = crate::storage::temporary(&self.dir, "backup")?;
            let written = file
                .write_all(&bytes)
                .and_then(|()| file.sync_all())
                .and_then(|()| fs::rename(&tmp, &copy));
            if let Err(e) = written {
                let _ = fs::remove_file(tmp);
                return Err(e);
            }
            File::open(copy.parent().unwrap_or(&self.dir))?.sync_all()?;
        }
        ensure(read(&copy)? == bytes, "backup verification failed")?;
        self.used.push(copy);
        Ok(())
    }
    fn prune(&self) -> io::Result<()> {
        if self.dir == self.first {
            return Ok(());
        }
        let mut kinds: BTreeMap<String, Vec<_>> = BTreeMap::new();
        for entry in fs::read_dir(&self.dir)? {
            let path = entry?.path();
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name.starts_with(".backup.") {
                fs::remove_file(&path)?;
            } else if let Some(file) = name.get(9..) {
                // Numbered RetroArch slots count as versions of one file.
                let (stem, png) = match file.strip_suffix(".png") {
                    Some(stem) => (stem, ".png"),
                    None => (file, ""),
                };
                let stem = stem.trim_end_matches(|c: char| c.is_ascii_digit());
                let modified = fs::metadata(&path)?.modified()?;
                kinds
                    .entry(format!("{stem}{png}"))
                    .or_default()
                    .push((modified, path));
            }
        }
        for mut versions in kinds.into_values() {
            versions.sort();
            for (_, path) in versions.iter().rev().skip(Self::KEEP) {
                if !self.used.contains(path) {
                    fs::remove_file(path)?;
                }
            }
        }
        Ok(())
    }
    fn finish(self) {
        if let Err(e) = self.prune() {
            eprintln!("old backups kept: {e}");
        }
    }
}
// Reserve space for both the new slot and the emulator's exit autosave.
#[cfg(target_os = "linux")]
fn headroom(path: &Path) -> io::Result<()> {
    let stats = rustix::fs::statvfs(path)?;
    ensure(
        stats.f_bavail.saturating_mul(stats.f_frsize) >= 80 * 1024 * 1024,
        "less than 80 MiB free",
    )
}
#[cfg(not(target_os = "linux"))]
fn headroom(_: &Path) -> io::Result<()> {
    Ok(())
}
// The command pipe of one running Pickles session. A replaced pipe or another
// process means that the session is over.
pub(crate) struct Control<P> {
    path: PathBuf,
    pipe: File,
    id: (u64, u64),
    pid: u32,
    process: P,
}
impl<P: Fn() -> io::Result<u32>> Control<P> {
    pub(crate) fn open(root: &Path, process: P) -> io::Result<Self> {
        let pid = process()?;
        let path = root.join("control");
        ensure(
            fs::symlink_metadata(&path)?.file_type().is_fifo(),
            "expected control pipe",
        )?;
        let pipe = File::options()
            .write(true)
            .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
            .open(&path)?;
        let meta = pipe.metadata()?;
        ensure(meta.file_type().is_fifo(), "expected control pipe")?;
        Ok(Self {
            path,
            pipe,
            id: (meta.dev(), meta.ino()),
            pid,
            process,
        })
    }
    pub(crate) fn check(&self) -> io::Result<()> {
        let meta = fs::symlink_metadata(&self.path)?;
        ensure(
            (meta.dev(), meta.ino()) == self.id && (self.process)()? == self.pid,
            "session changed",
        )
    }
    pub(crate) fn send(&self, command: &str) -> io::Result<()> {
        (&self.pipe).write_all(format!("{command}\n").as_bytes())
    }
}
pub(crate) fn running(t: &Title, retro: bool) -> io::Result<u32> {
    let mut pid = None;
    for entry in fs::read_dir("/proc")?.flatten() {
        let Ok(id) = entry.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        let Ok(cmd) = fs::read(entry.path().join("cmdline")) else {
            continue;
        };
        let args: Vec<_> = cmd.split(|&v| v == 0).collect();
        let exe = args[0];
        if if retro {
            exe == b"retroarch" || exe.ends_with(b"/retroarch")
        } else {
            exe == b"/opt/muos/frontend/muxretro"
        } {
            ensure(
                pid.is_none() && args.contains(&t.rom.as_bytes()),
                "unexpected emulator process",
            )?;
            pid = Some(id);
        }
    }
    pid.ok_or_else(|| io::Error::other("emulator missing"))
}
pub(crate) fn allowed(data: &Path, t: &Title, crc: &str) -> io::Result<()> {
    ensure(
        !data.join("DISABLE").try_exists()? && approval(data, t)?.is_some_and(|a| a.crc == crc),
        "approval withdrawn",
    )
}
fn pickles_files(dir: &Path, backups: &mut Backups) -> io::Result<()> {
    for file in [
        "states.ini",
        "autosave.state",
        "autosave.png",
        "quicksave.state",
        "quicksave.png",
    ] {
        let p = dir.join(file);
        if p.try_exists()? {
            backups.add(&p)?
        }
    }
    Ok(())
}
fn manifest(dir: &Path, crc: &str, core: &str, slot: &str) -> io::Result<bool> {
    let text = String::from_utf8(read(&dir.join("states.ini"))?).map_err(io::Error::other)?;
    let mut lines = text
        .lines()
        .map(str::trim)
        .skip_while(|line| *line != slot)
        .skip(1)
        .take_while(|line| !line.starts_with('['));
    let fields = lines.by_ref().collect::<Vec<_>>();
    Ok(fields.contains(&format!("crc={crc}").as_str())
        && fields.contains(&format!("core={core}").as_str()))
}
pub fn pickles_exit(data: &Path, t: &Title, attempts: &mut Attempts) -> io::Result<()> {
    let root = Path::new("/run/muos/pickles");
    let dir = Path::new("/run/muos/storage/pickles/state")
        .join(t.core)
        .join(&t.system)
        .join(&t.name);
    pickles_session(data, t, attempts, root, dir, || running(t, false))
}
fn pickles_session(
    data: &Path,
    t: &Title,
    attempts: &mut Attempts,
    root: &Path,
    dir: PathBuf,
    process: impl Fn() -> io::Result<u32>,
) -> io::Result<()> {
    let Attempts { crc, saves, .. } = attempts;
    let crc = crc.as_str();
    let path = dir.join("quicksave.state");
    let old = if path.try_exists()? {
        Some(read(&path)?)
    } else {
        None
    };
    let control = Control::open(root, process)?;
    let sample = || {
        allowed(data, t, crc)?;
        control.check()?;
        let s = pickles::read(&root.join("now.json"))?;
        if s.waiting(t) {
            return Err(paused("game paused or telemetry stale"));
        }
        ensure(s.can_save(t), "saving unsupported in this session")?;
        Ok::<_, io::Error>(s)
    };
    let first = sample()?;
    let core = first
        .library
        .as_deref()
        .ok_or_else(|| io::Error::other("missing core library"))?;
    for slot in ["autosave", "quicksave"] {
        let p = dir.join(format!("{slot}.state"));
        if p.try_exists()? {
            ensure(
                trial::valid_state(&read(&p)?) && manifest(&dir, crc, core, &format!("[{slot}]"))?,
                "previous save mismatch",
            )?;
        }
    }
    headroom(data)?;
    let mut copies = Backups::open(data, crc, "pickles")?;
    pickles_files(&dir, &mut copies)?;
    copies.finish();
    headroom(data)?;
    headroom(
        dir.ancestors()
            .find(|p| p.is_dir())
            .ok_or_else(|| io::Error::other("missing state root"))?,
    )?;
    let before = sample()?;
    ensure(
        before.saved() == old.is_some()
            && (!path.try_exists()? && old.is_none() || Some(read(&path)?) == old),
        "quick slot changed",
    )?;
    *saves += 1;
    control.send("quicksave")?;
    // Eight seconds of play. Time spent paused does not count.
    for _ in 0..32 {
        thread::sleep(Duration::from_millis(250));
        let now = resumed(sample)?;
        if !now.saved() || now.played <= before.played || !path.try_exists()? {
            continue;
        }
        let bytes = read(&path)?;
        if old.as_ref() == Some(&bytes)
            || !trial::valid_state(&bytes)
            || !manifest(&dir, crc, core, "[quicksave]")?
        {
            continue;
        }
        File::open(&path)?.sync_all()?;
        thread::sleep(Duration::from_millis(250));
        ensure(
            resumed(sample)?.saved()
                && read(&path)? == bytes
                && manifest(&dir, crc, core, "[quicksave]")?,
            "unstable save",
        )?;
        eprintln!("verified Pickles state, requesting quit");
        return control.send("quit");
    }
    Err(io::Error::other("no verified new Pickles state"))
}

fn ra_state(bytes: &[u8]) -> bool {
    if !bytes.starts_with(b"RASTATE\x01") {
        return false;
    }
    let mut i = 8;
    let mut mem = false;
    while i + 8 <= bytes.len() {
        let tag = &bytes[i..i + 4];
        let size =
            u32::from_le_bytes(bytes[i + 4..i + 8].try_into().expect("block header")) as usize;
        if tag == b"END " {
            return mem && size == 0 && i + 8 == bytes.len();
        }
        if tag == b"MEM " {
            if mem || size == 0 {
                return false;
            }
            mem = true;
        }
        i += 8 + size.next_multiple_of(8);
    }
    false
}
fn ra_files(dir: &Path, name: &str) -> io::Result<Vec<PathBuf>> {
    let mut files = vec![];
    if dir.try_exists()? {
        for entry in fs::read_dir(dir)? {
            let path = entry?.path();
            if let Some(tail) = path
                .file_name()
                .and_then(|v| v.to_str())
                .and_then(|n| n.strip_prefix(&format!("{name}.state")))
            {
                let slot = tail.strip_suffix(".png").unwrap_or(tail);
                if slot == ".auto" || slot.bytes().all(|c| c.is_ascii_digit()) {
                    files.push(path);
                }
            }
        }
    }
    Ok(files)
}
pub fn retro_exit(
    data: &Path,
    t: &Title,
    attempts: &mut Attempts,
    input: &mut std::process::ChildStdin,
) -> io::Result<()> {
    use std::os::fd::AsRawFd;
    let Attempts { crc, saves, .. } = attempts;
    let crc = crc.as_str();
    let pid = running(t, true)?;
    let parent = fs::metadata(format!("/proc/self/fd/{}", input.as_raw_fd()))?;
    let check = || {
        allowed(data, t, crc)?;
        let child = fs::metadata(format!("/proc/{pid}/fd/0"))?;
        ensure(
            parent.file_type().is_fifo()
                && (parent.dev(), parent.ino()) == (child.dev(), child.ino()),
            "stdin not connected to this session",
        )?;
        ensure(running(t, true)? == pid, "RetroArch session changed")?;
        match crate::retroarch::playing(&t.name) {
            Ok(true) => Ok(()),
            _ => Err(paused("RetroArch paused or not answering")),
        }
    };
    let core = match t.core {
        "mgba" => "mGBA",
        "gambatte" => "Gambatte",
        "snes9x" => "Snes9x",
        _ => return Err(io::Error::other("unsupported core")),
    };
    let dir = Path::new("/run/muos/storage/save/state").join(core);
    let cfg = fs::read_to_string("/opt/muos/share/info/config/retroarch.cfg")?;
    for (key, value) in [
        ("savestate_directory", "/run/muos/storage/save/state"),
        ("savestate_auto_index", "true"),
        ("savestate_file_compression", "false"),
        ("sort_savestates_enable", "true"),
        ("sort_savestates_by_content_enable", "false"),
        ("savestates_in_content_dir", "false"),
        ("stdin_cmd_enable", "true"),
    ] {
        ensure(
            cfg.lines()
                .any(|line| line.trim() == format!("{key} = \"{value}\"")),
            "nonstandard RetroArch configuration",
        )?;
    }
    let files = ra_files(&dir, &t.name)?;
    headroom(data)?;
    let mut copies = Backups::open(data, crc, "retroarch")?;
    for p in &files {
        copies.add(p)?;
    }
    copies.finish();
    headroom(data)?;
    headroom(Path::new("/run/muos/storage/save/state"))?;
    save_retro(&dir, &t.name, files, input, saves, check)?;
    quit_retro(input, Duration::from_millis(250), || {
        running(t, true).is_ok_and(|now| now == pid)
    })
}
// By default RetroArch only quits on a second QUIT within three seconds.
fn quit_retro(input: &mut impl Write, step: Duration, alive: impl Fn() -> bool) -> io::Result<()> {
    input.write_all(b"QUIT\n")?;
    for wait in 1..=32 {
        thread::sleep(step);
        if !alive() {
            return Ok(());
        }
        if wait == 4 {
            eprintln!("RetroArch still open, confirming quit");
            // The pipe may already be closed. The next check decides.
            let _ = input.write_all(b"QUIT\n");
        }
    }
    Err(io::Error::other("RetroArch did not close"))
}
fn save_retro(
    dir: &Path,
    name: &str,
    files: Vec<PathBuf>,
    input: &mut impl Write,
    saves: &mut u8,
    check: impl Fn() -> io::Result<()>,
) -> io::Result<()> {
    check()?;
    *saves += 1;
    input.write_all(b"SAVE_STATE\n")?;
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(8) {
        thread::sleep(Duration::from_millis(300));
        for path in ra_files(dir, name)? {
            if files.contains(&path)
                || matches!(
                    path.extension().and_then(|s| s.to_str()),
                    Some("png" | "auto")
                )
            {
                continue;
            }
            let bytes = read(&path)?;
            if !ra_state(&bytes) {
                continue;
            }
            File::open(&path)?.sync_all()?;
            thread::sleep(Duration::from_millis(400));
            ensure(read(&path)? == bytes, "unstable RetroArch state")?;
            resumed(&check)?;
            eprintln!("verified new RetroArch slot, requesting quit");
            return Ok(());
        }
    }
    Err(io::Error::other("no verified new RetroArch slot"))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_partial_ra_states() {
        let mut state = b"RASTATE\x01MEM \x04\0\0\0abcd\0\0\0\0END \0\0\0\0".to_vec();
        assert!(ra_state(&state));
        for i in 0..state.len() {
            assert!(!ra_state(&state[..i]))
        }
        state[12] = 64;
        assert!(!ra_state(&state));
    }
    #[test]
    fn backups_preserve_previous_versions_and_match_exact_title() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("exit-test-{}", std::process::id()));
        fs::create_dir(&root)?;
        let slot = root.join("One.state3");
        for bytes in [b"old", b"new", b"new"] {
            fs::write(&slot, bytes)?;
            let mut copies = Backups::open(&root, "AB", "retroarch")?;
            copies.add(&slot)?;
            copies.finish();
        }
        let first = root.join("backups/AB/retroarch");
        let saved = |bytes: &[u8]| format!("{:08X}-One.state3", crc32fast::hash(bytes));
        assert_eq!(fs::read(first.join(saved(b"old")))?, b"old");
        assert_eq!(fs::read(first.join("recent").join(saved(b"new")))?, b"new");
        assert_eq!(fs::read_dir(first.join("recent"))?.count(), 1);
        fs::write(root.join("One.state3.other"), [])?;
        fs::write(root.join("One More.state3"), [])?;
        assert_eq!(ra_files(&root, "One")?, vec![slot]);
        fs::remove_dir_all(root)
    }
    #[test]
    fn interrupted_backup_is_replaced() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("backup-cut-{}", std::process::id()));
        let first = root.join("backups/AB/pickles");
        fs::create_dir_all(&first)?;
        let slot = root.join("quicksave.state");
        fs::write(&slot, b"complete")?;
        let copy = first.join(format!(
            "{:08X}-quicksave.state",
            crc32fast::hash(b"complete")
        ));
        fs::write(&copy, b"comp")?;
        Backups::open(&root, "AB", "pickles")?.add(&slot)?;
        assert_eq!(fs::read(copy)?, b"complete");
        fs::remove_dir_all(root)
    }
    #[test]
    fn pruning_keeps_the_first_set_recent_versions_and_live_files() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("backup-prune-{}", std::process::id()));
        fs::create_dir(&root)?;
        let base = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let mut names = vec![];
        for i in 0..14u64 {
            let mut copies = Backups::open(&root, "AB", "retroarch")?;
            // RetroArch numbers slots upwards, so every version has a new name.
            let slot = root.join(format!("One.state{i}"));
            fs::write(&slot, i.to_string())?;
            copies.add(&slot)?;
            let copy = copies.used[0].clone();
            // The last one looks oldest, as after a clock reset.
            let age = if i == 13 { 0 } else { i + 1 };
            File::options()
                .write(true)
                .open(&copy)?
                .set_modified(base + Duration::from_secs(age * 60))?;
            fs::write(copies.dir.join(".backup.1.0.tmp"), b"cut")?;
            copies.finish();
            names.push(copy);
        }
        let left: Vec<_> = (0..14).filter(|&i| names[i].exists()).collect();
        assert_eq!(left, [0, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13]);
        assert!(
            !root
                .join("backups/AB/retroarch/recent/.backup.1.0.tmp")
                .exists()
        );
        fs::remove_dir_all(root)
    }
    #[test]
    fn failed_checks_repeat_but_saves_are_limited() {
        let mut attempts = Attempts::new("AB".into());
        let mut now = Duration::ZERO;
        for wait in [5, 10, 20, 40, 60, 60] {
            assert!(attempts.due(now));
            attempts.failed(now);
            assert!(!attempts.due(now + Duration::from_secs(wait - 1)));
            now += Duration::from_secs(wait);
        }
        assert!(attempts.due(now) && !attempts.spent());
        attempts.saves = 3;
        assert!(attempts.spent() && !attempts.due(now));
    }
    #[cfg(feature = "panel")]
    #[test]
    fn approval_follows_the_rom_file_and_can_always_be_renewed() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("approval-{}", std::process::id()));
        fs::create_dir(&root)?;
        let mut t = Title::parse(Path::new("gba/Test.zip")).expect("title");
        t.rom = root.join("Test.zip").to_string_lossy().into();
        fs::write(&t.rom, b"one")?;
        let crc = |bytes: &[u8]| format!("{:08X}", crc32fast::hash(bytes));
        assert!(!authorize(&root, &t, None)?);

        // Approvals written by RC2 stay valid.
        let file = permission(&root, &t);
        fs::write(&file, serde_json::to_vec(&(&t.rom, crc(b"one")))?)?;
        assert_eq!(approved(&root, &t)?, Some(crc(b"one")));
        assert!(authorize(&root, &t, None)?);

        fs::write(&t.rom, b"changed")?;
        assert!(!authorize(&root, &t, None)?);
        assert!(approved(&root, &t).is_err());
        assert!(authorize(&root, &t, Some(true))?);
        assert!(authorize(&root, &t, None)?);
        assert_eq!(approved(&root, &t)?, Some(crc(b"changed")));

        // A file cut off by a power loss.
        fs::write(&file, b"")?;
        assert!(!authorize(&root, &t, None)?);
        assert!(authorize(&root, &t, Some(true))?);
        fs::write(&file, b"")?;
        assert!(!authorize(&root, &t, Some(false))?);
        assert!(!file.exists());
        fs::remove_dir_all(root)
    }
}

#[cfg(test)]
mod session_tests {
    use super::*;
    fn state(v: u8) -> Vec<u8> {
        let mut bytes = vec![0; 36];
        bytes[..6].copy_from_slice(b"PKST\x01\0");
        bytes[8] = 4;
        bytes[32] = v;
        let sum = crc32fast::hash(&bytes[32..]);
        bytes[16..20].copy_from_slice(&sum.to_le_bytes());
        bytes
    }
    #[test]
    fn parent_approved_existing_slot_must_change_before_quit() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("approved-test-{}", std::process::id()));
        fs::create_dir(&root)?;
        let t = Title::parse(Path::new("gba/Test.zip")).expect("title");
        assert!(approved(&root, &t)?.is_none());
        fs::write(
            permission(&root, &t),
            serde_json::to_vec(&(&t.rom, "12345678"))?,
        )?;
        let slot = root.join("quicksave.state");
        fs::write(&slot, state(1))?;
        fs::write(
            root.join("states.ini"),
            "[quicksave]\ncore=mGBA\ncrc=12345678\n",
        )?;
        let fifo = root.join("control");
        assert!(
            std::process::Command::new("mkfifo")
                .arg(&fifo)
                .status()?
                .success()
        );
        let mut reader = File::options()
            .read(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(fifo)?;
        let now = root.join("now.json");
        let publish = |played, menu| {
            fs::write(&now,serde_json::json!({"name":"Test","folder":"gba","core":"mgba","library":"mGBA","menu":menu,"paused":0,"saves":1,"netplay":0,"quicksave":1,"played":played,"updated":chrono::Utc::now().timestamp()}).to_string())
        };
        let here = root.clone();
        let attempt = move || {
            let mut attempts = Attempts::new("12345678".into());
            let result = pickles_session(&here, &t, &mut attempts, &here, here.clone(), || Ok(42));
            (result, attempts.saves)
        };
        // An open menu before the save leaves the approval usable.
        publish(19, 1)?;
        let (result, saves) = attempt();
        let error = result.expect_err("menu is open");
        assert_eq!((error.kind(), saves), (io::ErrorKind::Interrupted, 0));
        publish(20, 0)?;
        let worker = thread::spawn(attempt);
        let mut output = String::new();
        let mut poll = || {
            let mut buf = [0; 64];
            if let Ok(n) = reader.read(&mut buf) {
                output.push_str(&String::from_utf8_lossy(&buf[..n]));
            }
            output.clone()
        };
        for _ in 0..50 {
            if !poll().is_empty() {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(poll(), "quicksave\n");
        // An open menu after the save only delays the exit.
        publish(21, 1)?;
        thread::sleep(Duration::from_millis(600));
        assert!(!worker.is_finished());
        publish(21, 0)?;
        thread::sleep(Duration::from_millis(320));
        assert_eq!(poll(), "quicksave\n");
        fs::write(&slot, b"incomplete")?;
        thread::sleep(Duration::from_millis(320));
        assert_eq!(poll(), "quicksave\n");
        fs::write(&slot, state(2))?;
        let (result, saves) = worker.join().expect("worker");
        result?;
        assert_eq!(saves, 1);
        assert_eq!(poll(), "quicksave\nquit\n");
        assert!(
            fs::read_dir(root.join("backups/12345678/pickles"))?
                .any(|e| e.is_ok_and(|f| fs::read(f.path()).is_ok_and(|b| b == state(1))))
        );
        fs::remove_dir_all(root)
    }
    #[test]
    fn retro_exit_requires_a_new_slot_and_live_session() -> io::Result<()> {
        let dir = std::env::temp_dir().join(format!("ra-test-{}", std::process::id()));
        fs::create_dir(&dir)?;
        let bytes = b"RASTATE\x01MEM \x04\0\0\0abcd\0\0\0\0END \0\0\0\0";
        fs::write(dir.join("Test.state1"), bytes)?;
        for live in [true, false] {
            let mut commands = vec![];
            let slots = ra_files(&dir, "Test")?;
            let target = dir.join(if live { "Test.state2" } else { "Test.state3" });
            let worker = thread::spawn(move || {
                thread::sleep(Duration::from_millis(100));
                fs::write(target, bytes)
            });
            let count = std::cell::Cell::new(0);
            let mut saves = 0;
            let result = save_retro(&dir, "Test", slots, &mut commands, &mut saves, || {
                count.set(count.get() + 1);
                if count.get() == 2 {
                    return Err(paused("menu open"));
                }
                ensure(live || count.get() == 1, "session lost")
            });
            worker.join().expect("mock writer")?;
            assert_eq!(result.is_ok(), live);
            assert_eq!((count.get(), saves), (3, 1));
            assert_eq!(commands, b"SAVE_STATE\n");
        }
        fs::remove_dir_all(dir)
    }
    #[test]
    fn retro_quit_is_confirmed_once_and_only_when_still_open() {
        // Checks after which the emulator is gone, expected commands, success.
        for (closes, sent, ok) in [
            (1, "QUIT\n", true),
            (6, "QUIT\nQUIT\n", true),
            (99, "QUIT\nQUIT\n", false),
        ] {
            let mut commands = vec![];
            let checks = std::cell::Cell::new(0);
            let result = quit_retro(&mut commands, Duration::from_millis(2), || {
                checks.set(checks.get() + 1);
                checks.get() < closes
            });
            assert_eq!(result.is_ok(), ok);
            assert_eq!(String::from_utf8_lossy(&commands), sent);
        }
    }
}
