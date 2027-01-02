use super::*;
use fileterm_lib::services::updates::RoutePreferences;

fn available(p: &RoutePreferences) -> Vec<String> {
    std::iter::once("github".to_string())
        .chain(p.builtins.clone())
        .chain(p.custom.clone())
        .collect()
}

fn route_title(route: &str) -> String {
    if route == "github" {
        "GitHub".into()
    } else {
        route.trim_start_matches("https://").into()
    }
}

pub(super) fn added(mut p: RoutePreferences, raw: &str) -> Result<RoutePreferences, &'static str> {
    let raw = raw.trim();
    if raw.get(8..).is_none_or(|rest| rest.starts_with('/')) {
        return Err("invalid");
    }
    let default = RoutePreferences::default();
    if let Some(preset) = default
        .builtins
        .iter()
        .find(|v| v.eq_ignore_ascii_case(raw.trim_end_matches('/')))
    {
        if p.builtins.contains(preset) {
            return Err("duplicate");
        }
        p.builtins.push(preset.clone());
    } else {
        p.custom.push(raw.into());
    }
    p.validate()
}

pub(super) fn route_removal_description(route: &str, selected: &str, zh: bool) -> String {
    if route == selected {
        format!(
            "{route} · {}",
            tr(
                zh,
                "移除后将切回自动择优，下次检查会联系其余所有线路。",
                "Removing this route switches to Automatic. The next check will contact all remaining routes."
            )
        )
    } else {
        route.into()
    }
}

pub(super) fn remove(mut p: RoutePreferences, route: &str) -> RoutePreferences {
    if route != "github" {
        if p.selected == route {
            p.selected = "auto".into()
        }
        p.builtins.retain(|v| v != route);
        p.custom.retain(|v| v != route);
    }
    p
}

pub(super) fn latest<'a>(draft: &'a Value, mode: &str, channel: &Value) -> Option<&'a Value> {
    let manual = &draft["manual"];
    let automatic = &draft["status"]["routeReport"];
    let report = if manual["checkedAt"].as_u64().unwrap_or(0)
        > automatic["checkedAt"].as_u64().unwrap_or(0)
    {
        manual
    } else {
        automatic
    };
    (report["mode"] == mode && &report["channel"] == channel && report["routes"].is_array())
        .then_some(report)
}

fn metric(report: Option<&Value>, route: &str, mode: &str, zh: bool) -> String {
    let Some(row) = report
        .filter(|_| mode == "auto" || mode == route)
        .and_then(|r| r["routes"].as_array())
        .and_then(|a| a.iter().find(|v| v["route"] == route))
    else {
        return tr(zh, "未测速", "Untested").into();
    };
    let status = match row["state"].as_str() {
        Some("ok") if row["ms"].is_number() => format!("{} ms", row["ms"]),
        Some("stale") => tr(zh, "版本过旧", "Stale").into(),
        Some("invalid") => tr(zh, "响应无效", "Invalid").into(),
        Some("timeout") => tr(zh, "超时", "Timeout").into(),
        _ => tr(zh, "不可用", "Offline").into(),
    };
    if report.is_some_and(|r| r["selected"] == route) {
        format!("{} · {status}", tr(zh, "已选用", "Selected"))
    } else {
        status
    }
}

