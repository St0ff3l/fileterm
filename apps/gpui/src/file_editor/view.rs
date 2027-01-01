use super::*;
use crate::{
    Palette,
    ui::{design, text},
};
use gpui_kit::component::input::{GutterStyle, RopeExt};
use std::{cell::Cell, rc::Rc};

fn marker(input: Entity<EditorState>, crlf: bool, p: Palette) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |_, _, w, cx| {
            let state = input.read(cx);
            let Some(visible) = state.visible_row_range() else {
                return;
            };
            let symbol: SharedString = if crlf { "↵" } else { "↓" }.into();
            let mut run = w.text_style().to_run(symbol.len());
            run.color = p.faint;
            run.font.family = cx.theme().mono_font_family.clone();
            let line =
                w.text_system()
                    .shape_line(symbol, text(13.).to_pixels(w.rem_size()), &[run], None);
            let rope = state.text();
            let rects: Vec<_> = visible
                .take_while(|&row| row + 1 < rope.lines_len())
                .filter_map(|row| {
                    let end = rope.line_end_offset(row);
                    state.range_to_bounds(&(end..end))
                })
                .collect();
            for rect in rects {
                let _ = line.paint(rect.origin, rect.size.height, TextAlign::Left, None, w, cx);
            }
        },
    )
    .absolute()
    .size_full()
}

fn row_at(y: f32, height: f32, lines: usize) -> usize {
    ((y / height.max(1.) * lines as f32) as usize).min(lines.saturating_sub(1))
}

impl Document {
    fn overview(&self, p: Palette, cx: &Context<Self>) -> impl IntoElement + use<> {
        let input = self.input.clone();
        let target = Rc::new(Cell::new(None));
        let placement = target.clone();
        div()
            .id("file-minimap")
            .h_full()
            .w(unit(84.))
            .flex_none()
            .cursor_pointer()
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, w, cx| {
                        let state = input.read(cx);
                        let rope = state.text();
                        let lines = rope.lines_len().max(1);
                        let height = design(bounds.size.height).min(lines as f32 * 2.);
                        placement.set(Some((bounds.origin.y, height, lines)));
                        let rows = (height.ceil() as usize).min(lines).max(1);
                        let step = height / rows as f32;
                        let width = design(bounds.size.width);
                        let cursor = state.cursor_position().line as usize;
                        for n in 0..rows {
                            let row = n * lines / rows;
                            let line = rope.slice_line(row);
                            let indent = line
                                .chars()
                                .take(80)
                                .take_while(|c| c.is_whitespace())
                                .count();
                            let len = line.len_chars().min(80);
                            if len <= indent {
                                continue;
                            }
                            let x = width / 80. * indent as f32;
                            let y = n as f32 * step;
                            let bar = Bounds::new(
                                bounds.origin + point(unit(x), unit(y)),
                                size(unit(width / 80. * (len - indent) as f32), unit(1.)),
                            );
                            w.paint_quad(fill(
                                bar,
                                if row == cursor {
                                    p.accent
                                } else {
                                    p.faint.opacity(0.55)
                                },
                            ));
                        }
                        if let Some(rows) = state.visible_row_range() {
                            let y = rows.start as f32 * height / lines as f32;
                            let h = (rows.len() as f32 * height / lines as f32)
                                .max(3.)
                                .min((height - y).max(0.));
                            w.paint_quad(fill(
                                Bounds::new(
                                    bounds.origin + point(unit(0.), unit(y)),
                                    size(bounds.size.width, unit(h)),
                                ),
                                p.accent.opacity(0.14),
                            ));
                        }
                    },
                )
                .size_full(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |doc, e: &MouseDownEvent, w, cx| {
                    if let Some((top, height, lines)) = target.get() {
                        doc.jump(row_at(design(e.position.y - top), height, lines), 0, w, cx);
                        cx.stop_propagation();
                    }
                }),
            )
            .test_support()
    }
}

