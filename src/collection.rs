use std::{io, path::Path};

// Single quotes in a name must not end the quoted text in the route script.
#[cfg(feature = "panel")]
fn quote(text: &str) -> String {
    text.replace('\'', r"'\''")
}

#[derive(Debug, Clone)]
pub struct Title {
    pub name: String,
    pub system: String,
    pub core: &'static str,
    pub rom: String,
}
impl Title {
    pub fn parse(path: &Path) -> Option<Self> {
        let system = path.parent()?.file_name()?.to_str()?;
        let file = path.file_name()?.to_str()?;
        let name = path.file_stem()?.to_str()?;
        if file.starts_with('.')
            || name.to_ascii_lowercase().starts_with("leolock")
            || name.len() > 200
            || !file
                .chars()
                .all(|c| c.is_alphanumeric() || " -_.,()[]!&+'#~%".contains(c))
        {
            return None;
        }
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        let core = match (system, ext.as_str()) {
            ("gba", "gba" | "zip") => "mgba",
            ("gb", "gb" | "zip") | ("gbc", "gbc" | "zip") => "gambatte",
            ("snes", "sfc" | "smc" | "zip") => "snes9x",
            _ => return None,
        };
        if matches!(
            name.to_lowercase().as_str(),
            "gb" | "gbc"
                | "gba"
                | "snes"
                | "mgba"
                | "snes9x"
                | "gambatte"
                | "mu-mgba"
                | "mu-gambatte"
                | "mu-snes9x"
        ) {
            return None;
        }
        Some(Self {
            name: name.into(),
            system: system.into(),
            core,
            rom: format!("/mnt/mmc/ROMS/{system}/{file}"),
        })
    }
    pub fn launch(args: Vec<String>) -> io::Result<(Self, bool)> {
        if let [host, name, core, rom] = args.as_slice()
            && matches!(host.as_str(), "lr" | "mu")
            && let Some(title) = Self::parse(Path::new(rom))
            && title.name == *name
            && title.rom == *rom
            && *core == format!("{}_libretro.so", title.core)
        {
            return Ok((title, host == "lr"));
        }
        Err(io::Error::other("unexpected library assignment"))
    }
    #[cfg(feature = "panel")]
    fn script(&self) -> String {
        include_str!("../packaging/family/library.sh")
            .replace("@ROM@", &quote(&self.rom))
            .replace("@NAME@", &quote(&self.name))
            .replace("@SYSTEM@", &self.system)
            .replace("@CORE@", self.core)
    }
    #[cfg(feature = "panel")]
    pub fn hook(&self, change: Option<bool>) -> io::Result<bool> {
        use crate::native;
        let root = Path::new(native::OVERRIDES);
        let file = format!("{}.sh", self.name);
        let script = self.script();
        if let Some(enable) = change {
            if enable
                && (!Path::new(&self.rom).is_file()
                    || Path::new("data/DISABLE").try_exists()?
                    || !std::fs::canonicalize("leolock")?.eq(&std::fs::canonicalize(
                        "/run/muos/storage/application/LeoLock/leolock",
                    )?))
            {
                return Err(io::Error::other("check mount and DISABLE"));
            }
            native::set_hook(root, &file, script.as_bytes(), enable)?;
        }
        native::check_owned(&root.join(file), script.as_bytes())
    }
}
#[cfg(feature = "panel")]
#[derive(Default)]
pub struct Catalog {
    pub titles: Vec<Title>,
    // Games in the supported folders that cannot get a route.
    pub skipped: Vec<String>,
}
// Files that sit next to a game with the same name but are not games.
#[cfg(feature = "panel")]
fn companion(path: &Path) -> bool {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let ext = ext.to_ascii_lowercase();
    ext.starts_with("state")
        || [
            "sav", "srm", "rtc", "txt", "nfo", "pdf", "png", "jpg", "jpeg", "bmp", "cfg", "ini",
            "opt", "cht", "ips", "bps", "ups", "xml", "bak",
        ]
        .contains(&ext.as_str())
}
#[cfg(feature = "panel")]
fn is_game(path: &Path) -> bool {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let folder = path.parent().and_then(|p| p.file_name()?.to_str());
    matches!(folder, Some("gb" | "gbc" | "gba" | "snes"))
        && ["gb", "gbc", "gba", "sfc", "smc", "zip"].contains(&ext.to_ascii_lowercase().as_str())
}
#[cfg(feature = "panel")]
pub fn scan(root: &Path) -> io::Result<Catalog> {
    use std::{collections::BTreeMap, fs};
    // muOS overrides are global by name, so a shared name cannot be routed.
    let mut names: BTreeMap<String, (usize, Option<Title>, Option<String>)> = BTreeMap::new();
    for dir in fs::read_dir(root)? {
        let dir = dir?;
        if !dir.file_type()?.is_dir() {
            continue;
        }
        for entry in fs::read_dir(dir.path())? {
            let entry = entry?;
            let path = entry.path();
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let file = entry.file_type()?.is_file();
            if stem.starts_with('.') || (file && companion(&path)) {
                continue;
            }
            let (count, title, game) = names.entry(stem.to_lowercase()).or_default();
            *count += 1;
            if file {
                *title = Title::parse(&path);
                if is_game(&path) && !stem.to_ascii_lowercase().starts_with("leolock") {
                    *game = Some(stem.into());
                }
            }
        }
    }
    let mut catalog = Catalog::default();
    for (count, title, game) in names.into_values() {
        match title {
            Some(title) if count == 1 => catalog.titles.push(title),
            _ => catalog.skipped.extend(game),
        }
    }
    Ok(catalog)
}
// Recover installed entries even after the ROM has moved. Exact bytes only.
#[cfg(feature = "panel")]
pub fn recover(root: &Path, titles: &mut Vec<Title>) -> io::Result<()> {
    use std::fs;
    if !root.try_exists()? {
        return Ok(());
    }
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() || entry.metadata()?.len() > 4096 {
            continue;
        }
        let Ok(body) = fs::read_to_string(entry.path()) else {
            continue;
        };
        if let Some(path) = body
            .lines()
            .nth(3)
            .and_then(|line| line.split_once(r#"[ "$3" = '"#))
            .and_then(|(_, rest)| rest.split_once(r#"' ] && [ "$1" = '"#))
            .map(|(path, _)| path.replace(r"'\''", "'"))
            && let Some(title) = Title::parse(Path::new(&path))
            && entry.file_name().to_str() == Some(&format!("{}.sh", title.name))
            && title.script() == body
        {
            titles.retain(|t| t.name != title.name);
            titles.push(title);
        }
    }
    titles.sort_by_key(|t| t.name.to_lowercase());
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_unexpected_paths_and_commands() {
        for f in [
            "gba/LeoLockFamily.gba",
            "gba/$(run).zip",
            "gb/x.sh",
            "gba/mu-mgba.zip",
        ] {
            assert!(Title::parse(Path::new(f)).is_none())
        }
        assert!(
            Title::launch(vec![
                "mu".into(),
                "X".into(),
                "mgba_libretro.so".into(),
                "/tmp/gba/X.zip".into()
            ])
            .is_err()
        );
    }
    #[cfg(feature = "panel")]
    #[test]
    fn excludes_duplicates_and_trials() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("library-{}", std::process::id()));
        std::fs::create_dir(&root)?;
        for d in ["gba", "gb"] {
            std::fs::create_dir(root.join(d))?;
            std::fs::write(root.join(d).join("A.zip"), [])?;
        }
        for f in ["LeoLockNative.gba", "B & C.zip"] {
            std::fs::write(root.join("gba").join(f), [])?;
        }
        let Catalog { titles, skipped } = scan(&root)?;
        assert_eq!(titles.len(), 1);
        assert_eq!(skipped, ["A"]);
        assert!(titles[0].script().contains("'/mnt/mmc/ROMS/gba/B & C.zip'"));
        let hook = root.join("B & C.sh");
        std::fs::write(&hook, titles[0].script())?;
        let mut found = vec![];
        recover(&root, &mut found)?;
        assert_eq!(found.len(), 1);
        std::fs::write(&hook, format!("{}# modified", titles[0].script()))?;
        found.clear();
        recover(&root, &mut found)?;
        assert!(found.is_empty());
        std::fs::remove_dir_all(root)
    }
    #[cfg(feature = "panel")]
    #[test]
    fn lists_punctuated_names_and_reports_games_it_cannot_limit() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("library-names-{}", std::process::id()));
        std::fs::create_dir_all(root.join("gb"))?;
        for f in [
            "Kirby's Dream Land.gb",
            "Zelda.gb",
            "Zelda.sav",
            "Zelda.state1",
            "Pokemon #1.gb",
            "Cash $.gb",
            "Two.gb",
            "Two.zip",
            "._Zelda.gb",
            "notes.txt",
        ] {
            std::fs::write(root.join("gb").join(f), [])?;
        }
        let Catalog { titles, skipped } = scan(&root)?;
        let names: Vec<_> = titles.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["Kirby's Dream Land", "Pokemon #1", "Zelda"]);
        assert_eq!(skipped, ["Cash $", "Two"]);
        std::fs::remove_dir_all(root)
    }
    #[cfg(feature = "panel")]
    #[test]
    fn quoted_names_route_only_their_own_game() -> io::Result<()> {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(format!("library-quote-{}", std::process::id()));
        std::fs::create_dir_all(root.join("gb"))?;
        let title = Title::parse(Path::new("gb/Kirby's ' ; echo no '.gb"));
        assert!(title.is_none());
        let title = Title::parse(Path::new("gb/Kirby's Dream Land.gb")).expect("title");
        let hook = root.join("Kirby's Dream Land.sh");
        std::fs::write(&hook, title.script())?;
        let mut found = vec![];
        recover(&root, &mut found)?;
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].rom, title.rom);

        // Without a worker the route falls back to the stock launcher.
        std::fs::write(
            root.join("gb/Kirby's Dream Land.cfg"),
            "Kirby's Dream Land\ngambatte_libretro.so\nGB\nGB\n0\nmu-gambatte\n",
        )?;
        let stock = root.join("mu-general.sh");
        std::fs::write(&stock, "#!/bin/sh\nprintf '%s' \"$3\"\n")?;
        std::fs::set_permissions(&stock, std::fs::Permissions::from_mode(0o755))?;
        let route = title
            .script()
            .replace("/run/muos/storage/application/LeoLock", ".")
            .replace("/opt/muos/share/info/content", ".")
            .replace("/opt/muos/script/launch", ".");
        for (rom, allowed) in [(title.rom.as_str(), true), ("/mnt/mmc/ROMS/gb/X.gb", false)] {
            let out = std::process::Command::new("sh")
                .current_dir(&root)
                .args(["-c", &route, "route", &title.name])
                .args(["gambatte_libretro.so", rom])
                .output()?;
            assert_eq!(out.status.success(), allowed);
            assert_eq!(out.stdout, if allowed { rom.as_bytes() } else { b"" });
        }
        std::fs::remove_dir_all(root)
    }
}
