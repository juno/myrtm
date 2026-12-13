use crate::store::{ListFile, TaskRef};
use chrono::NaiveDate;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum View {
    List(String),
    Today,
    Postponed,
}

/// Undone tasks for a view, sorted by priority, then due (none last), then title.
pub fn tasks_for<'a>(view: &View, lists: &'a [ListFile], today: NaiveDate) -> Vec<&'a TaskRef> {
    let mut v: Vec<&TaskRef> = lists
        .iter()
        .flat_map(|l| &l.tasks)
        .filter(|r| !r.task.done)
        .filter(|r| match view {
            View::List(name) => &r.list == name,
            View::Today => r.task.due.is_some_and(|d| d <= today),
            View::Postponed => r.task.postponed >= 10,
        })
        .collect();
    v.sort_by(|a, b| {
        let key = |r: &TaskRef| (r.task.priority, r.task.due.is_none(), r.task.due, r.task.title.clone());
        key(a).cmp(&key(b))
    });
    v
}

pub fn count_for(view: &View, lists: &[ListFile], today: NaiveDate) -> usize {
    tasks_for(view, lists, today).len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::task::{Priority, Task};

    fn d(m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, m, d).unwrap()
    }

    fn t(title: &str, priority: Priority, due: Option<NaiveDate>) -> Task {
        Task {
            done: false,
            title: title.into(),
            priority,
            due,
            recurrence: None,
            tags: vec![],
            postponed: 0,
            completed: None,
            list: None,
        }
    }

    fn list(name: &str, tasks: Vec<Task>) -> ListFile {
        ListFile {
            name: name.into(),
            tasks: tasks
                .into_iter()
                .map(|task| TaskRef { list: name.into(), line: task.to_line(), task })
                .collect(),
        }
    }

    fn titles(v: &[&TaskRef]) -> Vec<String> {
        v.iter().map(|r| r.task.title.clone()).collect()
    }

    #[test]
    fn today_includes_due_today_and_overdue_across_lists() {
        let mut done = t("done", Priority::None, Some(d(12, 13)));
        done.done = true;
        let lists = vec![
            list("A", vec![
                t("today", Priority::None, Some(d(12, 13))),
                t("tomorrow", Priority::None, Some(d(12, 14))),
                t("nodue", Priority::None, None),
                done,
            ]),
            list("B", vec![t("overdue", Priority::None, Some(d(12, 1)))]),
        ];
        let got = tasks_for(&View::Today, &lists, d(12, 13));
        assert_eq!(titles(&got), vec!["overdue", "today"]);
        assert_eq!(count_for(&View::Today, &lists, d(12, 13)), 2);
    }

    #[test]
    fn postponed_view_threshold_is_ten() {
        let mut nine = t("nine", Priority::None, None);
        nine.postponed = 9;
        let mut ten = t("ten", Priority::None, None);
        ten.postponed = 10;
        let mut done = t("done", Priority::None, None);
        done.postponed = 12;
        done.done = true;
        let lists = vec![list("A", vec![nine, ten, done])];
        assert_eq!(titles(&tasks_for(&View::Postponed, &lists, d(12, 13))), vec!["ten"]);
    }

    #[test]
    fn list_view_shows_only_that_list() {
        let mut done = t("done", Priority::None, None);
        done.done = true;
        let lists = vec![
            list("A", vec![t("a1", Priority::None, None), done]),
            list("B", vec![t("b1", Priority::None, None)]),
        ];
        let got = tasks_for(&View::List("A".into()), &lists, d(12, 13));
        assert_eq!(titles(&got), vec!["a1"]);
        assert_eq!(count_for(&View::List("B".into()), &lists, d(12, 13)), 1);
    }

    #[test]
    fn sort_order() {
        let lists = vec![list("A", vec![
            t("b", Priority::None, None),
            t("a", Priority::P2, Some(d(12, 20))),
            t("z", Priority::P1, None),
            t("c", Priority::P2, Some(d(12, 10))),
            t("b", Priority::P2, Some(d(12, 10))),
        ])];
        let got = tasks_for(&View::List("A".into()), &lists, d(12, 13));
        let order: Vec<_> = got.iter().map(|r| (r.task.title.as_str(), r.task.priority)).collect();
        assert_eq!(
            order,
            vec![
                ("z", Priority::P1),
                ("b", Priority::P2),
                ("c", Priority::P2),
                ("a", Priority::P2),
                ("b", Priority::None),
            ]
        );
    }
}
