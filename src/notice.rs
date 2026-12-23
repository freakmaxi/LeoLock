// Shows a time warning over a Pickles game that has save and exit approval.
// Pickles cannot display text for other programs, so the game is paused while
// the LeoLock screen is up, and always resumed.
use crate::{
    collection::Title,
    exit::{self, Control},
    pickles,
};
use std::{
    fs::File,
    io::{self, ErrorKind, Read, Seek, Write},
    path::{Path, PathBuf},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

// The screen memory behind the paused game. The graphics chip does not write
// areas again that are the same as in its last frame. Without the old bytes the
// LeoLock page would stay visible there after the game resumes.
struct Picture {
    file: File,
    bytes: Vec<u8>,
}
impl Picture {
    const LIMIT: u64 = 64 * 1024 * 1024;
    // Pickles still draws its Paused label, so wait for two equal reads.
    fn take(path: &Path) -> io::Result<Self> {
        let start = Instant::now();
        let mut file = File::options().read(true).write(true).open(path)?;
        let mut bytes = vec![];
        while start.elapsed() < Duration::from_secs(3) {
            thread::sleep(Duration::from_millis(100));
            let mut next = Vec::with_capacity(bytes.len());
            file.rewind()?;
            (&file).take(Self::LIMIT).read_to_end(&mut next)?;
            if !next.is_empty() && next == bytes {
                eprintln!(
                    "picture kept, {} bytes in {} ms",
                    bytes.len(),
                    start.elapsed().as_millis()
                );
                return Ok(Self { file, bytes });
            }
            bytes = next;
        }
        Err(io::Error::other("picture did not settle"))
    }
    fn restore(mut self) -> io::Result<()> {
        self.file.rewind()?;
        self.file.write_all(&self.bytes)
    }
}

pub fn start(
    data: PathBuf,
    t: Title,
    crc: String,
    screen: impl FnOnce() -> bool + Send + 'static,
) -> JoinHandle<()> {
    thread::spawn(move || {
        let root = Path::new("/run/muos/pickles");
        let display = Path::new("/dev/fb0");
        let process = || exit::running(&t, false);
        match session(&data, &t, &crc, root, display, process, screen) {
            Ok(()) => eprintln!("warning shown, game resumed"),
            Err(e) => eprintln!("warning screen: {e}"),
        }
    })
}
fn session(
    data: &Path,
    t: &Title,
    crc: &str,
    root: &Path,
    display: &Path,
    process: impl Fn() -> io::Result<u32>,
    screen: impl FnOnce() -> bool,
) -> io::Result<()> {
    let source = root.join("now.json");
    let control = Control::open(root, process)?;
    exit::allowed(data, t, crc)?;
    control.check()?;
    if !pickles::read(&source)?.can_pause(t) {
        return Err(io::Error::other("game not running, sound only"));
    }
    control.send("pause")?;
    // Do not return before the resume below.
    let paused = (0..30).any(|_| {
        thread::sleep(Duration::from_millis(50));
        pickles::read(&source).is_ok_and(|s| s.matches(t) && s.status() == "paused")
    });
    let shown = paused
        && match Picture::take(display) {
            Ok(picture) => {
                let shown = screen();
                if let Err(e) = picture.restore() {
                    eprintln!("picture not restored: {e}");
                }
                shown
            }
            Err(e) => {
                eprintln!("picture not kept: {e}");
                false
            }
        };
    resume(&control, &source)?;
    match (paused, shown) {
        (true, true) => Ok(()),
        (true, false) => Err(io::Error::other("not shown, game resumed")),
        _ => Err(io::Error::other("pause not confirmed, sound only")),
    }
}
// The open pipe belongs to this session only, so no other check may stop the
// resume. Repeating it is harmless. Opening the Pickles menu also ends a pause.
fn resume<P: Fn() -> io::Result<u32>>(control: &Control<P>, source: &Path) -> io::Result<()> {
    for _ in 0..120 {
        let sent = control.send("resume");
        if sent.is_err_and(|e| e.kind() == ErrorKind::BrokenPipe) {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(250));
        match pickles::read(source) {
            Ok(s) if !s.paused() => return Ok(()),
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
            _ => {}
        }
    }
    Err(io::Error::other(
        "resume not confirmed, open and close the Pickles menu",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        cell::Cell,
        fs::{self, File},
        io::Read,
        os::unix::fs::OpenOptionsExt,
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
    };

    const PICTURE: &[u8] = b"game picture";

    // Stands in for Pickles. It skips the first commands of each kind and
    // returns everything it received and whether the game ended up paused.
    // The game must never resume with a foreign picture in the screen memory.
    fn run(
        name: &str,
        skip_pause: usize,
        skip_resume: usize,
        prepare: impl FnOnce(&Path),
        screen: impl FnOnce(&Path) -> bool,
    ) -> io::Result<(io::Result<()>, Vec<String>, bool)> {
        let root = std::env::temp_dir().join(format!("notice-{name}-{}", std::process::id()));
        fs::create_dir_all(&root)?;
        let t = Title::parse(Path::new("/mnt/mmc/ROMS/gba/Test.zip")).expect("title");
        fs::write(
            root.join(format!(
                "auto-{:08X}.json",
                crc32fast::hash(t.rom.as_bytes())
            )),
            serde_json::to_vec(&(&t.rom, "AB"))?,
        )?;
        let fifo = root.join("control");
        assert!(
            std::process::Command::new("mkfifo")
                .arg(&fifo)
                .status()?
                .success()
        );
        let mut pipe = File::options()
            .read(true)
            .write(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(&fifo)?;
        let publish = |root: &Path, paused: bool| {
            let text = serde_json::json!({"name":"Test","folder":"gba","core":"mgba","menu":0,"paused":u8::from(paused),"netplay":0,"played":1,"updated":chrono::Utc::now().timestamp()});
            fs::write(root.join("now.tmp"), text.to_string())
                .and_then(|()| fs::rename(root.join("now.tmp"), root.join("now.json")))
        };
        publish(&root, false)?;
        fs::write(root.join("fb0"), PICTURE)?;
        prepare(&root);
        let done = Arc::new(AtomicBool::new(false));
        let emulator = {
            let (done, root) = (done.clone(), root.clone());
            thread::spawn(move || -> io::Result<(Vec<String>, bool)> {
                let (mut seen, mut paused) = (vec![], false);
                loop {
                    let last = done.load(Ordering::SeqCst);
                    let mut buf = [0; 256];
                    let n = pipe.read(&mut buf).unwrap_or(0);
                    for line in String::from_utf8_lossy(&buf[..n]).lines() {
                        seen.push(line.to_owned());
                        let picture = fs::read(root.join("fb0")).unwrap_or(PICTURE.to_vec());
                        assert_eq!(picture, PICTURE, "{line}");
                        let count = seen.iter().filter(|c| *c == line).count();
                        let (skip, wanted) = match line {
                            "pause" => (skip_pause, true),
                            _ => (skip_resume, false),
                        };
                        if count > skip && paused != wanted {
                            paused = wanted;
                            publish(&root, paused)?;
                        }
                    }
                    if last {
                        return Ok((seen, paused));
                    }
                    thread::sleep(Duration::from_millis(10));
                }
            })
        };
        let display = root.join("fb0");
        let result = session(
            &root,
            &t,
            "AB",
            &root,
            &display,
            || Ok(1),
            || {
                let shown = screen(&root);
                fs::write(&display, "LeoLock page").expect("page");
                shown
            },
        );
        done.store(true, Ordering::SeqCst);
        let (seen, paused) = emulator.join().expect("emulator")?;
        fs::remove_dir_all(root)?;
        Ok((result, seen, paused))
    }

    #[test]
    fn game_is_paused_behind_the_screen_and_resumed() -> io::Result<()> {
        let shown = Cell::new(false);
        let (result, seen, paused) = run(
            "normal",
            0,
            0,
            |_| (),
            |root| {
                shown.set(pickles::read(&root.join("now.json")).is_ok_and(|s| s.paused()));
                true
            },
        )?;
        result?;
        assert!(shown.get() && !paused);
        assert_eq!(seen, ["pause", "resume"]);
        Ok(())
    }
    #[test]
    fn lost_resume_is_repeated_even_after_approval_is_withdrawn() -> io::Result<()> {
        let (result, seen, paused) = run(
            "lost",
            0,
            2,
            |_| (),
            |root| {
                fs::write(root.join("DISABLE"), "").expect("disable");
                false
            },
        )?;
        // A failed screen is reported and does not stop the resume.
        assert!(result.is_err_and(|e| e.to_string().contains("not shown")));
        assert!(!paused);
        assert_eq!(seen, ["pause", "resume", "resume", "resume"]);
        Ok(())
    }
    #[test]
    fn page_is_not_shown_when_the_picture_cannot_be_kept() -> io::Result<()> {
        let (result, seen, paused) = run(
            "display",
            0,
            0,
            |root| fs::remove_file(root.join("fb0")).expect("display"),
            |_| panic!("page would stay on the screen"),
        )?;
        assert!(result.is_err() && !paused);
        assert_eq!(seen, ["pause", "resume"]);
        Ok(())
    }
    #[test]
    fn picture_is_kept_only_after_the_last_change() -> io::Result<()> {
        let path = std::env::temp_dir().join(format!("picture-{}", std::process::id()));
        fs::write(&path, "0000")?;
        let label = {
            let path = path.clone();
            thread::spawn(move || {
                for i in 1..=30 {
                    fs::write(&path, format!("{i:04}")).expect("label");
                    thread::sleep(Duration::from_millis(15));
                }
            })
        };
        let picture = Picture::take(&path)?;
        label.join().expect("label");
        fs::write(&path, "page")?;
        picture.restore()?;
        assert_eq!(fs::read(&path)?, b"0030");
        fs::remove_file(path)
    }
    #[test]
    fn unconfirmed_pause_shows_nothing_and_is_undone() -> io::Result<()> {
        let (result, seen, paused) =
            run("ignored", 9, 0, |_| (), |_| panic!("screen without pause"))?;
        assert!(result.is_err() && !paused);
        assert_eq!(seen, ["pause", "resume"]);
        Ok(())
    }
    #[test]
    fn game_that_closes_meanwhile_ends_the_wait() -> io::Result<()> {
        let (result, ..) = run(
            "closed",
            0,
            999,
            |_| (),
            |root| {
                fs::remove_file(root.join("now.json")).expect("telemetry");
                true
            },
        )?;
        result
    }
    #[test]
    fn no_command_without_approval_or_outside_play() -> io::Result<()> {
        let menu = |root: &Path| {
            let path = root.join("now.json");
            let text = fs::read_to_string(&path).expect("telemetry");
            fs::write(path, text.replace("\"menu\":0", "\"menu\":1")).expect("menu");
        };
        let disable = |root: &Path| fs::write(root.join("DISABLE"), "").expect("disable");
        for (name, prepare) in [
            ("menu", &menu as &dyn Fn(&Path)),
            ("disabled", &disable as &dyn Fn(&Path)),
        ] {
            let (result, seen, _) = run(name, 0, 0, prepare, |_| panic!("no screen"))?;
            assert!(result.is_err() && seen.is_empty(), "{name} {seen:?}");
        }
        Ok(())
    }
}
