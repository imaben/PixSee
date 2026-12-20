//! Lightweight UI refresh watcher for background auto-update status changes.

use crate::viewer::PixSeeApp;
use gpui_kit::*;
use std::time::Duration;

pub(crate) fn watch(view: Entity<PixSeeApp>, window: &mut Window, cx: &mut App) {
    view.update(cx, |_, cx| {
        cx.spawn_in(window, async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(250))
                .await;
            let dirty = pixsee_update::Updater::global().is_some_and(|u| u.take_dirty());
            if dirty && this.update(cx, |_, cx| cx.notify()).is_err() {
                break;
            }
        })
        .detach();
    });
}
