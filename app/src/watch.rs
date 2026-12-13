use crate::ui::Root;
use gpui::Context;
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

/// Watches `dir` recursively and calls `Root::reload` after changes settle.
/// The returned watcher must be kept alive.
pub fn start(dir: &Path, cx: &mut Context<Root>) -> notify::Result<RecommendedWatcher> {
    let (tx, rx) = mpsc::channel();
    let mut watcher = notify::recommended_watcher(move |_res: notify::Result<notify::Event>| {
        // Err means lost events (overflow); reload on it too.
        let _ = tx.send(());
    })?;
    watcher.watch(dir, RecursiveMode::Recursive)?;
    // ponytail: polls every 200ms and coalesces whatever arrived; a burst split across
    // two ticks reloads twice, which is harmless because reload is idempotent.
    cx.spawn(async move |this, cx| {
        loop {
            cx.background_executor().timer(Duration::from_millis(200)).await;
            if rx.try_iter().count() > 0 && this.update(cx, |root, cx| root.reload(cx)).is_err() {
                break;
            }
        }
    })
    .detach();
    Ok(watcher)
}
