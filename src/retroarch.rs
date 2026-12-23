use chrono::NaiveDate;
use std::{io, net::UdpSocket, time::Duration};
fn socket() -> io::Result<UdpSocket> {
    let s = UdpSocket::bind("127.0.0.1:0")?;
    s.connect("127.0.0.1:55355")?;
    s.set_read_timeout(Some(Duration::from_millis(100)))?;
    Ok(s)
}
fn matches_playing(reply: &str, name: &str) -> bool {
    let Some((system, title)) = reply
        .trim_end()
        .strip_prefix("GET_STATUS PLAYING ")
        .and_then(|v| v.split_once(','))
    else {
        return false;
    };
    !system.is_empty()
        && (title == name
            || title
                .strip_prefix(name)
                .and_then(|s| s.strip_prefix(",crc32="))
                .is_some_and(|crc| {
                    // RetroArch prints the CRC without leading zeros.
                    (1..=8).contains(&crc.len()) && crc.bytes().all(|c| c.is_ascii_hexdigit())
                }))
}
pub fn playing(name: &str) -> io::Result<bool> {
    let s = socket()?;
    s.send(b"GET_STATUS\n")?;
    let mut buf = [0; 1024];
    let n = s.recv(&mut buf)?;
    Ok(matches_playing(
        std::str::from_utf8(&buf[..n]).unwrap_or_default(),
        name,
    ))
}
pub fn message(minutes: u8) {
    let msg = match minutes {
        5 => "5 minutes left",
        1 => "1 minute left",
        _ => "Time for a break.",
    };
    if let Err(e) = socket().and_then(|s| s.send(format!("SHOW_MSG LeoLock - {msg}\n").as_bytes()))
    {
        eprintln!("OSD: {e}")
    }
}
#[derive(Default)]
pub struct Clock(Option<(NaiveDate, Duration)>);
impl Clock {
    pub fn tick(&mut self, active: bool, day: NaiveDate, now: Duration) -> u64 {
        let old = self.0.take();
        if !active {
            return 0;
        }
        self.0 = Some((day, now));
        old.filter(|(d, _)| *d == day)
            .map(|(_, t)| now.saturating_sub(t).as_millis() as u64)
            .filter(|ms| *ms <= 4000)
            .unwrap_or_default()
    }
}
#[test]
fn exact_title_and_pause() {
    assert!(matches_playing("GET_STATUS PLAYING mGBA,A, B\n", "A, B"));
    assert!(!matches_playing("GET_STATUS PLAYING mGBA,A, B", "A"));
    assert!(!matches_playing("GET_STATUS PAUSED mGBA,A", "A"));
    for (crc, valid) in [
        ("1a2b3c4d", true),
        ("a2b3c4d", true),
        ("0", true),
        ("", false),
        ("1a2b3c4d5", false),
        ("xyz", false),
    ] {
        let reply = format!("GET_STATUS PLAYING mgba,A,crc32={crc}\n");
        assert_eq!(matches_playing(&reply, "A"), valid, "{crc}");
    }
    let mut c = Clock::default();
    let d = NaiveDate::MIN;
    assert_eq!(
        [0, 1, 2, 3, 10, 11].map(|t| c.tick(t != 2, d, Duration::from_secs(t))),
        [0, 1000, 0, 0, 0, 1000]
    );
}
