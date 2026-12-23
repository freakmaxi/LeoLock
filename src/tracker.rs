use crate::pickles::Sample;
use chrono::NaiveDate;
use std::time::Duration;

// One uninterrupted stretch of play. Credit follows its totals, because
// rounding every poll on its own loses time when polls drift.
struct Stretch {
    last: Sample,
    day: NaiveDate,
    changed: Duration,
    first: u64,
    start: Duration,
    credited: u64,
}

#[derive(Default)]
pub struct Tracker {
    stretch: Option<Stretch>,
}

impl Tracker {
    pub fn observe(&mut self, sample: Option<Sample>, day: NaiveDate, now: Duration) -> u64 {
        let Some(current) = sample.filter(Sample::active) else {
            self.stretch = None;
            return 0;
        };
        if let Some(s) = &mut self.stretch
            && s.day == day
            && current.same_game(&s.last)
            && now.saturating_sub(s.changed) <= Duration::from_secs(4)
        {
            // Repeated reads of the same publication add nothing.
            if current.played == s.last.played {
                return 0;
            }
            if current.played > s.last.played && current.played - s.last.played <= 4 {
                let elapsed = now.saturating_sub(s.start).as_millis() as u64;
                let total = ((current.played - s.first) * 1000).min(elapsed);
                let credit = total.saturating_sub(s.credited);
                s.credited += credit;
                s.changed = now;
                s.last = current;
                return credit;
            }
        }
        self.stretch = Some(Stretch {
            first: current.played,
            last: current,
            day,
            changed: now,
            start: now,
            credited: 0,
        });
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn observe(t: &mut Tracker, sec: u64, played: u64, menu: u8, paused: u8, day: u32) -> u64 {
        let sample=serde_json::from_value(serde_json::json!({"name":"A","folder":"B","core":"C","menu":menu,"paused":paused,"played":played})).expect("fixture");
        t.observe(
            Some(sample),
            NaiveDate::from_ymd_opt(2026, 1, day).expect("date"),
            Duration::from_secs(sec),
        )
    }
    #[test]
    fn ignores_idle_pause_menu_and_restart() {
        let mut t = Tracker::default();
        for (i, (played, m, p, expected)) in [
            (20, 0, 0, 0),
            (21, 0, 0, 1000),
            (21, 0, 0, 0),
            (23, 0, 0, 2000),
            (24, 1, 0, 0),
            (25, 0, 0, 0),
            (26, 0, 1, 0),
            (27, 0, 0, 0),
            (0, 0, 0, 0),
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(observe(&mut t, i as u64, played, m, p, 1), expected);
        }
    }
    #[test]
    fn bounds_jumps_gaps_midnight_and_rollback() {
        let mut t = Tracker::default();
        for (s, p, d, want) in [
            (0, 0, 1, 0),
            (1, 3, 1, 1000),
            (2, 999, 1, 0),
            (10, 1000, 1, 0),
            (11, 1001, 2, 0),
            (12, 1002, 1, 0),
            (13, 1003, 1, 1000),
        ] {
            assert_eq!(observe(&mut t, s, p, 0, 0, d), want);
        }
    }
    #[test]
    fn slow_polling_does_not_lose_time() {
        for period in [1005, 1010, 1020, 1050, 1900] {
            let mut t = Tracker::default();
            let mut total = 0;
            for now in (0..3_600_000u64).step_by(period) {
                let sample = serde_json::from_value(serde_json::json!({"name":"A","folder":"B","core":"C","menu":0,"paused":0,"played":now / 1000})).expect("fixture");
                total += t.observe(
                    Some(sample),
                    NaiveDate::from_ymd_opt(2026, 1, 1).expect("date"),
                    Duration::from_millis(now),
                );
            }
            assert!(
                (3_597_000..=3_600_000).contains(&total),
                "{period}: {total}"
            );
        }
    }
}
