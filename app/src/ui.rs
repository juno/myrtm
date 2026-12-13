use crate::watch;
use chrono::{Local, NaiveDate};
use gpui::{
    Action, App, Context, FocusHandle, Hsla, KeyBinding, ScrollHandle, SharedString, Window,
    actions, div, prelude::*, px, rgb,
};
use myrtm_core::store::{ListFile, Store, TaskRef};
use myrtm_core::task::Priority;
use myrtm_core::view::{View, count_for, tasks_for};
use notify::RecommendedWatcher;
use std::path::Path;

actions!(myrtm, [Next, Prev, GoToday, GoPostponed, Quit]);

/// `g 1`..`g 9`: jump to the n-th list (0-based index).
#[derive(Clone, PartialEq, Action)]
#[action(namespace = myrtm, no_json)]
pub struct GoList(pub usize);

const CONTEXT: &str = "Root";

pub fn bind_keys(cx: &mut App) {
    let ctx = Some(CONTEXT);
    let mut keys = vec![
        KeyBinding::new("j", Next, ctx),
        KeyBinding::new("k", Prev, ctx),
        KeyBinding::new("g t", GoToday, ctx),
        KeyBinding::new("g p", GoPostponed, ctx),
        KeyBinding::new("q", Quit, ctx),
        KeyBinding::new("cmd-q", Quit, None),
    ];
    const GO: [&str; 9] = ["g 1", "g 2", "g 3", "g 4", "g 5", "g 6", "g 7", "g 8", "g 9"];
    keys.extend(GO.iter().enumerate().map(|(i, k)| KeyBinding::new(k, GoList(i), ctx)));
    cx.bind_keys(keys);
    cx.on_action(|_: &Quit, cx| cx.quit());
}

fn today() -> NaiveDate {
    Local::now().date_naive()
}

pub struct Root {
    pub store: Store,
    pub lists: Vec<ListFile>,
    pub view: View,
    pub selected: usize,
    pub warnings: Vec<String>,
    pub focus: FocusHandle,
    scroll: ScrollHandle,
    _watcher: Option<RecommendedWatcher>,
}

impl Root {
    pub fn new(store: Store, dir: &Path, cx: &mut Context<Self>) -> Self {
        let mut root = Root {
            store,
            lists: vec![],
            view: View::List("Inbox".into()),
            selected: 0,
            warnings: vec![],
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            _watcher: None,
        };
        root.reload(cx);
        match watch::start(dir, cx) {
            Ok(w) => root._watcher = Some(w),
            Err(e) => root.warnings.push(format!("ファイルの監視を始められません: {e}")),
        }
        root
    }

    /// Sweep finished tasks, re-read all lists, keep the selection in range, redraw.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let today = today();
        let was = self.visible().get(self.selected).map(|r| (r.list.clone(), r.line.clone()));
        self.warnings.clear();
        match self.store.sweep(today) {
            Ok(report) => self.warnings = report.warnings,
            Err(e) => self.warnings.push(format!("完了タスクの移動に失敗: {e:?}")),
        }
        match self.store.load() {
            Ok(lists) => self.lists = lists,
            Err(e) => self.warnings.push(format!("読み込みに失敗: {e:?}")),
        }
        if let View::List(name) = &self.view
            && !self.lists.iter().any(|l| &l.name == name)
        {
            self.view = View::List("Inbox".into());
        }
        // Keep the same task selected if it still exists; otherwise stay at the same index.
        let same = was.and_then(|(list, line)| {
            self.visible().iter().position(|r| r.list == list && r.line == line)
        });
        self.select(same.unwrap_or(self.selected));
        cx.notify();
    }

    fn visible(&self) -> Vec<&TaskRef> {
        tasks_for(&self.view, &self.lists, today())
    }

    fn select(&mut self, i: usize) {
        self.selected = i.min(self.visible().len().saturating_sub(1));
        self.scroll.scroll_to_item(self.selected);
    }

    fn show(&mut self, view: View, cx: &mut Context<Self>) {
        self.view = view;
        self.select(0);
        cx.notify();
    }

    fn next(&mut self, _: &Next, _: &mut Window, cx: &mut Context<Self>) {
        self.select(self.selected + 1);
        cx.notify();
    }

    fn prev(&mut self, _: &Prev, _: &mut Window, cx: &mut Context<Self>) {
        self.select(self.selected.saturating_sub(1));
        cx.notify();
    }

    fn go_today(&mut self, _: &GoToday, _: &mut Window, cx: &mut Context<Self>) {
        self.show(View::Today, cx);
    }

    fn go_postponed(&mut self, _: &GoPostponed, _: &mut Window, cx: &mut Context<Self>) {
        self.show(View::Postponed, cx);
    }

    fn go_list(&mut self, a: &GoList, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(name) = self.lists.get(a.0).map(|l| l.name.clone()) {
            self.show(View::List(name), cx);
        }
    }
}

