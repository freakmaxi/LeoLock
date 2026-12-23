use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{self, Read},
    path::Path,
};

#[derive(Serialize, Deserialize)]
struct Credential {
    hash: String,
    attempts: u8,
    until: i64,
}

const DELAY: i64 = 30;

fn load(dir: &Path, now: i64) -> io::Result<Credential> {
    let mut cred: Credential = serde_json::from_slice(&fs::read(dir.join("pin.json"))?)?;
    // A clock that moved back would stretch the delay for years. Restart it.
    if cred.until.saturating_sub(now) > DELAY {
        cred.until = now + DELAY;
        super::store(dir, "pin.json", &cred)?;
    }
    Ok(cred)
}
pub fn wait(dir: &Path, now: i64) -> io::Result<i64> {
    if !dir.join("pin.json").try_exists()? {
        return Ok(0);
    }
    Ok(load(dir, now)?.until.saturating_sub(now).max(0))
}

pub fn set(dir: &Path, pin: &[u8; 4]) -> io::Result<()> {
    let mut salt = [0u8; 16];
    File::open("/dev/urandom")?.read_exact(&mut salt)?;
    let salt = SaltString::encode_b64(&salt).map_err(|_| io::Error::other("salt failure"))?;
    let hash = Argon2::default()
        .hash_password(pin, &salt)
        .map_err(|_| io::Error::other("PIN hash failure"))?
        .to_string();
    super::store(
        dir,
        "pin.json",
        &Credential {
            hash,
            attempts: 0,
            until: 0,
        },
    )
}

pub fn verify(dir: &Path, pin: &[u8; 4], now: i64) -> io::Result<bool> {
    let mut cred = load(dir, now)?;
    if now < cred.until {
        return Ok(false);
    }
    let encoded =
        PasswordHash::new(&cred.hash).map_err(|_| io::Error::other("invalid credential"))?;
    let ok = Argon2::default().verify_password(pin, &encoded).is_ok();
    if ok {
        cred.attempts = 0;
        cred.until = 0;
    } else {
        cred.attempts = cred.attempts.saturating_add(1);
        if cred.attempts >= 3 {
            cred.until = now + DELAY;
            cred.attempts = 0;
        }
    }
    super::store(dir, "pin.json", &cred)?;
    Ok(ok)
}

#[test]
fn rejects_wrong_pin_and_enforces_delay_across_reopens() -> io::Result<()> {
    let dir = std::env::temp_dir().join(format!("pin-{}", std::process::id()));
    fs::create_dir(&dir)?;
    set(&dir, &[1, 2, 3, 4])?;
    for _ in 0..3 {
        assert!(!verify(&dir, &[0; 4], 100)?)
    }
    assert_eq!(wait(&dir, 110)?, 20);
    assert!(!verify(&dir, &[1, 2, 3, 4], 110)?);
    assert!(verify(&dir, &[1, 2, 3, 4], 130)?);
    fs::remove_dir_all(dir)
}
#[test]
fn clock_rollback_restarts_the_delay_instead_of_locking_out() -> io::Result<()> {
    let dir = std::env::temp_dir().join(format!("pin-clock-{}", std::process::id()));
    fs::create_dir(&dir)?;
    set(&dir, &[1, 2, 3, 4])?;
    for _ in 0..3 {
        assert!(!verify(&dir, &[0; 4], 1_798_000_000)?);
    }
    let reset = 1_577_836_800;
    assert_eq!(wait(&dir, reset)?, 30);
    assert_eq!(wait(&dir, reset + 10)?, 20);
    assert!(!verify(&dir, &[1, 2, 3, 4], reset + 29)?);
    assert!(verify(&dir, &[1, 2, 3, 4], reset + 30)?);
    fs::remove_dir_all(dir)
}