impl Render for Document {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(owner) = self.owner.upgrade() else {
            return div();
        };
        let ws = owner.read(cx);
        if ws.store.locked {
            return div();
        }
        let (zh, p) = (ws.zh, ws.palette);
        self.syntax_colors.set(p);
        let dirty = self.dirty(cx);
        let editable = self.editable(cx);
        let (row, col) = self.cursor(cx);
        let (lines, characters) = self.counts(cx);
        let name = self
            .path
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(&self.path)
            .to_owned();
        let center = w.viewport_size().width > unit(820.);
        let mut status = div()
            .flex()
            .items_center()
            .gap(unit(8.))
            .when(!center, |d| d.flex_1())
            .when(center, |d| d.max_w(relative(0.36)).justify_center())
            .min_w_0()
            .child(
                div()
                    .truncate()
                    .window_control_area(WindowControlArea::Drag)
                    .text_size(text(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(name),
            );
        if dirty || self.saving {
            status = status.child(
                p.action_button("file-save")
                    .custom(
                        gpui_kit::component::button::ButtonCustomVariant::new(cx)
                            .foreground(p.highlight)
                            .hover(p.focus_ring)
                            .active(p.focus_ring),
                    )
                    .rounded_full()
                    .h(unit(19.))
                    .px(unit(8.))
                    .min_w_0()
                    .border_0()
                    .bg(p.accent_muted)
                    .when(!editable, |b| b.opacity(0.6))
                    .child(
                        div()
                            .text_size(text(11.))
                            .line_height(text(14.3))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.highlight)
                            .child(if self.saving {
                                tr(zh, "保存中", "Saving")
                            } else {
                                tr(zh, "未保存", "Unsaved")
                            }),
                    )
                    .accessibility_label(tr(zh, "保存", "Save"))
                    .disabled(!editable)
                    .on_click(cx.listener(|doc, _, w, cx| doc.save(w, cx))),
            );
        } else if self.saved.is_some() {
            status = status.child(
                div()
                    .rounded_full()
                    .px(unit(8.))
                    .py(unit(2.))
                    .text_size(text(11.))
                    .font_weight(FontWeight::BOLD)
                    .bg(p.success_surface)
                    .text_color(p.success)
                    .child(tr(zh, "已保存", "Saved")),
            );
        }
        let shell = div()
            .size_full()
            .flex()
            .flex_col()
            .bg(p.toolbar)
            .when(self.loaded, |d| {
                d.capture_key_down(cx.listener(Self::key))
                    .capture_action(cx.listener(
                        |doc, _: &gpui_kit::component::input::Search, w, cx| {
                            doc.search_action(false, w, cx)
                        },
                    ))
                    .capture_action(cx.listener(
                        |doc, _: &gpui_kit::component::input::Replace, w, cx| {
                            doc.search_action(true, w, cx)
                        },
                    ))
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_none()
                    .h(unit(42.))
                    .px(unit(12.))
                    .gap(unit(if center { 12. } else { 8. }))
                    .border_b_1()
                    .border_color(p.border_default)
                    .bg(p.toolbar)
                    .when(self.loaded, |d| {
                        d.child(self.menu_bar(p, zh, cx).when(center, |d| d.flex_1()))
                    })
                    .when(!self.loaded && center, |d| d.child(div().flex_1()))
                    .child(status)
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .when(center, |d| d.flex_1())
                            .child(
                                p.close_button("file-close", true)
                                    .disabled(self.loaded && (self.loading || self.saving))
                                    .accessibility_label(tr(zh, "关闭", "Close"))
                                    .on_click(cx.listener(|doc, _, w, cx| doc.close(w, cx))),
                            ),
                    ),
            )
            .when_some(self.error.clone(), |d, error| {
                d.child(
                    crate::interaction::modal_error(p, error)
                        .mx(unit(10.))
                        .mb(unit(8.))
                        .when(!self.loaded, |d| d.child(self.retry_encoding(p, zh, cx))),
                )
            });
        if !self.loaded {
            return shell;
        }
        shell
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .mx(unit(12.))
                    .bg(p.editor.background)
                    .border_x_1()
                    .border_color(p.border_default)
                    .pt(unit(8.)
                        + if self.finding(cx) {
                            let state = self.input.read(cx);
                            let height = if state.search_session().replace_mode {
                                59.
                            } else {
                                18.
                            };
                            (unit(height) + state.scroll_offset().y).max(px(0.))
                        } else {
                            px(0.)
                        })
                    .pb(unit(8.))
                    .overflow_hidden()
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .overflow_hidden()
                            .child(
                                Editor::new(&self.input)
                                    .gutter_style(
                                        GutterStyle::default()
                                            .with_line_number_color(p.editor.number)
                                            .with_active_line_number_color(p.editor.active_number)
                                            .with_line_number_font_size(text(14.)),
                                    )
                                    .text_color(p.editor.foreground)
                                    .readonly(!editable)
                                    .aria_label(self.path.clone())
                                    .appearance(false)
                                    .bordered(false)
                                    .font_family(cx.theme().mono_font_family.clone())
                                    .text_size(text(14.))
                                    .line_height(text(20.))
                                    .h(relative(1.)),
                            )
                            .when_some(self.jump_row, |d, row| {
                                let input = self.input.clone();
                                d.child(
                                    canvas(
                                        |_, _, _| (),
                                        move |_, _, w, cx| {
                                            if let Some(rect) = input.read(cx).row_bounds(row) {
                                                w.paint_quad(fill(rect, p.text.opacity(0.06)));
                                            }
                                        },
                                    )
                                    .absolute()
                                    .inset_0(),
                                )
                            })
                            .when(
                                self.finding(cx) && self.input.read(cx).search_session().is_regex(),
                                |d| {
                                    let hits = self.search.hits(&self.input, cx);
                                    let input = self.input.clone();
                                    d.child(
                                        canvas(
                                            |_, _, _| (),
                                            move |_, _, w, cx| {
                                                let state = input.read(cx);
                                                let Some(rows) = state.visible_row_range() else {
                                                    return;
                                                };
                                                let text = state.text();
                                                let start = text.line_start_offset(rows.start);
                                                let end = if rows.end >= text.lines_len() {
                                                    text.len()
                                                } else {
                                                    text.line_start_offset(rows.end)
                                                };
                                                for hit in hits
                                                    .iter()
                                                    .take(super::search::MATCHES_LIMIT)
                                                    .skip(hits.partition_point(|r| r.start < start))
                                                    .take_while(|r| r.start <= end)
                                                    .filter(|r| r.is_empty())
                                                {
                                                    if let Some(mut rect) =
                                                        state.range_to_bounds(hit)
                                                    {
                                                        rect.size.width = unit(8.);
                                                        let color =
                                                            if state.selected_range() == *hit {
                                                                if p.dark {
                                                                    0x515c6a88
                                                                } else {
                                                                    0xa8ac9488
                                                                }
                                                            } else {
                                                                0xea5c0055
                                                            };
                                                        w.paint_quad(fill(rect, rgba(color)));
                                                    }
                                                }
                                            },
                                        )
                                        .absolute()
                                        .inset_0(),
                                    )
                                },
                            )
                            .when(self.whitespace, |d| {
                                d.child(marker(self.input.clone(), self.crlf, p))
                            }),
                    )
                    .when(self.minimap, |d| d.child(self.overview(p, cx)))
                    .relative()
                    .when(self.finding(cx), |d| d.child(self.find_panel(p, w, cx))),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .min_h(unit(36.))
                    .border_t_1()
                    .border_color(p.border_default)
                    .py(unit(4.))
                    .px(unit(12.))
                    .gap(unit(12.))
                    .items_center()
                    .bg(p.toolbar)
                    .text_color(p.faint)
                    .text_size(text(12.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .gap(unit(12.))
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .child(if self.loading {
                                tr(zh, "读取中…", "Loading…")
                            } else if !editable && !self.saving {
                                tr(zh, "只读", "Read only")
                            } else {
                                tr(zh, "状态: 可编辑", "Status: Editable")
                            })
                            .child(format!("{}: {lines}", tr(zh, "行数", "Lines")))
                            .child(format!("{}: {characters}", tr(zh, "字符数", "Characters")))
                            .child(format!("{}: {row}:{col}", tr(zh, "光标", "Cursor"))),
                    )
                    .child(self.status_menus(p, zh, dirty, cx)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::row_at;
    #[test]
    fn minimap_clamps_to_document_bounds() {
        assert_eq!(row_at(-10., 50., 100), 0);
        assert_eq!(row_at(25., 50., 100), 50);
        assert_eq!(row_at(200., 50., 100), 99);
        assert_eq!(row_at(0., 0., 1), 0);
    }
}
