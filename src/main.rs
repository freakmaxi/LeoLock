mod collection;
mod diagnostics;
mod exit;
mod native;
mod notice;
#[cfg(feature = "panel")]
mod panel;
mod pickles;
mod quota;
mod retroarch;
mod storage;
mod tracker;
mod trial;
mod warnings;

use chrono::Local;
use std::{
    env,
    fs::{self, File},
    io::{self, ErrorKind},
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

fn main() -> io::Result<()> {
    #[cfg(feature = "panel")]
    if let Some(action) = env::args().nth(1)
        && matches!(
            action.as_str(),
            "--five"
                | "--one"
                | "--five-game"
                | "--one-game"
                | "--settings"
                | "--expired"
                | "--preview"
        )
    {
        return panel::run(&action);
    }
    #[cfg(feature = "panel")]
    if env::args().nth(1).as_deref() == Some("--scan") {
        let path = env::args_os()
            .nth(2)
            .ok_or_else(|| io::Error::other("expected ROM root"))?;
        let catalog = collection::scan(std::path::Path::new(&path))?;
        for title in catalog.titles {
            println!("{} {}", title.system, title.name);
        }
        for name in catalog.skipped {
            println!("cannot be limited: {name}");
        }
        return Ok(());
    }
    let mut args = env::args_os().skip(1);
    let dir = PathBuf::from(
        args.next()
            .ok_or_else(|| io::Error::other("usage: leolock STATE_DIR [NOW_JSON]"))?,
    );
    if dir == std::path::Path::new("--enable-native")
        || dir == std::path::Path::new("--remove-native")
    {
        if args.next().is_some() || option_env!("LEOLOCK_NATIVE_CRC").is_none() {
            return Err(io::Error::other("not a native preview setup action"));
        }
        return native::setup(dir == std::path::Path::new("--enable-native"));
    }
    let source = PathBuf::from(
        args.next()
            .unwrap_or_else(|| "/run/muos/pickles/now.json".into()),
    );
    let flag = args.next();
    let testing = flag.as_deref() == Some(std::ffi::OsStr::new("--trial"));
    let game = match flag.as_deref().and_then(|f| f.to_str()) {
        Some("--family") => Some(trial::Game::Family),
        Some("--kart") => Some(trial::Game::Kart),
        Some("--native") => Some(trial::Game::Native),
        Some("--quota-a") => Some(trial::Game::A),
        Some("--quota-b") => Some(trial::Game::B),
        _ => None,
    };
    let library = if flag.as_deref() == Some(std::ffi::OsStr::new("--library")) {
        Some(collection::Title::launch(
            args.by_ref()
                .map(|s| s.into_string().unwrap_or_default())
                .collect(),
        )?)
    } else {
        None
    };
    let retro = library.as_ref().is_some_and(|(_, lr)| *lr);
    let managed = game.is_some() || library.is_some();
    let mut trial = None;
    let real = game == Some(trial::Game::Kart);
    let mut observe_only = real;
    let diagnostic = match flag {
        None => false,
        Some(flag) if flag == "--diagnostic" || testing || managed => true,
        _ => return Err(io::Error::other("expected --diagnostic")),
    };
    if args.next().is_some() {
        return Err(io::Error::other("too many arguments"));
    }
    let disabled = dir.join("DISABLE");
    if disabled.try_exists()? {
        return Ok(());
    }
    fs::create_dir_all(&dir)?;
    let lock = File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(dir.join("worker.lock"))?;
    lock.try_lock()
        .map_err(|e| io::Error::other(format!("cannot lock state directory: {e}")))?;
    let mut diagnostics = diagnostic
        .then(|| diagnostics::Diagnostics::open(&dir))
        .transpose()?;
    let mut credited = 0;
    let mut ledger = storage::Ledger::load(&dir)?;
    let policy = quota::Policy::load(&dir)?;
    let used = |d| ledger.milliseconds.get(&d).copied().unwrap_or_default();
    let today = Local::now().date_naive();
    let mut exhausted = false;
    let mut level = warnings::level(policy.remaining(today, used(today)));
    if library.is_some() || matches!(game, Some(trial::Game::Family | trial::Game::Kart)) {
        match level {
            Some(5) => screen("--five"),
            Some(1) => screen("--one"),
            _ => false,
        };
    }
    let target = library.as_ref().map(|(t, _)| t.clone()).or_else(|| {
        real.then(|| collection::Title::parse(std::path::Path::new(&trial::Game::Kart.rom())))
            .flatten()
    });
    let mut approval = target.as_ref().filter(|_| level != Some(0)).and_then(|t| {
        exit::approved(&dir, t)
            .unwrap_or_else(|e| {
                eprintln!("auto-exit unavailable: {e}");
                None
            })
            .map(exit::Attempts::new)
    });
    if target.is_some() {
        eprintln!("save_and_exit_authorized={}", approval.is_some())
    }
    let mut child = if let Some((title, _)) = &library {
        if level == Some(0) {
            eprintln!("daily quota exhausted, library launch declined");
            expired();
            return Ok(());
        }
        let host = if retro { "lr" } else { "mu" };
        eprintln!(
            "library host={host} system={} core={}",
            title.system, title.core
        );
        Some(
            std::process::Command::new(launcher(host))
                .stdin(if retro && approval.is_some() {
                    std::process::Stdio::piped()
                } else {
                    std::process::Stdio::inherit()
                })
                .args([
                    &title.name,
                    &format!("{}_libretro.so", title.core),
                    &title.rom,
                ])
                .spawn()?,
        )
    } else if let Some(g) = game {
        let remaining = policy.remaining(today, used(today));
        eprintln!("{} {} remaining_ms={remaining}", today, g.name());
        if remaining == 0 {
            eprintln!("daily quota exhausted, launch declined");
            if matches!(g, trial::Game::Family | trial::Game::Kart) {
                expired();
            }
            if g == trial::Game::Native
                && option_env!("LEOLOCK_NATIVE_CRC").is_some()
                && std::process::Command::new("/opt/muos/frontend/muxmessage")
                    .args(["0", "LeoLock - Playtime is over for today"])
                    .status()
                    .is_ok_and(|s| s.success())
            {
                thread::sleep(Duration::from_secs(2));
            }
            return Ok(());
        }
        g.verify()?;
        Some(
            std::process::Command::new(launcher("mu"))
                .args([g.name(), "mgba_libretro.so", &g.rom()])
                .spawn()?,
        )
    } else {
        None
    };
    let mut notice: Option<thread::JoinHandle<()>> = None;
    // Keep the frontend waiting for its own game even if monitoring fails.
    let result = (|| -> io::Result<()> {
        let mut clock = retroarch::Clock::default();
        let mut tracker = tracker::Tracker::default();
        let start = Instant::now();
        let mut pending = 0;
        let mut retry_save = 0;
        let mut previous = "";
        loop {
            let sec = start.elapsed().as_secs();
            let timeout = diagnostic && !managed && sec >= 1800;
            let ended = match child.as_mut() {
                Some(c) => c.try_wait()?.is_some(),
                None => false,
            };
            let stop = disabled.try_exists()? || timeout || ended;
            let (sample, status) = if stop {
                (
                    None,
                    if ended {
                        "launcher ended"
                    } else if timeout {
                        "finished"
                    } else {
                        "disabled"
                    },
                )
            } else if retro {
                match retroarch::playing(&library.as_ref().expect("library host").0.name) {
                    Ok(true) => (None, "RetroArch playing"),
                    Ok(false) => (None, "RetroArch inactive or mismatch"),
                    Err(_) => (None, "RetroArch unavailable"),
                }
            } else {
                match pickles::read(&source) {
                    Ok(s) if library.as_ref().is_some_and(|(t, _)| !s.matches(t)) => {
                        (None, "unexpected Pickles session")
                    }
                    Ok(s) if s.active() => (Some(s), "active flags"),
                    Ok(s) => {
                        let status = s.status();
                        (Some(s), status)
                    }
                    Err(e) if e.kind() == ErrorKind::NotFound => (None, "idle"),
                    Err(_) => (None, "unreadable telemetry"),
                }
            };
            if status != previous {
                eprintln!("{} {status}", Local::now());
                previous = status
            }
            let day = Local::now().date_naive();
            let ra_active = status == "RetroArch playing";
            let inactive = !ra_active && sample.as_ref().is_none_or(|s| !s.active());
            let played = sample.as_ref().map(|s| s.played);
            if (testing || game.is_some())
                && !real
                && let Some(s) = &sample
            {
                let target = game.unwrap_or(trial::Game::Trial2);
                if game.is_some()
                    && !s.trial_ready(target.name(), false)
                    && !s.trial_ready(target.name(), true)
                {
                    return Err(io::Error::other("unexpected quota cartridge"));
                }
                if trial.is_none() && !observe_only {
                    match trial::Trial::arm(s, target) {
                        Ok(session) => trial = Some(session),
                        Err(error) if game.is_some() => {
                            eprintln!("accounting only, save and exit disabled: {error}");
                            observe_only = true;
                        }
                        Err(error) => return Err(error),
                    }
                }
            }
            let ms = if retro {
                clock.tick(ra_active, day, start.elapsed())
            } else {
                tracker.observe(sample.clone(), day, start.elapsed())
            };
            if ms > 0 {
                let total = ledger.milliseconds.entry(day).or_default();
                *total = total.saturating_add(ms);
                pending += ms;
            }
            credited += ms;
            let used = ledger.milliseconds.get(&day).copied().unwrap_or_default();
            let remaining = if managed {
                policy.remaining(day, used)
            } else {
                180000u64.saturating_sub(credited)
            };
            if ms > 0
                && (library.is_some()
                    || matches!(game, Some(trial::Game::Family | trial::Game::Kart)))
            {
                let next = warnings::level(remaining);
                if next != level
                    && let Some(n) = next
                {
                    warnings::notify(n, retro);
                    // RetroArch shows a message itself.
                    if !retro
                        && n > 0
                        && notice.as_ref().is_none_or(|h| h.is_finished())
                        && let (Some(t), Some(a)) = (&target, &approval)
                    {
                        let page = if n == 1 { "--one-game" } else { "--five-game" };
                        notice = Some(notice::start(
                            dir.clone(),
                            t.clone(),
                            a.crc().to_owned(),
                            move || screen(page),
                        ));
                    }
                }
                level = next;
                exhausted = remaining == 0;
            }
            if game == Some(trial::Game::Family) && remaining == 0 {
                exhausted = true;
            }
            let mut save = pending > 0
                && (stop || sec >= retry_save)
                && (inactive
                    || pending >= 30000
                    || (managed && remaining == 0 && used.saturating_sub(ms) < policy.limit(day)));
            if save {
                match ledger.save(&dir) {
                    Ok(()) => {
                        if managed {
                            eprintln!("{day} used_ms={used} remaining_ms={remaining}");
                        }
                        pending = 0;
                    }
                    // Keep counting a running game. The total stays in memory.
                    Err(e) if managed => {
                        eprintln!("checkpoint failed, still counting: {e}");
                        retry_save = sec + 5;
                        save = false;
                    }
                    Err(e) => return Err(e),
                }
            }
            if let Some(log) = diagnostics.as_mut()
                && let Err(e) = log.record(sec, status, played, credited, save)
            {
                if !managed {
                    return Err(e);
                }
                eprintln!("session log stopped: {e}");
                diagnostics = None;
            }
            if stop {
                return Ok(());
            }
            if ms > 0
                && remaining == 0
                && let Some(t) = target.as_ref()
                && let Some(attempts) = approval.as_mut()
                && attempts.due(start.elapsed())
            {
                let outcome = if retro {
                    child
                        .as_mut()
                        .and_then(|c| c.stdin.as_mut())
                        .ok_or_else(|| io::Error::other("no RetroArch stdin"))
                        .and_then(|input| exit::retro_exit(&dir, t, attempts, input))
                } else {
                    exit::pickles_exit(&dir, t, attempts)
                };
                match outcome {
                    Ok(()) => approval = None,
                    Err(e) => {
                        attempts.failed(start.elapsed());
                        if attempts.spent() {
                            eprintln!("auto-exit stopped, save and exit manually: {e}");
                        } else {
                            eprintln!("auto-exit delayed, trying again: {e}");
                        }
                        if retro {
                            retroarch::message(0)
                        }
                    }
                }
            }
            if let Some(t) = trial.as_mut() {
                let Some(s) = sample.as_ref() else {
                    eprintln!("session ended");
                    return Ok(());
                };
                match t.step(s, remaining, ms, &disabled) {
                    Ok(true) => return Ok(()),
                    Ok(false) => {}
                    Err(error) if game.is_some() => {
                        eprintln!("accounting only, no further commands: {error}");
                        trial = None;
                        observe_only = true;
                    }
                    Err(error) => return Err(error),
                }
            }
            thread::sleep(Duration::from_secs(1));
        }
    })();
    // It resumes the game, also when monitoring has stopped.
    if notice.is_some_and(|h| h.join().is_err()) {
        eprintln!("warning screen failed");
    }
    if let Some(mut c) = child {
        if result.is_err()
            && let Err(e) = ledger.save(&dir)
        {
            eprintln!("final checkpoint failed: {e}");
        }
        if let Err(ref e) = result {
            eprintln!("monitor stopped: {e}");
        }
        let status = c.wait()?;
        eprintln!("launcher {status}");
        if exhausted && status.success() {
            expired();
        }
        // muOS reads this. Pickles uses 64 to switch to another game.
        if (library.is_some()
            || matches!(
                game,
                Some(trial::Game::Native | trial::Game::Family | trial::Game::Kart)
            ))
            && !status.success()
        {
            std::process::exit(status.code().unwrap_or(1));
        }
    }
    result
}

fn launcher(host: &str) -> PathBuf {
    // Lets the process tests supply a launcher. Release builds ignore it.
    #[cfg(debug_assertions)]
    if let Some(dir) = env::var_os("LEOLOCK_TEST_LAUNCH") {
        return PathBuf::from(dir).join(format!("{host}-general.sh"));
    }
    PathBuf::from(format!("/opt/muos/script/launch/{host}-general.sh"))
}
fn expired() {
    screen("--expired");
}
fn screen(action: &str) -> bool {
    let panel = "/run/muos/storage/application/LeoLock/show.sh";
    // A game waits behind these pages.
    let limit = if action.ends_with("-game") { 6 } else { 10 };
    let shown = run_for(
        std::process::Command::new(panel).arg(action),
        Duration::from_secs(limit),
    );
    if let Err(e) = &shown {
        eprintln!("{action} screen unavailable: {e}");
    }
    shown.is_ok()
}
// A stuck screen must not hold up a paused game or the way back to the menu.
fn run_for(command: &mut std::process::Command, limit: Duration) -> io::Result<()> {
    let mut child = command.spawn()?;
    let start = Instant::now();
    let mut killed = false;
    loop {
        if let Some(status) = child.try_wait()? {
            return if status.success() {
                Ok(())
            } else {
                Err(io::Error::other(status.to_string()))
            };
        }
        if start.elapsed() >= limit && !killed {
            child.kill()?;
            killed = true;
        }
        if start.elapsed() >= limit + Duration::from_secs(1) {
            return Err(io::Error::other("did not close"));
        }
        thread::sleep(Duration::from_millis(50));
    }
}
#[test]
fn stuck_screen_is_closed() {
    let start = Instant::now();
    let mut sleep = std::process::Command::new("sleep");
    assert!(run_for(sleep.arg("20"), Duration::from_millis(200)).is_err());
    assert!(start.elapsed() < Duration::from_secs(5));
    assert!(
        run_for(
            &mut std::process::Command::new("true"),
            Duration::from_secs(5)
        )
        .is_ok()
    );
}