impl Workspace {
    fn route_preferences(&self) -> Option<RoutePreferences> {
        serde_json::from_value::<RoutePreferences>(self.store.preferences["updateRoutes"].clone())
            .ok()?
            .validate()
            .ok()
    }
    fn save_routes(&mut self, next: RoutePreferences, w: &mut Window, cx: &mut Context<Self>) {
        if self.update_busy()
            || !self.update_active(self.settings.generation)
            || self.store.preferences["updateRoutes"] == json!(next)
        {
            return;
        }
        let Ok(next) = next.validate() else { return };
        if self.persist_preference(json!({"updateRoutes":next}), w, cx) {
            self.settings.draft["manual"] = Value::Null;
            self.settings.draft["status"]["routeReport"] = Value::Null;
            self.close_route(cx);
            self.settings.feedback = Some(tr(self.zh, "线路已保存。", "Routes saved.").into());
        }
    }
    fn close_route(&mut self, cx: &mut Context<Self>) {
        self.settings.fields.remove("route-prefix");
        self.settings.field_conflicts.remove("route-prefix");
        if self.settings.field_focus == Some("route-prefix") {
            self.settings.field_focus = None;
        }
        self.settings.draft["adding"] = false.into();
        self.settings.feedback = None;
        cx.notify();
    }
    fn add_route(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.update_busy() || self.settings.draft["adding"] != true {
            return;
        }
        let Some(current) = self.route_preferences() else {
            return;
        };
        match added(current, &self.settings.text("route-prefix", cx)) {
            Ok(next) => self.save_routes(next, w, cx),
            Err(e) => {
                self.settings.feedback = Some(
                    match e {
                        "duplicate" => tr(self.zh, "该线路已存在。", "This route already exists."),
                        "limit" => tr(
                            self.zh,
                            "最多可添加 12 条自定义线路。",
                            "Up to 12 custom routes are allowed.",
                        ),
                        _ => tr(
                            self.zh,
                            "请输入有效的 HTTPS 公共域名，不得包含凭据或查询参数。",
                            "Enter a valid public HTTPS address without credentials or a query.",
                        ),
                    }
                    .into(),
                );
                cx.notify();
            }
        }
    }

