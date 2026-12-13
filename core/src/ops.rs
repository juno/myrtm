use crate::task::Task;
use chrono::{Days, NaiveDate};

/// Push the due date back one day (or to tomorrow if there is none) and bump the counter.
pub fn postpone(task: &Task, today: NaiveDate) -> Task {
    Task {
        due: Some(task.due.unwrap_or(today) + Days::new(1)),
        postponed: task.postponed + 1,
        ..task.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::task::Priority;

    fn d(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    fn task(title: &str) -> Task {
        Task {
            done: false,
            title: title.into(),
            priority: Priority::None,
            due: None,
            recurrence: None,
            tags: vec![],
            postponed: 0,
            completed: None,
            list: None,
        }
    }

    #[test]
    fn postpone_overdue_adds_one_day_to_due() {
        let t = Task { due: Some(d(2026, 12, 8)), postponed: 4, ..task("a") };
        let p = postpone(&t, d(2026, 12, 13));
        assert_eq!((p.due, p.postponed), (Some(d(2026, 12, 9)), 5));
    }

    #[test]
    fn postpone_without_due_sets_tomorrow() {
        let p = postpone(&task("a"), d(2026, 12, 13));
        assert_eq!((p.due, p.postponed), (Some(d(2026, 12, 14)), 1));
    }
}
