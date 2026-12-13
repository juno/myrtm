use chrono::{NaiveDate, Weekday};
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
    pub fn parse(_s: &str) -> Option<Recurrence> {
        None
    }

    pub fn next_after(&self, due: NaiveDate) -> NaiveDate {
        due
    }
}

impl fmt::Display for Recurrence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "")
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
        for s in ["every 2 months", "every month on the 32nd", "every 0 days", "daily", ""] {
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
