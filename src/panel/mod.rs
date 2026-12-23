mod auth;
mod view;
use crate::{native, quota::Policy, storage::Ledger, trial::Game};
use chrono::{Datelike, Local, NaiveDate};
use sdl2::{
    event::{Event, WindowEvent},
    joystick::HatState,
    keyboard::Keycode,
    pixels::PixelFormatEnum,
};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::Path,
    time::{Duration, Instant},
};
use view::Frame;

pub(crate) fn store(dir: &Path, name: &str, v: &impl serde::Serialize) -> io::Result<()> {
    let (tmp, mut f) = crate::storage::temporary(dir, name)?;
    f.write_all(&serde_json::to_vec_pretty(v)?)?;
    f.sync_all()?;
    fs::rename(tmp, dir.join(name))?;
    File::open(dir)?.sync_all()
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Unlock,
    New,
    Confirm,
    Home,
    Week,
    Bonus,
    Games,
    Approve,
    Auto,
    Reminder,
    Expired,
    Five,
    One,
}
#[derive(Clone, Copy, PartialEq)]
enum Key {
    Up,
    Down,
    Left,
    Right,
    Accept,
    Back,
}
struct Menu {
    page: Page,
    row: usize,
    pin: [u8; 4],
    first: [u8; 4],
    existing: bool,
    policy: Policy,
    used: u64,
    day: NaiveDate,
    enabled: Vec<Option<bool>>,
    auto: Vec<bool>,
    pending: usize,
    manual: usize,
    in_game: bool,
    quiet: Option<Instant>,
    skipped: Vec<String>,
    known: std::collections::BTreeSet<String>,
    first_game: usize,
    titles: Vec<crate::collection::Title>,
    note: String,
    delay: i64,
}
const GAMES: [Game; 2] = [Game::Family, Game::Kart];
const GRANTS: [u16; 3] = [5, 15, 30];
const DAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];
impl Menu {
    fn target(&self, i: usize) -> Option<crate::collection::Title> {
        match i {
            0 => None,
            1 => crate::collection::Title::parse(Path::new(&Game::Kart.rom())),
            _ => self.titles.get(i - 2).cloned(),
        }
    }
    fn title(&self, i: usize) -> &str {
        if i < 2 {
            GAMES[i].name()
        } else {
            &self.titles[i - 2].name
        }
    }
    fn new(page: Page) -> Self {
        Self {
            page,
            row: 0,
            pin: [0; 4],
            first: [0; 4],
            existing: false,
            policy: Policy::default(),
            used: 0,
            day: Local::now().date_naive(),
            enabled: vec![None; 2],
            auto: vec![false; 2],
            pending: 0,
            manual: 0,
            in_game: false,
            quiet: None,
            skipped: vec![],
            known: Default::default(),
            first_game: 0,
            titles: vec![],
            note: String::new(),
            delay: 0,
        }
    }
    fn go(&mut self, page: Page) {
        self.page = page;
        self.row = 0;
        self.pin = [0; 4];
        self.note.clear();
    }
    fn hook(&self, i: usize, enable: bool) -> io::Result<bool> {
        if i < 2 {
            native::family_hook(GAMES[i], Some(enable))
        } else {
            self.titles[i - 2].hook(Some(enable))
        }
    }
    fn switch(&mut self, dir: &Path, i: usize, enable: bool) -> io::Result<()> {
        // Save and exit has its own approval and never comes back by itself.
        if let Some(t) = self.target(i) {
            crate::exit::authorize(dir, &t, Some(false))?;
            self.auto[i] = false;
        }
        self.enabled[i] = Some(self.hook(i, enable)?);
        Ok(())
    }
    // Games the parent has not been told about: first those without a time
    // limit, then those with a limit but without save and exit. Routes live on
    // the device and can outlast the approvals in the data folder.
    fn unreviewed(&self) -> [Vec<String>; 2] {
        let mut new = [vec![], vec![]];
        for i in 1..self.enabled.len() {
            let Some(t) = self.target(i).filter(|t| Path::new(&t.rom).is_file()) else {
                continue;
            };
            let (kind, key) = match self.enabled[i] {
                Some(false) => (0, t.rom),
                Some(true) if !self.auto[i] => (1, format!("manual:{}", t.rom)),
                _ => continue,
            };
            if !self.known.contains(&key) {
                new[kind].push(key);
            }
        }
        new
    }
    fn open(&mut self, dir: &Path) -> io::Result<()> {
        self.go(Page::Home);
        self.existing = true;
        self.first = [0; 4];
        self.policy = Policy::load(dir)?;
        if !dir.join("policy.json").try_exists()? {
            store(dir, "policy.json", &self.policy)?
        }
        self.used = Ledger::load(dir)?
            .milliseconds
            .get(&self.day)
            .copied()
            .unwrap_or_default();
        self.enabled = GAMES.map(|g| native::family_hook(g, None).ok()).to_vec();
        let catalog = crate::collection::scan(Path::new("/mnt/mmc/ROMS")).unwrap_or_else(|e| {
            eprintln!("scan failed: {e}");
            Default::default()
        });
        (self.titles, self.skipped) = (catalog.titles, catalog.skipped);
        let kart_found = self.titles.iter().any(|t| t.rom == Game::Kart.rom());
        self.titles.retain(|t| t.name != Game::Kart.name());
        if let Err(e) = crate::collection::recover(Path::new(native::OVERRIDES), &mut self.titles) {
            eprintln!("override scan: {e}")
        }
        self.skipped
            .retain(|name| self.titles.iter().all(|t| t.name != *name));
        self.enabled
            .extend(self.titles.iter().map(|t| t.hook(None).ok()));
        self.first_game = usize::from(
            self.enabled[0] == Some(false)
                && !Path::new(&Game::Family.rom()).is_file()
                && (kart_found || !self.titles.is_empty()),
        );
        self.auto = (0..self.enabled.len())
            .map(|i| {
                self.target(i)
                    .is_some_and(|t| crate::exit::authorize(dir, &t, None).unwrap_or(false))
            })
            .collect();
        if !dir.join("DISABLE").try_exists()? {
            let path = dir.join("reviewed.json");
            if path.try_exists()? {
                self.known = serde_json::from_slice(&fs::read(path)?)?;
            }
            let new = self.unreviewed();
            [self.pending, self.manual] = [new[0].len(), new[1].len()];
            if self.pending + self.manual > 0 {
                self.known.extend(new.into_iter().flatten());
                store(dir, "reviewed.json", &self.known)?;
                self.go(Page::Reminder);
            }
        }
        Ok(())
    }
    // Extra presses, or presses queued during a slow step, must not confirm
    // the page that opens next.
    fn press(&mut self, key: Key, dir: &Path) -> io::Result<bool> {
        if self.quiet.is_some_and(|until| Instant::now() < until) {
            return Ok(true);
        }
        let page = self.page;
        let open = self.input(key, dir)?;
        if self.page != page {
            self.quiet = Some(Instant::now() + Duration::from_millis(400));
        }
        Ok(open)
    }
    fn input(&mut self, key: Key, dir: &Path) -> io::Result<bool> {
        use Key::*;
        use Page::*;
        self.note.clear();
        if key == Back {
            if self.page == Week {
                self.policy = Policy::load(dir)?;
            }
            match self.page {
                Home | Unlock | Expired => return Ok(false),
                New if !self.existing => return Ok(false),
                Confirm => self.go(New),
                Approve | Auto => self.page = Games,
                _ => self.go(Home),
            }
            return Ok(true);
        }
        if matches!(self.page, New | Confirm | Unlock) {
            if self.delay > 0 {
                return Ok(true);
            }
            let digit = &mut self.pin[self.row];
            match key {
                Up => *digit = (*digit + 1) % 10,
                Down => *digit = (*digit + 9) % 10,
                Left => self.row = self.row.saturating_sub(1),
                Right => self.row = (self.row + 1).min(3),
                Accept if self.row < 3 => self.row += 1,
                Accept => match self.page {
                    New => {
                        self.first = self.pin;
                        self.go(Confirm);
                    }
                    Confirm if self.first == self.pin => {
                        auth::set(dir, &self.pin)?;
                        self.open(dir)?;
                        if self.page == Home {
                            self.note = "PIN saved".into();
                        }
                    }
                    Confirm => {
                        self.go(New);
                        self.note = "PINs did not match".into();
                    }
                    _ => {
                        let now = Local::now().timestamp();
                        if auth::verify(dir, &self.pin, now)? {
                            self.open(dir)?
                        } else {
                            self.go(Unlock);
                            self.delay = auth::wait(dir, now)?;
                            self.note = "Incorrect PIN".into();
                        }
                    }
                },
                _ => {}
            }
            return Ok(true);
        }
        let count = match self.page {
            Home => 4,
            Week => 7,
            Bonus => 3,
            Games => self.enabled.len() - self.first_game,
            _ => 1,
        };
        if key == Up || key == Down {
            if !matches!(self.page, Approve | Auto) {
                let offset = if self.page == Games {
                    self.first_game
                } else {
                    0
                };
                self.row =
                    offset + (self.row - offset + if key == Up { count - 1 } else { 1 }) % count;
            }
            return Ok(true);
        }
        match (self.page, key) {
            (Home | Reminder, Accept) => {
                self.go(if self.page == Reminder {
                    Games
                } else {
                    [Week, Bonus, Games, New][self.row]
                });
                if self.page == Games {
                    self.row = self.first_game;
                }
                if self.page == Week {
                    self.row = self.day.weekday().num_days_from_monday() as usize;
                }
            }
            (Week, Left | Right) => {
                let value = &mut self.policy.minutes[self.row];
                let step = if *value < 5 || (*value == 5 && key == Left) {
                    1
                } else {
                    5
                };
                *value = if key == Right {
                    value.saturating_add(step).min(1440)
                } else {
                    value.saturating_sub(step)
                };
            }
            (Week, Accept) => {
                store(dir, "policy.json", &self.policy)?;
                self.open(dir)?;
                self.note = "Week saved".into();
            }
            (Bonus, Accept) => {
                let grant = GRANTS[self.row];
                // After a manually ended overrun the parent still grants usable minutes.
                let overrun = self
                    .used
                    .saturating_sub(self.policy.limit(self.day))
                    .div_ceil(60000)
                    .min(1440) as u16;
                let extra = self.policy.extra_minutes.entry(self.day).or_default();
                *extra = extra
                    .saturating_add(overrun)
                    .saturating_add(grant)
                    .min(1440);
                store(dir, "policy.json", &self.policy)?;
                self.open(dir)?;
                self.note = "Extra time saved".into();
            }
            (Games, Right) if self.row > 0 && self.enabled[self.row] == Some(true) => {
                self.page = Auto
            }
            (Auto, Accept) => {
                let i = self.row;
                if let Some(t) = self.target(i) {
                    match crate::exit::authorize(dir, &t, Some(!self.auto[i])) {
                        Ok(state) => {
                            self.auto[i] = state;
                            self.note = "Setting saved".into();
                        }
                        Err(e) => {
                            eprintln!("auto approval: {e}");
                            self.note = "Failed - check panel.log".into();
                        }
                    }
                }
                self.page = Games;
            }
            (Games, Accept) if self.enabled[self.row].is_some() => self.page = Approve,
            (Approve, Accept) => {
                let i = self.row;
                let enable = self.enabled[i] == Some(false);
                self.page = Games;
                match self.switch(dir, i, enable) {
                    // Ask for the separate save and exit approval right away.
                    Ok(()) if enable && i > 0 => self.page = Auto,
                    Ok(()) => self.note = "Setting saved".into(),
                    Err(e) => {
                        eprintln!("hook update failed: {e}");
                        self.note = "Failed - check panel.log".into();
                    }
                }
            }
            _ => {}
        }
        Ok(true)
    }
}

