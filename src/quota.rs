use chrono::{Datelike, NaiveDate};
use serde::Deserialize;
use std::{collections::BTreeMap, fs, io, path::Path};

#[derive(Clone, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    // ISO weekdays, Monday first. Grants are totals for a local date.
    pub minutes: [u16; 7],
    #[serde(default)]
    pub extra_minutes: BTreeMap<NaiveDate, u16>,
}
impl Default for Policy {
    fn default() -> Self {
        Self {
            minutes: [60; 7],
            extra_minutes: BTreeMap::new(),
        }
    }
}
impl Policy {
    pub fn load(dir: &Path) -> io::Result<Self> {
        let path = dir.join("policy.json");
        if !path.try_exists()? {
            return Ok(Self::default());
        }
        let policy: Self = serde_json::from_slice(&fs::read(path)?)?;
        if policy
            .minutes
            .iter()
            .chain(policy.extra_minutes.values())
            .any(|&v| v > 1440)
        {
            return Err(io::Error::other("minutes must be within 0..=1440"));
        }
        Ok(policy)
    }
    pub fn limit(&self, day: NaiveDate) -> u64 {
        let base = self.minutes[day.weekday().num_days_from_monday() as usize];
        let extra = self.extra_minutes.get(&day).copied().unwrap_or_default();
        u64::from(base.saturating_add(extra).min(1440)) * 60000
    }
    pub fn remaining(&self, day: NaiveDate, used: u64) -> u64 {
        self.limit(day).saturating_sub(used)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn weekdays_reset_and_grants_stay_on_their_date() {
        let mon = NaiveDate::from_ymd_opt(2026, 12, 21).expect("Monday");
        let tue = mon.succ_opt().expect("Tuesday");
        let mut policy = Policy::default();
        assert_eq!(policy.remaining(mon, 0), 3600000);
        policy.minutes = [0, 2, 3, 4, 5, 6, 7];
        assert_eq!(policy.remaining(mon, 0), 0);
        policy.extra_minutes.insert(mon, 1);
        assert_eq!(policy.remaining(mon, 59000), 1000);
        assert_eq!(policy.remaining(mon, 61000), 0);
        for i in 1..7 {
            let day = mon + chrono::Duration::days(i);
            assert_eq!(policy.remaining(day, 0), (i as u64 + 1) * 60000);
        }
        assert_eq!(policy.remaining(tue, 30000), 90000);
    }
    #[test]
    fn shared_usage_survives_restart_and_calendar_rollback() -> io::Result<()> {
        use crate::storage::Ledger;
        let dir = std::env::temp_dir().join(format!("quota-{}", std::process::id()));
        fs::create_dir(&dir)?;
        let day = NaiveDate::from_ymd_opt(2026, 12, 23).expect("day");
        let mut ledger = Ledger::load(&dir)?;
        ledger.milliseconds.insert(day, 120000);
        ledger.save(&dir)?;
        let mut ledger = Ledger::load(&dir)?;
        *ledger.milliseconds.entry(day).or_default() += 60000;
        ledger.save(&dir)?;
        let policy: Policy = serde_json::from_str(r#"{"minutes":[3,3,3,3,3,3,3]}"#)?;
        let ledger = Ledger::load(&dir)?;
        assert_eq!(policy.remaining(day.succ_opt().expect("next"), 0), 180000);
        assert_eq!(policy.remaining(day, ledger.milliseconds[&day]), 0);
        fs::write(dir.join("policy.json"), r#"{"minutes":[3,3,3,3,3,3,1441]}"#)?;
        assert!(Policy::load(&dir).is_err());
        fs::remove_dir_all(dir)
    }
}