    pub(super) fn update_routes(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let (p, zh) = (self.palette, self.zh);
        let generation = self.settings.generation;
        let mut section = update_card(p);
        let Some(prefs) = self.route_preferences() else {
            return section.child(hint(
                p,
                tr(
                    zh,
                    "当前配置没有可用的线路信息。",
                    "No valid route preferences.",
                ),
            ));
        };
        let can_probe = cx.try_global::<RouteProbe>().is_some();
        let locked = self.update_busy() || self.store.app.is_standalone() && !can_probe;
        let routes = available(&prefs);
        let report = latest(
            &self.settings.draft,
            &prefs.selected,
            &self.store.preferences["updateChannel"],
        );
        let mut choices = vec![(json!("auto"), tr(zh, "自动择优", "Automatic").into())];
        choices.extend(routes.iter().map(|r| {
            (
                json!(r),
                if r == "github" {
                    tr(zh, "仅 GitHub", "GitHub only").into()
                } else {
                    route_title(r)
                },
            )
        }));
        let select = select(
            "route-selected",
            json!(prefs.selected),
            choices,
            p,
            cx,
            move |ws, v, w, cx| {
                if !locked
                    && ws.update_active(generation)
                    && let Some(mut prefs) = ws.route_preferences()
                    && let Some(target) = v.as_str()
                {
                    prefs.selected = target.into();
                    ws.save_routes(prefs, w, cx);
                }
            },
        );
        let detail = tr(
            zh,
            "默认仅连接 GitHub。自动择优会并行检测列表中的线路，指定代理只使用该代理下载。第三方可看到你的 IP 和请求路径。",
            "GitHub is the default. Automatic tests listed routes in parallel. A selected proxy handles downloads exclusively. Third parties can see your IP and request path.",
        );
        section = section.child(update_preference(
            p,
            tr(zh, "下载线路", "Download routes"),
            detail,
            select.disabled(locked),
        ));
        let mut table = div()
            .flex()
            .flex_col()
            .flex_none()
            .min_w_0()
            .bg(p.input)
            .border_1()
            .border_color(p.border)
            .rounded(unit(6.));
        for (i, route) in routes.into_iter().enumerate() {
            let detail = metric(report, &route, &prefs.selected, zh);
            let before = prefs.clone();
            let selected = report
                .and_then(|r| r["selected"].as_str())
                .unwrap_or(&prefs.selected)
                == route;
            let mut item = line()
                .px(unit(12.))
                .gap(unit(8.))
                .min_h(unit(38.))
                .when(i > 0, |d| d.border_t_1().border_color(p.border))
                .child(
                    div()
                        .flex_none()
                        .rounded_full()
                        .size(unit(6.))
                        .bg(if selected { p.success } else { p.faint }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(crate::ui::text(12.))
                        .child(route_title(&route)),
                )
                .child(hint(p, detail));
            if route != "github" {
                item = item.child(
                    p.icon_button(format!("remove-route-{i}"))
                        .disabled(locked)
                        .custom(
                            gpui_kit::component::button::ButtonCustomVariant::new(cx)
                                .foreground(p.faint)
                                .hover(p.danger_surface)
                                .hover_foreground(p.danger)
                                .active(p.danger_surface),
                        )
                        .size(unit(26.))
                        .p_0()
                        .map(crate::ui::button_tip(tr(zh, "移除", "Remove")))
                        .accessibility_label(format!(
                            "{} {}",
                            tr(zh, "移除", "Remove"),
                            route_title(&route)
                        ))
                        .child(crate::ui::inherited_icon("material-delete", 13.))
                        .on_click(cx.listener(move |ws, _, w, cx| {
                            if !ws.update_active(generation) || ws.update_busy() || locked {
                                return;
                            }
                            let route = route.clone();
                            let before = before.clone();
                            let description =
                                route_removal_description(&route, &before.selected, zh);
                            ws.confirm_settings(
                                tr(zh, "移除线路", "Remove route"),
                                description,
                                w,
                                cx,
                                move |ws, w, cx| {
                                    if ws.route_preferences().as_ref() == Some(&before) {
                                        ws.save_routes(remove(before.clone(), &route), w, cx)
                                    }
                                },
                            );
                        })),
                );
            }
            table = table.child(item);
        }
        section = section.child(table);
        if !can_probe {
            section = section.child(hint(
                p,
                tr(
                    zh,
                    "当前构建未接入桌面更新线路探测。",
                    "Route checks require the desktop updater.",
                ),
            ))
        }
        let controls = line().flex_wrap().child(
            p.action_button("probe-routes")
                .panel_label(tr(zh, "测速", "Test routes"))
                .disabled(
                    locked || !can_probe || !Action::Probe.allowed(&self.settings.draft["status"]),
                )
                .loading(
                    self.settings
                        .pending
                        .get("updates")
                        .is_some_and(|t| t.action == Action::Probe.id()),
                )
                .on_click(cx.listener(move |ws, _, _, cx| {
                    if ws.update_active(generation) {
                        ws.update_request(Action::Probe, cx)
                    }
                })),
        );
        if self.settings.draft["adding"] == true {
            let label = tr(zh, "HTTPS 前缀", "HTTPS prefix");
            let input = self.field_control("route-prefix", label, "", false, locked, w, cx);
            let empty = self.settings.text("route-prefix", cx).trim().is_empty();
            if self.settings.draft["focus"] == true {
                self.settings.draft["focus"] = false.into();
                let f = self.settings.fields["route-prefix"].clone();
                w.defer(cx, move |w, cx| f.update(cx, |i, cx| i.focus(w, cx)));
            }
            let input = div()
                .flex_1()
                .min_w(unit(146.))
                .child(input)
                .capture_key_down(cx.listener(move |ws, e: &KeyDownEvent, w, cx| {
                    if e.prefer_character_input || !ws.update_active(generation) || locked {
                        return;
                    }
                    match e.keystroke.key.as_str() {
                        "enter" => ws.add_route(w, cx),
                        "escape" if ws.settings.text("route-prefix", cx).is_empty() => {
                            ws.close_route(cx)
                        }
                        _ => return,
                    }
                    cx.stop_propagation();
                }));
            section.child(
                controls
                    .child(input)
                    .child(
                        p.action_button("route-add")
                            .disabled(locked || empty)
                            .panel_label(tr(zh, "添加", "Add"))
                            .on_click(cx.listener(move |ws, _, w, cx| {
                                if !locked && ws.update_active(generation) {
                                    ws.add_route(w, cx)
                                }
                            })),
                    )
                    .child(
                        p.icon_button("route-cancel")
                            .disabled(locked)
                            .ghost()
                            .size(unit(26.))
                            .p_0()
                            .map(crate::ui::button_tip(tr(zh, "取消", "Cancel")))
                            .child(crate::ui::inherited_icon("material-close", 13.))
                            .on_click(cx.listener(move |ws, _, _, cx| {
                                if ws.update_active(generation) {
                                    ws.close_route(cx)
                                }
                            })),
                    ),
            )
        } else {
            section.child(
                controls.child(
                    p.action_button("route-open")
                        .disabled(locked)
                        .panel_label(tr(zh, "添加线路", "Add route"))
                        .on_click(cx.listener(move |ws, _, _, cx| {
                            if !locked && ws.update_active(generation) {
                                ws.settings.draft["adding"] = true.into();
                                ws.settings.draft["focus"] = true.into();
                                cx.notify();
                            }
                        })),
                ),
            )
        }
    }
}