fn key(event: Event) -> Option<Key> {
    use Key::*;
    match event {
        Event::Quit { .. } => Some(Back),
        Event::KeyDown {
            keycode: Some(k),
            repeat: false,
            ..
        } => match k {
            Keycode::UP => Some(Up),
            Keycode::DOWN => Some(Down),
            Keycode::LEFT => Some(Left),
            Keycode::RIGHT => Some(Right),
            Keycode::RETURN => Some(Accept),
            Keycode::ESCAPE => Some(Back),
            _ => None,
        },
        Event::JoyHatMotion { state, .. } => match state {
            HatState::Up => Some(Up),
            HatState::Down => Some(Down),
            HatState::Left => Some(Left),
            HatState::Right => Some(Right),
            _ => None,
        },
        Event::JoyButtonDown { button_idx: 2, .. } => Some(Accept),
        Event::JoyButtonDown {
            button_idx: 3 | 10, ..
        } => Some(Back),
        _ => None,
    }
}

pub fn run(action: &str) -> io::Result<()> {
    let timeout = Duration::from_secs(if action == "--expired" {
        4
    } else if matches!(action, "--five" | "--one" | "--five-game" | "--one-game") {
        2
    } else {
        90
    });
    display(action, Path::new("data"), timeout).map(|_| ())
}

