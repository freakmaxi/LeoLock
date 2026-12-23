use super::{DAYS, GRANTS, Menu, Page};
use fontdue::Font;
use std::{fs, io};
type Color = [u8; 3];
const DARK: Color = [15, 29, 39];
const BOX: Color = [30, 51, 63];
const PAPER: Color = [248, 246, 233];
const SOFT: Color = [166, 193, 201];
const MINT: Color = [109, 222, 190];
const SUN: Color = [255, 196, 84];
const ORANGE: Color = [224, 119, 51];
pub struct Frame {
    pub pixels: Vec<u8>,
    font: Font,
}
impl Frame {
    pub fn new() -> Self {
        Self {
            pixels: vec![0; 640 * 480 * 3],
            font: Font::from_bytes(
                include_bytes!("../../assets/AtkinsonHyperlegible-Bold.ttf").as_slice(),
                Default::default(),
            )
            .expect("bundled font"),
        }
    }
    fn dot(&mut self, x: i32, y: i32, c: Color, a: u8) {
        if !(0..640).contains(&x) || !(0..480).contains(&y) {
            return;
        }
        let p = ((y * 640 + x) * 3) as usize;
        for (i, v) in c.iter().enumerate() {
            self.pixels[p + i] = ((u32::from(*v) * u32::from(a)
                + u32::from(self.pixels[p + i]) * (255 - u32::from(a)))
                / 255) as u8
        }
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, c: Color) {
        if w <= 0 {
            return;
        }
        let r = r.min(w / 2).min(h / 2);
        for j in 0..h {
            let d = (r - j - 1).max(j - h + r).max(0);
            let inset = r - ((r * r - d * d) as f32).sqrt() as i32;
            for i in inset..w - inset {
                self.dot(x + i, y + j, c, 255)
            }
        }
    }
    fn circle(&mut self, x: i32, y: i32, r: i32, c: Color) {
        self.rect(x - r, y - r, 2 * r, 2 * r, r, c)
    }
    fn txt(&mut self, mut x: i32, y: i32, size: i32, c: Color, s: &str) {
        for ch in s.chars() {
            let (m, b) = self.font.rasterize(ch, size as f32);
            for (i, a) in b.into_iter().enumerate() {
                self.dot(
                    x + m.xmin + (i % m.width) as i32,
                    y - m.ymin - m.height as i32 + (i / m.width) as i32 + 1,
                    c,
                    a,
                )
            }
            x += m.advance_width.round() as i32;
        }
    }
    fn center(&mut self, y: i32, size: i32, c: Color, s: &str) {
        let w: i32 = s
            .chars()
            .map(|ch| self.font.metrics(ch, size as f32).advance_width.round() as i32)
            .sum();
        self.txt((640 - w) / 2, y, size, c, s)
    }
    fn lion(&mut self, x: i32, y: i32, u: i32) {
        self.circle(x, y, 10 * u, ORANGE);
        for i in 0..12 {
            let a = i as f32 * std::f32::consts::TAU / 12.;
            self.circle(
                x + (a.cos() * 8. * u as f32) as i32,
                y + (a.sin() * 8. * u as f32) as i32,
                3 * u,
                ORANGE,
            )
        }
        for t in [-1, 1] {
            self.circle(x + 5 * t * u, y - 5 * u, 3 * u, SUN);
            self.circle(x + 5 * t * u, y - 5 * u, 2 * u, ORANGE);
        }
        self.circle(x, y, 7 * u, SUN);
        for t in [-1, 1] {
            self.circle(x + 3 * t * u, y - u, u, DARK);
            self.circle(x + 2 * t * u, y + 3 * u, 3 * u, PAPER);
        }
        self.rect(x - 2 * u, y + u, 4 * u, 2 * u, u, DARK);
        self.rect(x - u / 2, y + 2 * u, u, 2 * u, 0, DARK);
    }
    // muOS themes paint every opaque pixel of an icon in one color, so the ears,
    // eyes, nose and mouth are cut out. Coordinates fit a 32 pixel icon.
    fn icon(&mut self, side: i32) -> Vec<u8> {
        const CUT: Color = [0, 0, 0];
        let scale = side as f32 / 32.;
        self.pixels.fill(0);
        let mut disc = |x: f32, y: f32, r: f32, c: Color| {
            let at = |v: f32| ((v + 16.) * scale).round() as i32;
            self.circle(at(x), at(y), (r * scale).round() as i32, c)
        };
        for i in 0..12 {
            let a = i as f32 * std::f32::consts::TAU / 12.;
            disc(a.cos() * 12., a.sin() * 12., 3.7, ORANGE);
        }
        disc(0., 0., 12.5, ORANGE);
        disc(0., 0.8, 10.2, CUT);
        for x in [-7.6, 7.6] {
            disc(x, -7.8, 5.2, CUT);
            disc(x, -7.8, 3.9, SUN);
            disc(x, -7.8, 1.5, CUT);
        }
        disc(0., 0.8, 8.7, SUN);
        for side in [-1., 1.] {
            disc(side * 2.2, 4.8, 3., PAPER);
            disc(side * 3.9, -1.2, 1.6, CUT);
            // Half of the mouth, from the nose down and outwards.
            for i in 0..=24 {
                let a = i as f32 * std::f32::consts::PI / 24.;
                disc(side * (1.9 - 1.9 * a.cos()), 5.2 + 1.7 * a.sin(), 0.6, CUT);
            }
        }
        // The nose is a triangle that points down.
        for i in 0..=24 {
            let t = i as f32 / 24.;
            for j in -12..=12 {
                disc(j as f32 / 12. * 2.3 * (1. - t), 1.9 + 2.4 * t, 0.5, CUT);
            }
        }
        disc(0., 4.8, 0.6, CUT);
        let mut rgba = Vec::new();
        for row in self.pixels.chunks_exact(640 * 3).take(side as usize) {
            for pixel in row.chunks_exact(3).take(side as usize) {
                rgba.extend_from_slice(pixel);
                rgba.push(if pixel == CUT { 0 } else { 255 });
            }
        }
        rgba
    }
    fn header(&mut self, title: &str) {
        self.lion(50, 41, 2);
        self.txt(85, 51, 30, PAPER, title);
        self.txt(493, 48, 20, MINT, "LEOLOCK");
    }
    fn row(&mut self, y: i32, h: i32, active: bool, name: &str, value: &str) {
        let c = if active { DARK } else { PAPER };
        self.rect(32, y, 576, h, 12, if active { SUN } else { BOX });
        self.txt(52, y + h / 2 + 8, 23, c, name);
        self.txt(
            454,
            y + h / 2 + 8,
            22,
            if active { DARK } else { MINT },
            value,
        );
    }
    pub fn draw(&mut self, m: &Menu) {
        use Page::*;
        self.rect(0, 0, 640, 480, 0, DARK);
        let footer = match m.page {
            Five | One => {
                self.lion(320, 148, 8);
                self.center(
                    310,
                    38,
                    SUN,
                    match (m.page == Five, m.in_game) {
                        (true, true) => "5 minutes left",
                        (false, true) => "1 minute left",
                        (true, false) => "5 minutes or less",
                        (false, false) => "1 minute or less",
                    },
                );
                self.center(363, 27, PAPER, "Remember to save your game.");
                if m.in_game {
                    "Your game continues in a moment"
                } else {
                    "Starting game"
                }
            }
            Expired => {
                for (x, y) in [
                    (132, 110),
                    (503, 146),
                    (453, 58),
                    (175, 208),
                    (515, 268),
                    (86, 280),
                ] {
                    self.rect(x - 2, y - 9, 4, 18, 2, SUN);
                    self.rect(x - 9, y - 2, 18, 4, 2, SUN)
                }
                self.lion(320, 148, 8);
                self.center(313, 46, SUN, "Time for a break!");
                self.center(363, 27, PAPER, "Let's play again tomorrow.");
                "Returning to the menu"
            }
            Unlock | New | Confirm => {
                self.lion(320, 91, 5);
                self.center(
                    205,
                    34,
                    PAPER,
                    match m.page {
                        New => "Choose a parent PIN",
                        Confirm => "Confirm your PIN",
                        _ => "Enter parent PIN",
                    },
                );
                for i in 0..4 {
                    let x = 146 + 90 * i as i32;
                    self.rect(x, 241, 78, 90, 16, if i == m.row { SUN } else { BOX });
                    if i == m.row {
                        self.txt(x + 25, 302, 46, DARK, &m.pin[i].to_string());
                    } else if i < m.row {
                        self.circle(x + 39, 286, 9, MINT)
                    } else {
                        self.rect(x + 29, 285, 20, 3, 1, SOFT)
                    }
                }
                if m.delay > 0 {
                    self.center(382, 23, SUN, &format!("Try again in {} seconds", m.delay))
                } else {
                    self.center(382, 22, SOFT, "Up / Down changes a digit")
                }
                "Left / Right   Move      A   Next      B   Back"
            }
            Home => {
                self.header("Today");
                let total = m.policy.limit(m.day);
                let left = total.saturating_sub(m.used);
                self.txt(
                    36,
                    123,
                    40,
                    PAPER,
                    &format!("{} min left", left.div_ceil(60000)),
                );
                self.txt(
                    332,
                    119,
                    22,
                    SOFT,
                    &format!(
                        "{}m {:02}s used  /  {} min",
                        m.used / 60000,
                        m.used / 1000 % 60,
                        total / 60000
                    ),
                );
                self.rect(34, 143, 572, 11, 5, BOX);
                self.rect(34, 143, (572 * left / total.max(1)) as i32, 11, 5, MINT);
                for (i, s) in [
                    "Weekly limits",
                    "Add time today",
                    "Manage games",
                    "Change PIN",
                ]
                .iter()
                .enumerate()
                {
                    self.row(
                        178 + i as i32 * 61,
                        52,
                        m.row == i,
                        s,
                        if i == 0 {
                            DAYS[chrono::Datelike::weekday(&m.day).num_days_from_monday() as usize]
                        } else {
                            ">"
                        },
                    );
                }
                "Up / Down   Move        A   Open        B   Exit"
            }
            Week => {
                self.header("Weekly limits");
                for (i, s) in DAYS.iter().enumerate() {
                    self.row(
                        79 + i as i32 * 50,
                        44,
                        m.row == i,
                        s,
                        &format!("{} min", m.policy.minutes[i]),
                    );
                }
                "Left / Right   Adjust       A   Save       B   Cancel"
            }
            Bonus => {
                self.header("Add time today");
                self.txt(34, 121, 24, SOFT, "Extra time expires at local midnight.");
                for (i, n) in GRANTS.iter().enumerate() {
                    self.row(
                        162 + i as i32 * 80,
                        65,
                        m.row == i,
                        &format!("Add {n} minutes"),
                        "+",
                    )
                }
                "A   Add selected time        B   Cancel"
            }
            Games => {
                self.header("Manage games");
                let start = m.first_game + (m.row - m.first_game) / 5 * 5;
                for i in start..(start + 5).min(m.enabled.len()) {
                    let name = m.title(i);
                    let short = if name.chars().count() > 23 {
                        format!("{}...", name.chars().take(21).collect::<String>())
                    } else {
                        name.into()
                    };
                    self.row(
                        82 + 59 * (i - start) as i32,
                        52,
                        m.row == i,
                        &short,
                        match m.enabled[i] {
                            Some(true) if m.auto[i] => "Auto",
                            Some(true) if i == 0 => "On",
                            Some(true) => "Limit only",
                            Some(false) => "Off",
                            None => "Conflict",
                        },
                    );
                }
                self.center(
                    410,
                    20,
                    SOFT,
                    &format!(
                        "{} / {}    {}",
                        m.row + 1 - m.first_game,
                        m.enabled.len() - m.first_game,
                        if m.row == 0 {
                            "Test cartridge"
                        } else if m.auto[m.row] {
                            "Save and exit enabled"
                        } else if m.enabled[m.row] == Some(false) {
                            "No time limit"
                        } else {
                            "No automatic save and exit"
                        }
                    ),
                );
                if !m.skipped.is_empty() {
                    let list = format!("Cannot be limited: {}", m.skipped.join(", "));
                    let short = if list.chars().count() > 58 {
                        format!("{}...", list.chars().take(56).collect::<String>())
                    } else {
                        list
                    };
                    self.center(435, 18, ORANGE, &short);
                }
                if m.row > 0 && m.enabled[m.row] == Some(true) {
                    "A   Remove     Right   Auto-exit     B   Back"
                } else {
                    "A   Review change         B   Back"
                }
            }
            Reminder => {
                self.header("Game protection");
                self.lion(320, 132, 4);
                let count = |n: usize, one: &str, many: &str| match n {
                    0 => None,
                    1 => Some(format!("1 game {one}")),
                    n => Some(format!("{n} games {many}")),
                };
                let lines = [
                    count(m.pending, "has no time limit", "have no time limit"),
                    count(m.manual, "will not save and exit", "will not save and exit"),
                ];
                for (i, line) in lines.iter().flatten().enumerate() {
                    self.center(240 + i as i32 * 38, 29, SUN, line);
                }
                self.center(330, 22, PAPER, "Set this for each game in Manage games.");
                self.center(364, 21, SOFT, "Nothing has been changed.");
                "A   Manage games          B   Later"
            }
            Auto => {
                self.header("Auto-exit");
                self.center(
                    120,
                    30,
                    SUN,
                    if m.auto[m.row] {
                        "Turn off auto-exit?"
                    } else {
                        "Allow save and exit?"
                    },
                );
                for (i, line) in m
                    .title(m.row)
                    .chars()
                    .collect::<Vec<_>>()
                    .chunks(35)
                    .take(2)
                    .enumerate()
                {
                    self.center(
                        164 + i as i32 * 28,
                        22,
                        PAPER,
                        &line.iter().collect::<String>(),
                    );
                }
                if !m.auto[m.row] {
                    self.center(249, 21, PAPER, "Quick Save and Auto Save may be replaced.");
                    self.center(283, 21, PAPER, "RetroArch may rotate older slots.");
                    self.center(330, 20, SOFT, "LeoLock backs up existing states first.");
                    self.center(361, 20, SOFT, "If verification fails, exit manually.");
                } else {
                    self.center(270, 22, PAPER, "Launch limits will stay on.");
                }
                "A   Confirm         B   Cancel"
            }
            Approve => {
                self.header("Review change");
                let enable = m.enabled[m.row] == Some(false);
                self.center(
                    152,
                    36,
                    SUN,
                    if enable {
                        "Enable time limits?"
                    } else {
                        "Remove time limits?"
                    },
                );
                for (i, line) in m
                    .title(m.row)
                    .chars()
                    .collect::<Vec<_>>()
                    .chunks(35)
                    .take(2)
                    .enumerate()
                {
                    self.center(
                        198 + i as i32 * 28,
                        22,
                        PAPER,
                        &line.iter().collect::<String>(),
                    );
                }
                self.center(
                    271,
                    22,
                    SOFT,
                    if enable {
                        "Adds one muOS launch script for this title."
                    } else {
                        "Removes only the matching LeoLock script."
                    },
                );
                self.center(
                    315,
                    22,
                    SOFT,
                    if m.row == 0 {
                        "An existing Quick Save prevents auto-exit."
                    } else if enable {
                        "No forced exit. The next launch is blocked."
                    } else {
                        "Automatic save and exit will also stop."
                    },
                );
                "A   Confirm         B   Cancel"
            }
        };
        self.center(
            460,
            20,
            if m.note.is_empty() { SOFT } else { MINT },
            if m.note.is_empty() { footer } else { &m.note },
        );
    }
}
pub fn preview(f: &mut Frame) -> io::Result<()> {
    // Four times the final size. icons.sh scales the result down.
    for (name, size) in [("glyph", 32), ("grid", 120)] {
        fs::write(format!("target/{name}.rgba"), f.icon(size * 4))?;
    }
    for (name, page) in [
        ("today", Page::Home),
        ("weekly", Page::Week),
        ("pin", Page::Unlock),
        ("games", Page::Games),
        ("reminder", Page::Reminder),
        ("break", Page::Expired),
        ("five", Page::Five),
        ("one", Page::One),
        ("five-game", Page::Five),
        ("one-game", Page::One),
        ("add", Page::Bonus),
        ("review", Page::Approve),
        ("auto", Page::Auto),
    ] {
        let mut m = Menu::new(page);
        m.in_game = name.ends_with("-game");
        m.pending = 8;
        m.manual = 1;
        m.skipped = vec!["Example A".into(), "Example B".into()];
        m.used = 17 * 60000;
        m.enabled = vec![Some(true), Some(page == Page::Games)];
        if page == Page::Games {
            m.auto[1] = true;
        }
        m.row = 1;
        f.draw(&m);
        let mut bytes = b"P6\n640 480\n255\n".to_vec();
        bytes.extend_from_slice(&f.pixels);
        fs::write(format!("target/{name}.ppm"), bytes)?;
    }
    Ok(())
}
#[test]
fn icon_shows_a_face_when_painted_in_one_color() {
    let icon = Frame::new().icon(128);
    let opaque = |x: i32, y: i32| icon[((y * 4 + 2) * 128 + x * 4 + 2) as usize * 4 + 3] == 255;
    // Mane, forehead, cheeks and chin stay solid.
    for (x, y) in [(16, 1), (1, 16), (30, 16), (16, 11), (9, 19), (22, 19)] {
        assert!(opaque(x, y), "{x} {y}");
    }
    // Corners, ears, eyes, nose, mouth and the ring around the face are open.
    for (x, y) in [
        (0, 0),
        (8, 8),
        (23, 8),
        (12, 14),
        (19, 14),
        (16, 18),
        (16, 26),
    ] {
        assert!(!opaque(x, y), "{x} {y}");
    }
}
