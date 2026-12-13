use crate::task::Task;
use chrono::NaiveDate;
use std::path::PathBuf;

pub struct Store {
    #[allow(dead_code)]
    root: PathBuf,
}

pub struct TaskRef {
    pub list: String,
    pub line: String,
    pub task: Task,
}

pub struct ListFile {
    pub name: String,
    pub tasks: Vec<TaskRef>,
}

pub struct SweepReport {
    pub moved: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug)]
pub enum StoreError {
    Io(std::io::Error),
    Conflict,
    NoSuchList(String),
}

impl From<std::io::Error> for StoreError {
    fn from(e: std::io::Error) -> Self {
        StoreError::Io(e)
    }
}

impl Store {
    pub fn open(root: impl Into<PathBuf>) -> Result<Store, StoreError> {
        let root = root.into();
        std::fs::create_dir_all(root.join("lists"))?;
        std::fs::create_dir_all(root.join("done"))?;
        Ok(Store { root })
    }
    pub fn load(&self) -> Result<Vec<ListFile>, StoreError> {
        Ok(vec![])
    }
    pub fn add(&self, _list: &str, _task: &Task) -> Result<(), StoreError> {
        Ok(())
    }
    pub fn replace(&self, _r: &TaskRef, _new: Option<&Task>) -> Result<(), StoreError> {
        Ok(())
    }
    pub fn move_to(&self, _r: &TaskRef, _to_list: &str) -> Result<(), StoreError> {
        Ok(())
    }
    pub fn sweep(&self, _today: NaiveDate) -> Result<SweepReport, StoreError> {
        Ok(SweepReport { moved: 0, warnings: vec![] })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn d(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    fn setup() -> (TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        (dir, store)
    }

    fn put(dir: &TempDir, rel: &str, content: &str) {
        fs::write(dir.path().join(rel), content).unwrap();
    }

    fn get(dir: &TempDir, rel: &str) -> String {
        fs::read_to_string(dir.path().join(rel)).unwrap_or_default()
    }

    fn find(store: &Store, list: &str, line: &str) -> TaskRef {
        store
            .load()
            .unwrap()
            .into_iter()
            .filter(|l| l.name == list)
            .flat_map(|l| l.tasks)
            .find(|t| t.line == line)
            .unwrap()
    }

    #[test]
    fn open_creates_layout() {
        let (dir, _store) = setup();
        assert!(dir.path().join("lists/Inbox.md").is_file());
        assert!(dir.path().join("done").is_dir());
        assert!(!get(&dir, "AGENTS.md").is_empty());
        put(&dir, "AGENTS.md", "custom");
        Store::open(dir.path()).unwrap();
        assert_eq!(get(&dir, "AGENTS.md"), "custom");
    }

    #[test]
    fn load_orders_inbox_first_and_reads_japanese_names() {
        let (dir, store) = setup();
        put(&dir, "lists/税金.md", "- [ ] a");
        put(&dir, "lists/Work.md", "- [ ] b");
        let names: Vec<String> = store.load().unwrap().into_iter().map(|l| l.name).collect();
        assert_eq!(names, ["Inbox", "Work", "税金"]);
    }

    #[test]
    fn replace_keeps_other_lines() {
        let (dir, store) = setup();
        put(&dir, "lists/Work.md", "# メモ\n\n- [ ] a\nふつうの文\n- [ ] b");
        let r = find(&store, "Work", "- [ ] a");
        let mut new = r.task.clone();
        new.title = "a2".into();
        store.replace(&r, Some(&new)).unwrap();
        assert_eq!(get(&dir, "lists/Work.md"), "# メモ\n\n- [ ] a2\nふつうの文\n- [ ] b");
    }

    #[test]
    fn replace_conflicts_when_line_changed() {
        let (dir, store) = setup();
        put(&dir, "lists/Work.md", "- [ ] a\n- [ ] b\n");
        let r = find(&store, "Work", "- [ ] a");
        put(&dir, "lists/Work.md", "- [ ] a 📅 2026-12-20\n- [ ] b\n");
        let mut new = r.task.clone();
        new.title = "a2".into();
        assert!(matches!(store.replace(&r, Some(&new)), Err(StoreError::Conflict)));
        assert_eq!(get(&dir, "lists/Work.md"), "- [ ] a 📅 2026-12-20\n- [ ] b\n");
    }

    #[test]
    fn delete_and_move() {
        let (dir, store) = setup();
        put(&dir, "lists/Work.md", "- [ ] a\n- [ ] b\n- [ ] c\n");
        store.replace(&find(&store, "Work", "- [ ] a"), None).unwrap();
        assert_eq!(get(&dir, "lists/Work.md"), "- [ ] b\n- [ ] c\n");
        store.move_to(&find(&store, "Work", "- [ ] b"), "Inbox").unwrap();
        assert_eq!(get(&dir, "lists/Work.md"), "- [ ] c\n");
        assert_eq!(get(&dir, "lists/Inbox.md"), "- [ ] b\n");
    }

    #[test]
    fn sweep_moves_done_task_to_monthly_file() {
        let (dir, store) = setup();
        put(&dir, "lists/Work.md", "- [ ] a\n- [x] b #t postponed:2");
        let report = store.sweep(d(2026, 12, 13)).unwrap();
        assert_eq!(report.moved, 1);
        assert_eq!(get(&dir, "lists/Work.md"), "- [ ] a");
        assert_eq!(get(&dir, "done/2026-12.md"), "- [x] b #t postponed:2 ✅ 2026-12-13 list:Work\n");
    }

    #[test]
    fn sweep_uses_existing_completion_date() {
        let (dir, store) = setup();
        put(&dir, "lists/Work.md", "- [x] b ✅ 2026-11-30\n");
        store.sweep(d(2026, 12, 13)).unwrap();
        assert_eq!(get(&dir, "done/2026-11.md"), "- [x] b ✅ 2026-11-30 list:Work\n");
        assert_eq!(get(&dir, "done/2026-12.md"), "");
    }

    const RECURRING: &str = "- [ ] a\n- [x] ゴミ出し ⏫ 📅 2026-12-01 🔁 every day #家 postponed:3\n- [ ] c";
    const REGENERATED: &str = "- [ ] a\n- [ ] ゴミ出し ⏫ 📅 2026-12-02 🔁 every day #家\n- [ ] c";
    const DONE_LINE: &str =
        "- [x] ゴミ出し ⏫ 📅 2026-12-01 🔁 every day #家 postponed:3 ✅ 2026-12-13 list:Work\n";

    #[test]
    fn sweep_regenerates_recurring_task_in_place() {
        let (dir, store) = setup();
        put(&dir, "lists/Work.md", RECURRING);
        assert_eq!(store.sweep(d(2026, 12, 13)).unwrap().moved, 1);
        assert_eq!(get(&dir, "lists/Work.md"), REGENERATED);
        assert_eq!(get(&dir, "done/2026-12.md"), DONE_LINE);
    }

    #[test]
    fn sweep_is_idempotent() {
        let (dir, store) = setup();
        put(&dir, "lists/Work.md", RECURRING);
        store.sweep(d(2026, 12, 13)).unwrap();
        let report = store.sweep(d(2026, 12, 13)).unwrap();
        assert_eq!(report.moved, 0);
        assert_eq!(get(&dir, "lists/Work.md"), REGENERATED);
        assert_eq!(get(&dir, "done/2026-12.md"), DONE_LINE);
    }

    #[test]
    fn sweep_leaves_uncomputable_recurrence_with_warning() {
        let (dir, store) = setup();
        let content = "- [x] x 🔁 every 2 months 📅 2026-12-01\n- [x] y 🔁 every day\n";
        put(&dir, "lists/Work.md", content);
        let report = store.sweep(d(2026, 12, 13)).unwrap();
        assert_eq!(report.moved, 0);
        assert_eq!(report.warnings.len(), 2);
        assert_eq!(get(&dir, "lists/Work.md"), content);
        assert_eq!(get(&dir, "done/2026-12.md"), "");
    }
}
