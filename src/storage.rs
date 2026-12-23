use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Write},
    path::Path,
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ledger {
    version: u8,
    pub milliseconds: BTreeMap<NaiveDate, u64>,
}
impl Ledger {
    pub fn load(dir: &Path) -> io::Result<Self> {
        let path = dir.join("usage.json");
        if !path.try_exists()? {
            return Ok(Self {
                version: 1,
                milliseconds: BTreeMap::new(),
            });
        }
        let ledger: Self = serde_json::from_slice(&fs::read(path)?)?;
        if ledger.version != 1 {
            return Err(io::Error::other("unsupported ledger version"));
        }
        Ok(ledger)
    }
    pub fn save(&self, dir: &Path) -> io::Result<()> {
        let (path, mut file) = temporary(dir, "usage")?;
        file.write_all(&serde_json::to_vec(self)?)?;
        file.sync_all()?;
        fs::rename(path, dir.join("usage.json"))?;
        File::open(dir)?.sync_all()
    }
}

pub fn temporary(dir: &Path, name: &str) -> io::Result<(std::path::PathBuf, File)> {
    for suffix in 0..64 {
        let path = dir.join(format!(".{name}.{}.{suffix}.tmp", std::process::id()));
        match File::create_new(&path) {
            Ok(file) => return Ok((path, file)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::other("too many pending writes"))
}
#[test]
fn stale_checkpoint_is_never_reused() -> io::Result<()> {
    let dir = std::env::temp_dir().join(format!("stale-ledger-{}", std::process::id()));
    fs::create_dir(&dir)?;
    let (old, mut f) = temporary(&dir, "usage")?;
    f.write_all(b"old")?;
    Ledger::load(&dir)?.save(&dir)?;
    assert_eq!(fs::read(old)?, b"old");
    assert!(dir.join("usage.json").is_file());
    fs::remove_dir_all(dir)
}
