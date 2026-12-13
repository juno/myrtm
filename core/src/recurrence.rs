use chrono::{Datelike, Days, Months, NaiveDate, Weekday};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recurrence {
    EveryNDays(u32),
    Weekdays,
    Weekly(Weekday),
    Monthly(u32),
    EveryNWeeks(u32),
}

impl Recurrence {
    pub fn parse(s: &str) -> Option<Recurrence> {
        let s = s.to_lowercase();
        let t: Vec<&str> = s.split_whitespace().collect();
        let n = |x: &str| x.parse::<u32>().ok().filter(|&n| n > 0);
        match t.as_slice() {
            ["every", "day"] => Some(Recurrence::EveryNDays(1)),
            // Intervals are capped so `next_after` can never overflow chrono's date range.
            ["every", k, "days"] => n(k).filter(|&n| n <= 3650).map(Recurrence::EveryNDays),
            ["every", "weekday"] => Some(Recurrence::Weekdays),
            ["every", "week", "on", w] => w.parse().ok().map(Recurrence::Weekly),
            ["every", k, "weeks" | "week"] => n(k).filter(|&n| n <= 520).map(Recurrence::EveryNWeeks),
            ["every", "month", "on", "the", o] => {
                let digits = o.trim_end_matches(char::is_alphabetic);
                let suffix = &o[digits.len()..];
                if !["st", "nd", "rd", "th"].contains(&suffix) {
                    return None;
                }
                n(digits).filter(|&d| d <= 31).map(Recurrence::Monthly)
            }
            _ => None,
        }
    }

    pub fn next_after(&self, due: NaiveDate) -> NaiveDate {
        match *self {
            Recurrence::EveryNDays(n) => due + Days::new(n.into()),
            Recurrence::EveryNWeeks(n) => due + Days::new(7 * u64::from(n)),
            Recurrence::Weekdays => {
                let skip = match due.weekday() {
                    Weekday::Fri => 3,
                    Weekday::Sat => 2,
                    _ => 1,
                };
                due + Days::new(skip)
            }
            Recurrence::Weekly(w) => {
                let ahead = (w.num_days_from_monday() + 6 - due.weekday().num_days_from_monday()) % 7 + 1;
                due + Days::new(ahead.into())
            }
            Recurrence::Monthly(n) => {
                let this = clamped(due.year(), due.month(), n);
                if this > due {
                    this
                } else {
                    let first_next = due.with_day(1).unwrap() + Months::new(1);
                    clamped(first_next.year(), first_next.month(), n)
                }
            }
        }
    }
}

/// `day` of the given month, clamped to the month's last day.
fn clamped(year: i32, month: u32, day: u32) -> NaiveDate {
    (28..=31)
        .rev()
        .find_map(|last| NaiveDate::from_ymd_opt(year, month, last))
        .map(|end| end.with_day(day.min(end.day())).unwrap())
        .unwrap()
}

impl fmt::Display for Recurrence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Recurrence::EveryNDays(1) => write!(f, "every day"),
            Recurrence::EveryNDays(n) => write!(f, "every {n} days"),
            Recurrence::Weekdays => write!(f, "every weekday"),
            Recurrence::Weekly(w) => write!(f, "every week on {}", weekday_name(w)),
            Recurrence::Monthly(n) => {
                let suffix = match (n % 10, n % 100) {
                    (_, 11..=13) => "th",
                    (1, _) => "st",
                    (2, _) => "nd",
                    (3, _) => "rd",
                    _ => "th",
                };
                write!(f, "every month on the {n}{suffix}")
            }
            Recurrence::EveryNWeeks(n) => write!(f, "every {n} weeks"),
        }
    }
}

fn weekday_name(w: Weekday) -> &'static str {
    match w {
        Weekday::Mon => "Monday",
        Weekday::Tue => "Tuesday",
        Weekday::Wed => "Wednesday",
        Weekday::Thu => "Thursday",
        Weekday::Fri => "Friday",
        Weekday::Sat => "Saturday",
        Weekday::Sun => "Sunday",
    }
}

#[cfg(test)]
mod tests {
    use super::Recurrence::*;
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn parses_supported_rules() {
        assert_eq!(Recurrence::parse("every day"), Some(EveryNDays(1)));
        assert_eq!(Recurrence::parse("every 3 days"), Some(EveryNDays(3)));
        assert_eq!(Recurrence::parse("every weekday"), Some(Weekdays));
        assert_eq!(Recurrence::parse("Every Week On monday"), Some(Weekly(Weekday::Mon)));
        assert_eq!(Recurrence::parse("every month on the 1st"), Some(Monthly(1)));
        assert_eq!(Recurrence::parse("every month on the 22nd"), Some(Monthly(22)));
        assert_eq!(Recurrence::parse("every 2 weeks"), Some(EveryNWeeks(2)));
        assert_eq!(Recurrence::parse("every 1 week"), Some(EveryNWeeks(1)));
    }

    #[test]
    fn rejects_unsupported() {
        assert_eq!(Recurrence::parse("every 3650 days"), Some(EveryNDays(3650)));
        assert_eq!(Recurrence::parse("every 520 weeks"), Some(EveryNWeeks(520)));
        for s in [
            "every 2 months", "every month on the 32nd", "every 0 days", "daily", "",
            "every 3651 days", "every 4294967295 days", "every 521 weeks",
        ] {
            assert_eq!(Recurrence::parse(s), None, "{s}");
        }
    }

    #[test]
    fn display_is_canonical() {
        assert_eq!(EveryNDays(1).to_string(), "every day");
        assert_eq!(EveryNDays(3).to_string(), "every 3 days");
        assert_eq!(Weekdays.to_string(), "every weekday");
        assert_eq!(Monthly(23).to_string(), "every month on the 23rd");
        assert_eq!(Weekly(Weekday::Mon).to_string(), "every week on Monday");
        assert_eq!(EveryNWeeks(2).to_string(), "every 2 weeks");
    }

    #[test]
    fn next_after_cases() {
        let c = [
            (EveryNDays(1), d(2026, 12, 1), d(2026, 12, 2)),
            (EveryNDays(3), d(2026, 12, 30), d(2027, 1, 2)),
            (Weekdays, d(2026, 12, 11), d(2026, 12, 14)),
            (Weekdays, d(2026, 12, 12), d(2026, 12, 14)),
            (Weekly(Weekday::Mon), d(2026, 12, 14), d(2026, 12, 21)),
            (Weekly(Weekday::Mon), d(2026, 12, 15), d(2026, 12, 21)),
            (Monthly(15), d(2026, 12, 15), d(2027, 1, 15)),
            (Monthly(15), d(2026, 12, 10), d(2026, 12, 15)),
            (Monthly(31), d(2027, 1, 31), d(2027, 2, 28)),
            (Monthly(31), d(2027, 2, 1), d(2027, 2, 28)),
            (Monthly(31), d(2027, 2, 28), d(2027, 3, 31)),
            (Monthly(31), d(2028, 1, 31), d(2028, 2, 29)),
            (EveryNWeeks(2), d(2026, 12, 14), d(2026, 12, 28)),
        ];
        for (r, due, want) in c {
            assert_eq!(r.next_after(due), want, "{r} from {due}");
        }
    }
}
