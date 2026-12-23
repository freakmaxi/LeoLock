use serde::Deserialize;
use std::{
    fs::File,
    io::{self, Read},
    path::Path,
};

#[derive(Clone, Deserialize)]
pub struct Sample {
    name: String,
    folder: String,
    core: String,
    pub library: Option<String>,
    menu: u8,
    paused: u8,
    saves: Option<u8>,
    netplay: Option<u8>,
    quicksave: Option<u8>,
    updated: Option<i64>,
    pub played: u64,
}

impl Sample {
    pub fn saved(&self) -> bool {
        self.quicksave == Some(1)
    }
    pub fn can_save(&self, t: &crate::collection::Title) -> bool {
        self.matches(t)
            && self.active()
            && self.netplay == Some(0)
            && self.saves == Some(1)
            && matches!(self.quicksave, Some(0 | 1))
    }

    pub fn can_pause(&self, t: &crate::collection::Title) -> bool {
        self.matches(t) && self.active() && self.netplay == Some(0)
    }
    pub fn paused(&self) -> bool {
        self.paused != 0
    }

    fn is_title(&self, t: &crate::collection::Title) -> bool {
        self.name == t.name && self.folder == t.system && self.core == t.core
    }
    pub fn matches(&self, t: &crate::collection::Title) -> bool {
        self.is_title(t) && self.recent()
    }
    // The right game, but paused, in the menu or not publishing at the moment.
    pub fn waiting(&self, t: &crate::collection::Title) -> bool {
        self.is_title(t) && !(self.active() && self.recent())
    }
    pub fn trial_ready(&self, name: &str, saved: bool) -> bool {
        self.name == name
            && self.folder == "gba"
            && self.core == "mgba"
            && self.saves == Some(1)
            && self.netplay == Some(0)
            && self.quicksave == Some(saved.into())
    }
    pub fn recent(&self) -> bool {
        self.updated
            .is_some_and(|t| chrono::Utc::now().timestamp().abs_diff(t) <= 2)
    }

    pub fn status(&self) -> &'static str {
        match (self.menu, self.paused) {
            (0, 0) => "active flags",
            (0, _) => "paused",
            (_, 0) => "menu",
            _ => "menu and paused",
        }
    }
    pub fn active(&self) -> bool {
        self.menu == 0 && self.paused == 0
    }
    pub fn same_game(&self, b: &Self) -> bool {
        self.name == b.name && self.folder == b.folder && self.core == b.core
    }
}

pub fn read(path: &Path) -> io::Result<Sample> {
    let file = File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::other("expected telemetry file"));
    }
    serde_json::from_reader(file.take(65536)).map_err(io::Error::other)
}
