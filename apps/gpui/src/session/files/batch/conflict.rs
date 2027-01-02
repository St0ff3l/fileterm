use super::{Batch, Local, Panel, Remote, tr};
use crate::ui::{confirm, text, unit};
use gpui_kit::{
    component::{WindowExt, button::ButtonVariant},
    prelude::*,
    *,
};
use std::collections::HashSet;

#[derive(Clone, Copy)]
enum Choice {
    Skip,
    KeepBoth,
    Replace,
}

fn plan_conflicts(
    batch: &mut Batch,
    source: &super::Pane,
    dest: &super::Pane,
) -> Vec<(usize, String)> {
    let mut reserved: HashSet<_> = dest.items.iter().map(|e| e.name.clone()).collect();
    // Keep both must not claim another dropped item's unchanged destination.
    reserved.extend(batch.files.iter().filter_map(|file| {
        file.name.clone().or_else(|| match batch.from {
            Local => std::path::Path::new(&file.path)
                .file_name()?
                .to_str()
                .map(str::to_owned),
            Remote => file.path.rsplit('/').next().map(str::to_owned),
        })
    }));
    let mut conflicts = Vec::new();
    for (i, file) in batch.files.iter_mut().enumerate() {
        let Some(entry) = source
            .items
            .iter()
            .find(|e| e.path == file.path && e.regular())
        else {
            continue;
        };
        if entry.folder || !dest.items.iter().any(|d| d.name == entry.name && !d.folder) {
            continue;
        }
        file.name.get_or_insert_with(|| {
            super::super::actions::allocate_name(entry, false, &mut reserved)
        });
        conflicts.push((i, entry.name.clone()));
    }
    conflicts
}

impl Panel {
    pub(super) fn check_conflicts(&self, mut batch: Batch, w: &mut Window, cx: &mut Context<Self>) {
        let dest = if batch.from == Local {
            &self.remote
        } else {
            &self.local
        };
        if batch.skip
            || batch.target != dest.path
            || !self.available(Local)
            || !self.available(Remote)
        {
            return self.confirm_batch(batch, w, cx);
        }
        let source = &self[batch.from];
        let conflicts = plan_conflicts(&mut batch, source, dest);
        self.next_conflict(batch, conflicts, w, cx);
    }

    fn next_conflict(
        &self,
        batch: Batch,
        mut conflicts: Vec<(usize, String)>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Descending indices keep earlier entries stable when the user skips a file.
        let Some((i, name)) = conflicts.pop() else {
            return self.confirm_batch(batch, w, cx);
        };
        let owner = cx.weak_entity();
        let scope = self.file_scope();
        let zh = self.zh;
        let p = self.palette;
        w.open_alert_dialog(cx, move |dialog, w, cx| {
            let mut actions = div()
                .w_full()
                .flex()
                .flex_wrap()
                .justify_between()
                .gap(unit(8.));
            for (choice, id, label, variant) in [
                (
                    Choice::Skip,
                    "skip-conflict",
                    tr(zh, "跳过", "Skip"),
                    ButtonVariant::Secondary,
                ),
                (
                    Choice::KeepBoth,
                    "keep-both",
                    tr(zh, "保留两者", "Keep both"),
                    ButtonVariant::Secondary,
                ),
                (
                    Choice::Replace,
                    "replace-conflict",
                    tr(zh, "覆盖", "Replace"),
                    ButtonVariant::Primary,
                ),
            ] {
                let owner = owner.clone();
                let batch = batch.clone();
                let pending = conflicts.clone();
                actions = actions.child(
                    confirm::dialog_button(cx, p, id, label, variant).on_click(move |_, w, cx| {
                        w.close_dialog(cx);
                        let _ = owner.update(cx, |panel, cx| {
                            if panel.file_scope() != scope
                                || !panel.available(Local)
                                || !panel.available(Remote)
                            {
                                return;
                            }
                            let mut next = batch.clone();
                            match choice {
                                Choice::Skip => {
                                    next.files.remove(i);
                                }
                                Choice::KeepBoth => {}
                                Choice::Replace => next.files[i].name = None,
                            }
                            panel.next_conflict(next, pending.clone(), w, cx);
                        });
                    }),
                );
            }
            confirm::form(
                dialog,
                w,
                cx,
                tr(zh, "同名文件处理", "File conflict"),
                None,
                540.,
                false,
            )
            .child(
                div()
                    .my(unit(24.))
                    .px(unit(14.))
                    .py(unit(11.))
                    .text_size(text(13.))
                    .text_color(p.muted)
                    .border_1()
                    .border_color(p.border)
                    .whitespace_normal()
                    .child(tr(
                        zh,
                        "目标位置已存在同名文件或文件夹，请选择处理方式。",
                        "An item with this name already exists. Choose how to continue.",
                    )),
            )
            .child(
                div()
                    .px(unit(14.))
                    .py(unit(11.))
                    .rounded(unit(6.))
                    .border_1()
                    .border_color(p.border)
                    .text_size(text(16.))
                    .whitespace_normal()
                    .child(name.clone()),
            )
            .custom_footer(actions)
        });
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::component::WindowExt;

    #[gpui_kit::test]
    fn keep_both_reserves_other_drop_targets(cx: &mut gpui_kit::TestAppContext) {
        use super::{Batch, Local, Remote, plan_conflicts};
        use serde_json::json;
        let (ws, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            let panel = super::super::super::tests::fixture_panel(&ws, w, cx);
            panel.update(cx, |panel, cx| {
                for from in [Local, Remote] {
                    let to = if from == Local { Remote } else { Local };
                    let rows = ["a.txt", "a copy.txt", "a copy 2.txt"].map(
                        |name| json!({"name":name,"type":"file","path":format!("/source/{name}")}),
                    );
                    panel[from].replace("/source".into(), &rows, false, w, cx);
                    panel[to].replace(
                        "/dest".into(),
                        &[json!({"name":"a.txt","type":"file","path":"/dest/a.txt"})],
                        false,
                        w,
                        cx,
                    );
                    for reverse in [false, true] {
                        let mut paths: Vec<_> = rows
                            .iter()
                            .map(|r| r["path"].as_str().unwrap().to_owned())
                            .collect();
                        if reverse {
                            paths.reverse();
                        }
                        let mut batch =
                            Batch::from_paths(from, paths, &panel.remote, "/dest".into(), true)
                                .unwrap();
                        let conflicts = plan_conflicts(&mut batch, &panel[from], &panel[to]);
                        let index = if reverse { 2 } else { 0 };
                        assert_eq!(conflicts, vec![(index, "a.txt".into())]);
                        assert_eq!(
                            batch.options(&batch.files[index]),
                            Some(json!({"targetName":"a copy 3.txt"}))
                        );
                        assert!(
                            batch
                                .files
                                .iter()
                                .enumerate()
                                .all(|(i, file)| i == index || batch.options(file).is_none())
                        );
                    }
                }
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn conflict_decisions_still_require_a_batch_confirmation(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::test::TestWindowExt;
        let (ws, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            for button in ["skip-conflict", "keep-both", "replace-conflict"] {
                let _panel = crate::Workspace::preview_file_dialog(&ws, "file-conflict", w, cx);
                w.render_frame(cx);
                w.render_frame(cx);
                w.click(button, cx);
                w.render_frame(cx);
                w.render_frame(cx);
                assert_eq!(
                    w.has_active_dialog(cx),
                    button != "skip-conflict",
                    "{button}"
                );
                if button != "skip-conflict" {
                    w.click("cancel", cx);
                    w.render_frame(cx);
                }
            }
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