fn display(action: &str, dir: &Path, timeout: Duration) -> io::Result<u64> {
    let mut frame = Frame::new();
    if action == "--preview" {
        return view::preview(&mut frame).map(|_| 0);
    }
    let in_game = matches!(action, "--five-game" | "--one-game");
    let child = in_game || matches!(action, "--expired" | "--five" | "--one");
    let mut menu = Menu::new(if child {
        match action {
            "--five" | "--five-game" => Page::Five,
            "--one" | "--one-game" => Page::One,
            _ => Page::Expired,
        }
    } else if dir.join("pin.json").try_exists()? {
        Page::Unlock
    } else {
        Page::New
    });
    menu.in_game = in_game;
    if !child {
        fs::create_dir_all(dir)?;
        menu.delay = auth::wait(dir, Local::now().timestamp())?;
    }
    let sdl = sdl2::init().map_err(io::Error::other)?;
    let video = sdl.video().map_err(io::Error::other)?;
    let window = video
        .window("LeoLock", 640, 480)
        .fullscreen_desktop()
        .build()
        .map_err(io::Error::other)?;
    let mut canvas = window
        .into_canvas()
        .software()
        .build()
        .map_err(io::Error::other)?;
    canvas
        .set_logical_size(640, 480)
        .map_err(io::Error::other)?;
    sdl.mouse().show_cursor(false);
    let textures = canvas.texture_creator();
    let mut texture = textures
        .create_texture_streaming(PixelFormatEnum::RGB24, 640, 480)
        .map_err(io::Error::other)?;
    let joy = sdl.joystick().map_err(io::Error::other)?;
    let _devices: Vec<_> = (0..joy.num_joysticks().unwrap_or(0))
        .filter_map(|i| joy.open(i).ok())
        .collect();
    let mut events = sdl.event_pump().map_err(io::Error::other)?;
    let start = Instant::now();
    let mut last = start;
    let mut next_present = start;
    let mut presentations = 0;
    let mut exposed = true;
    eprintln!(
        "panel {} {action} driver={} size={:?}",
        env!("CARGO_PKG_VERSION"),
        video.current_video_driver(),
        canvas.output_size().ok()
    );
    let mut dirty = true;
    loop {
        if last.elapsed() >= timeout || menu.day != Local::now().date_naive() {
            break;
        }
        if menu.delay > 0 {
            let delay = auth::wait(dir, Local::now().timestamp())?;
            dirty |= delay != menu.delay;
            menu.delay = delay;
        }
        if dirty {
            frame.draw(&menu);
            texture
                .update(None, &frame.pixels, 640 * 3)
                .map_err(io::Error::other)?;
        }
        // The handheld can discard a frame during the display handoff.
        // Re-present cached pixels without re-running font rasterization.
        if dirty || exposed || Instant::now() >= next_present {
            canvas.clear();
            canvas
                .copy(&texture, None, None)
                .map_err(io::Error::other)?;
            canvas.present();
            presentations += 1;
            if presentations == 3 {
                eprintln!("panel {action} submitted 3 frames");
            }
            let interval = if start.elapsed() < Duration::from_secs(1) {
                33
            } else if child {
                100
            } else {
                500
            };
            next_present = Instant::now() + Duration::from_millis(interval);
            dirty = false;
            exposed = false;
        }
        let wait = next_present
            .saturating_duration_since(Instant::now())
            .as_millis()
            .clamp(1, 100) as u32;
        if let Some(event) = events.wait_event_timeout(wait) {
            match &event {
                Event::Window {
                    win_event:
                        WindowEvent::Shown
                        | WindowEvent::Exposed
                        | WindowEvent::Restored
                        | WindowEvent::FocusGained
                        | WindowEvent::SizeChanged(..),
                    ..
                } => exposed = true,
                Event::RenderTargetsReset { .. } | Event::RenderDeviceReset { .. } => dirty = true,
                _ => {}
            }
            if matches!(event, Event::Quit { .. }) {
                break;
            }
            if let Some(k) = key(event) {
                if child {
                    if k == Key::Back {
                        break;
                    }
                    continue;
                }

                if !menu.press(k, dir)? {
                    break;
                }
                dirty = true;
                last = Instant::now();
            }
        }
    }
    eprintln!(
        "panel {action} closed after {} ms, {presentations} frames",
        start.elapsed().as_millis()
    );
    Ok(presentations)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_present_without_any_input() -> io::Result<()> {
        // Set the SDL driver in a separate process, never in the test runner.
        if std::env::var_os("LEOLOCK_DUMMY_PANEL").is_none() {
            let status = std::process::Command::new(std::env::current_exe()?)
                .args([
                    "--exact",
                    "panel::tests::settings_present_without_any_input",
                ])
                .env("LEOLOCK_DUMMY_PANEL", "1")
                .env("SDL_VIDEODRIVER", "dummy")
                .status()?;
            assert!(status.success());
            return Ok(());
        }
        let dir = std::env::temp_dir().join(format!("panel-start-{}", std::process::id()));
        let count = display("--settings", &dir, Duration::from_millis(650))?;
        assert!(count >= 3, "expected repeated startup frames, got {count}");
        assert!(!dir.join("pin.json").exists());
        fs::remove_dir_all(dir)
    }
    #[test]
    fn parent_workflow_confirms_pin_saves_week_and_grants_today() -> io::Result<()> {
        use Key::*;
        let dir = std::env::temp_dir().join(format!("panel-{}", std::process::id()));
        fs::create_dir(&dir)?;
        let mut menu = Menu::new(Page::New);
        for _ in 0..2 {
            for k in [Up, Accept, Accept, Accept, Accept] {
                menu.input(k, &dir)?;
            }
        }
        assert!(menu.page == Page::Home);
        assert!(auth::verify(&dir, &[1, 0, 0, 0], 123)?);
        let i = menu.day.weekday().num_days_from_monday() as usize;
        for k in [Accept, Left, Back] {
            menu.input(k, &dir)?;
        }
        assert_eq!(menu.policy.minutes[i], 60);
        for k in [Accept, Left, Accept, Down, Accept, Down, Accept] {
            menu.input(k, &dir)?;
        }
        let p = Policy::load(&dir)?;
        assert_eq!(p.minutes[i], 55);
        assert_eq!(p.limit(menu.day), 70 * 60000);
        assert_eq!(p.extra_minutes.len(), 1);
        menu.used = 80 * 60000;
        menu.go(Page::Bonus);
        menu.input(Accept, &dir)?;
        assert_eq!(Policy::load(&dir)?.remaining(menu.day, 80 * 60000), 300000);
        fs::remove_dir_all(dir)
    }
    #[test]
    fn mismatched_pin_never_reaches_home() -> io::Result<()> {
        let mut menu = Menu::new(Page::New);
        let dir = Path::new("unused");
        for k in [Key::Accept; 4] {
            menu.input(k, dir)?;
        }
        menu.input(Key::Up, dir)?;
        for k in [Key::Accept; 4] {
            menu.input(k, dir)?;
        }
        assert!(menu.page == Page::New);
        assert!(!menu.input(Key::Back, dir)?);
        Ok(())
    }
    #[test]
    fn auto_exit_requires_enabled_title_and_confirmation() -> io::Result<()> {
        let mut menu = Menu::new(Page::Games);
        let dir = std::env::temp_dir().join(format!("auto-cancel-{}", std::process::id()));
        fs::create_dir(&dir)?;
        menu.row = 1;
        menu.enabled[1] = Some(false);
        menu.input(Key::Right, &dir)?;
        assert!(menu.page == Page::Games);
        menu.enabled[1] = Some(true);
        menu.input(Key::Right, &dir)?;
        assert!(menu.page == Page::Auto);
        menu.input(Key::Down, &dir)?;
        assert_eq!(menu.row, 1);
        menu.input(Key::Back, &dir)?;
        assert!(menu.page == Page::Games && !menu.auto[1]);
        assert_eq!(fs::read_dir(&dir)?.count(), 0);
        fs::remove_dir(dir)
    }
    #[test]
    fn reminder_lists_new_unlimited_games_and_enables_nothing() -> io::Result<()> {
        let dir = std::env::temp_dir().join(format!("reminder-{}", std::process::id()));
        fs::create_dir(&dir)?;
        let mut title = crate::collection::Title::parse(Path::new("gb/A.gb")).expect("title");
        title.rom = dir.join("A.gb").to_string_lossy().into();
        fs::write(&title.rom, [])?;
        let rom = title.rom.clone();
        let mut menu = Menu::new(Page::Reminder);
        menu.titles = vec![title];
        menu.auto.push(false);
        let manual = format!("manual:{rom}");
        for (state, auto, expected) in [
            (Some(false), false, [vec![rom.clone()], vec![]]),
            (Some(true), false, [vec![], vec![manual.clone()]]),
            (Some(true), true, [vec![], vec![]]),
            (None, false, [vec![], vec![]]),
        ] {
            menu.enabled = vec![None, None, state];
            menu.auto[2] = auto;
            assert_eq!(menu.unreviewed(), expected);
        }
        menu.auto[2] = false;
        menu.known.extend([rom, manual]);
        for state in [true, false] {
            menu.enabled[2] = Some(state);
            assert!(menu.unreviewed().iter().all(Vec::is_empty));
        }

        // Extra presses of A after the PIN only open the list.
        menu.row = 0;
        for _ in 0..3 {
            menu.press(Key::Accept, &dir)?;
        }
        assert!(menu.page == Page::Games && menu.quiet.is_some());
        assert!(menu.enabled[2] == Some(false) && !menu.auto[2]);
        menu.go(Page::Reminder);
        menu.input(Key::Back, &dir)?;
        assert!(menu.page == Page::Home);
        assert_eq!(fs::read_dir(&dir)?.count(), 1);
        fs::remove_dir_all(dir)
    }
}