fn view_title(view: &View) -> String {
    match view {
        View::List(name) => name.clone(),
        View::Today => "Today".into(),
        View::Postponed => "延期10+".into(),
    }
}

const FG: u32 = 0xe6e6e6;
const DIM: u32 = 0x8a8a8a;
const SELECTED: u32 = 0x3a4a6a;
const OVERDUE: u32 = 0xff6b6b;

fn sidebar_row(label: String, count: usize, active: bool) -> impl IntoElement {
    div()
        .flex()
        .justify_between()
        .px_2()
        .py_0p5()
        .rounded_sm()
        .when(active, |d| d.bg(rgb(SELECTED)))
        .child(label)
        .child(div().text_color(rgb(DIM)).child(count.to_string()))
}

fn task_row(r: &TaskRef, today: NaiveDate, selected: bool) -> impl IntoElement {
    let t = &r.task;
    let prio = match t.priority {
        Priority::P1 => "!1",
        Priority::P2 => "!2",
        Priority::P3 => "!3",
        Priority::None => "",
    };
    let color: Hsla = if t.due.is_some_and(|d| d < today) { rgb(OVERDUE).into() } else { rgb(FG).into() };
    let mut meta: Vec<String> = vec![];
    if let Some(d) = t.due {
        meta.push(d.format("%m/%d").to_string());
    }
    meta.extend(t.tags.iter().map(|tag| format!("#{tag}")));
    if t.recurrence.is_some() {
        meta.push("↻".into());
    }
    if t.postponed > 0 {
        meta.push(format!("延期{}", t.postponed));
    }
    div()
        .flex()
        .gap_3()
        .px_2()
        .py_0p5()
        .rounded_sm()
        .text_color(color)
        .when(selected, |d| d.bg(rgb(SELECTED)))
        .child(div().w(px(24.)).child(prio))
        .child(div().flex_1().child(SharedString::from(t.title.clone())))
        .child(div().child(meta.join("  ")))
}

impl Render for Root {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let today = today();
        let tasks = self.visible();
        let list_rows = self.lists.iter().map(|l| {
            let v = View::List(l.name.clone());
            sidebar_row(l.name.clone(), count_for(&v, &self.lists, today), self.view == v)
        });
        let smart_rows = [View::Today, View::Postponed].map(|v| {
            sidebar_row(view_title(&v), count_for(&v, &self.lists, today), self.view == v)
        });

        div()
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::next))
            .on_action(cx.listener(Self::prev))
            .on_action(cx.listener(Self::go_today))
            .on_action(cx.listener(Self::go_postponed))
            .on_action(cx.listener(Self::go_list))
            .size_full()
            .flex()
            .bg(rgb(0x1e1e1e))
            .text_color(rgb(FG))
            .text_sm()
            .child(
                div()
                    .w(px(200.))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .p_2()
                    .gap_0p5()
                    .border_r_1()
                    .border_color(rgb(0x333333))
                    .children(list_rows)
                    .child(div().my_1().h(px(1.)).bg(rgb(0x333333)))
                    .children(smart_rows),
            )
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .p_2()
                    .gap_1()
                    .child(div().px_2().text_lg().child(view_title(&self.view)))
                    .children(self.warnings.iter().map(|w| {
                        div().px_2().py_1().bg(rgb(0x4a3b10)).text_color(rgb(0xffd479)).child(w.clone())
                    }))
                    .child(div().h(px(1.)).bg(rgb(0x333333)))
                    .child(
                        div()
                            .id("tasks")
                            .flex_1()
                            .flex()
                            .flex_col()
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .children(
                                tasks.iter().enumerate().map(|(i, r)| task_row(r, today, i == self.selected)),
                            ),
                    ),
            )
    }
}
