//! In-game calendar. One world tick is one hour.

use crate::content::CalendarBalance;

pub const HOURS_PER_DAY: u64 = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Date {
    pub year: u32,
    pub season: usize,
    /// Day within the season, starting at 1.
    pub day: u32,
    pub hour: u32,
}

pub fn day_of(tick: u64) -> i64 {
    (tick / HOURS_PER_DAY) as i64
}

pub fn days_per_year(cal: &CalendarBalance) -> i64 {
    (cal.days_per_season as usize * cal.seasons.len()) as i64
}

pub fn date(cal: &CalendarBalance, tick: u64) -> Date {
    let day = day_of(tick);
    let per_year = days_per_year(cal);
    let in_year = day % per_year;
    Date {
        year: cal.start_year + (day / per_year) as u32,
        season: (in_year / cal.days_per_season as i64) as usize,
        day: (in_year % cal.days_per_season as i64) as u32 + 1,
        hour: (tick % HOURS_PER_DAY) as u32,
    }
}

pub fn format(cal: &CalendarBalance, tick: u64) -> String {
    let d = date(cal, tick);
    format!(
        "{} {}, year {} {:02}:00",
        cal.seasons[d.season], d.day, d.year, d.hour
    )
}

/// Age in whole years for someone born on `birth_day` (may be negative: before game start).
pub fn age_years(cal: &CalendarBalance, birth_day: i64, today: i64) -> u32 {
    ((today - birth_day).max(0) / days_per_year(cal)) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cal() -> CalendarBalance {
        CalendarBalance {
            days_per_season: 21,
            seasons: vec![
                "Spring".into(),
                "Summer".into(),
                "Autumn".into(),
                "Winter".into(),
            ],
            raid_week_days: 7,
            start_year: 412,
        }
    }

    #[test]
    fn dates_roll_over() {
        let c = cal();
        assert_eq!(
            date(&c, 0),
            Date {
                year: 412,
                season: 0,
                day: 1,
                hour: 0
            }
        );
        assert_eq!(date(&c, 21 * 24 + 5).season, 1);
        assert_eq!(date(&c, 84 * 24).year, 413);
        assert_eq!(age_years(&c, -84 * 20, 0), 20);
    }
}
