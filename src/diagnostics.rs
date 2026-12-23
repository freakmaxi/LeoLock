use chrono::Local;
use serde_json::json;
use std::{
    fs::{self, File},
    io::{self, Write},
    path::Path,
};

pub struct Diagnostics {
    log: File,
    previous: (&'static str, &'static str, bool),
    last: u64,
}

fn foreground() -> &'static str {
    match fs::read_to_string("/opt/muos/config/system/foreground_process")
        .unwrap_or_default()
        .trim()
    {
        "muxretro" => "muxretro",
        "retroarch" => "retroarch",
        "" => "unknown",
        _ => "other",
    }
}

fn metrics() -> serde_json::Value {
    let status = fs::read_to_string("/proc/self/status").unwrap_or_default();
    let io = fs::read_to_string("/proc/self/io").unwrap_or_default();
    let field = |s: &str, key: &str| {
        s.lines()
            .find_map(|line| line.strip_prefix(key))?
            .split_whitespace()
            .next()?
            .parse::<u64>()
            .ok()
    };
    let runtime = fs::read_to_string("/proc/self/schedstat")
        .ok()
        .and_then(|s| s.split_whitespace().next()?.parse::<u64>().ok());
    json!({"rss_kib":field(&status,"VmRSS:"),"cpu_ns":runtime,"write_bytes":field(&io,"write_bytes:"),"write_calls":field(&io,"syscw:")})
}

impl Diagnostics {
    pub fn open(dir: &Path) -> io::Result<Self> {
        let log = File::options()
            .create(true)
            .append(true)
            .open(dir.join("sessions.log"))?;
        let env = json!({"start":Local::now().to_rfc3339(),"version":env!("CARGO_PKG_VERSION"),"arch":std::env::consts::ARCH,"os":std::env::consts::OS,"kernel":fs::read_to_string("/proc/sys/kernel/osrelease").ok()});
        fs::write(dir.join("environment.json"), env.to_string())?;
        eprintln!("diagnostic started {env}");
        Ok(Self {
            log,
            previous: ("", "", false),
            last: 0,
        })
    }
    pub fn record(
        &mut self,
        sec: u64,
        status: &'static str,
        played: Option<u64>,
        credited: u64,
        saved: bool,
    ) -> io::Result<()> {
        let host = foreground();
        let wake = Path::new("/run/muos/recent_wake").exists();
        let state = (status, host, wake);
        if state != self.previous || sec - self.last >= 30 || saved {
            let row = json!({"time":Local::now().to_rfc3339(),"elapsed_s":sec,"status":status,"host_hint":host,"recent_wake":wake,"played_s":played,"run_ms":credited,"checkpoint":saved,"worker":metrics()});
            writeln!(self.log, "{row}")?;
            self.previous = state;
            self.last = sec;
        }
        Ok(())
    }
}
