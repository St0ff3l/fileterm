use crate::{Page, Workspace};
use serde_json::json;

impl Workspace {
    #[cfg(target_os = "macos")]
    pub(crate) fn preview_assignment_notice(&mut self, refreshed: bool) {
        self.library.assignment_notice = Some(refreshed);
    }
    #[cfg(target_os = "macos")]
    pub(crate) fn preview_routes(&mut self, data: &serde_json::Value) {
        self.set_library_fixture(crate::Page::Proxies);
        self.store.profiles = serde_json::from_value(data["profiles"].clone()).unwrap();
        self.store.preferences["maskConnectionAddresses"] = false.into();
        self.library.items = ["tunnels", "proxies"]
            .into_iter()
            .flat_map(|k| data[k].as_array().unwrap().iter().cloned())
            .collect();
    }
    #[cfg(target_os = "macos")]
    pub(crate) fn preview_background_sessions(&mut self) {
        self.set_background_fixture();
    }

    pub(super) fn set_background_fixture(&mut self) {
        self.set_library_fixture(Page::Background);
        let mut fixture: serde_json::Value =
            serde_json::from_str(include_str!("../visual/background_regions.json")).unwrap();
        self.store.profiles = serde_json::from_value(fixture["profiles"].take()).unwrap();
        self.store.preferences["maskConnectionAddresses"] = false.into();
        self.sessions.snapshot = fixture;
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn preview_call_records(&mut self) {
        self.set_library_fixture(Page::Records);
        let entries: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("../visual/record_regions.json")).unwrap();
        let total = entries.len();
        self.library.accept_records(entries, None, total, false);
    }

    #[cfg(any(windows, target_os = "macos"))]
    pub(crate) fn preview_library_dialog(
        &mut self,
        name: &str,
        w: &mut gpui_kit::Window,
        cx: &mut gpui_kit::Context<Self>,
    ) {
        if name == "call-detail" {
            self.set_library_fixture(Page::Records);
            self.open_record_detail(&self.library.items[1], w, cx);
        } else {
            self.set_library_fixture(Page::Keys);
            self.preview_isolated_key_form(name, w, cx);
        }
        cx.notify();
    }
    #[cfg(target_os = "macos")]
    pub(crate) fn preview_key_manager(&mut self) {
        self.preview_key_folders(false, false);
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn preview_key_folders(&mut self, empty: bool, conflict: bool) {
        self.set_library_fixture(Page::Keys);
        let mut fixture: serde_json::Value =
            serde_json::from_str(include_str!("../visual/key_regions.json")).unwrap();
        self.library.items = serde_json::from_value(fixture["keys"].take()).unwrap();
        if empty {
            fixture["state"]["assignments"] = json!({});
        }
        self.library.apply_key_tree(fixture["state"].clone());
        if conflict {
            fixture["state"]["itemOrder"]["demo"] = 999.into();
            fileterm_lib::commands::app_set_ui_state_item(
                self.store.app.clone(),
                super::keys::UI_KEY.into(),
                fixture["state"].to_string(),
            )
            .unwrap();
        }
    }

    pub(crate) fn set_library_fixture(&mut self, page: Page) {
        self.page = page;
        self.sessions.active = None;
        self.library.reset(page);
        self.library.revision += 1;
        self.library.loading = false;
        self.library.items = match page {
            Page::Keys => ["id_ed25519","pasted-key","test-key"].into_iter().enumerate().map(|(i,name)|{
                let note=["开发环境","演示主机",""][i];
                json!({
                    "id": format!("k{i}"), "name": name, "algorithm": "ssh-ed25519",
                    "fingerprint": format!("SHA256:DemoOnly0123456789abcdefghijklmnopqrstuvwxy{i}"),
                    "note": note, "encrypted": i==1, "importedAt": 1797905400000_i64-(i as i64)*60000,
                    "usageCount": if i==0 {0} else {1},
                })
            }).collect(),
            Page::Records => ["list_connections","list_directory","read_file"].into_iter().enumerate().map(|(i,action)|{
                let params=if i==0 {json!({})} else {json!({"path":"/home/demo"})};
                let target=if i==0 {json!({})} else {json!({"host":"demo.example.test","port":22})};
                json!({
                    "id": format!("r{i}"), "action": action, "source": if i==1 {"cli"} else {"mcp"},
                    "status": if i==2 {"call-failed"} else {"call-succeeded"},
                    "approval": if i==0 {"not-required"} else {"user"},
                    "ts": format!("2026-12-22T02:{:02}:00.000Z",10-i),
                    "params": params, "target": target,
                })
            }).collect(),
            _=>vec![],
        };
        self.library.total = self.library.items.len();
    }
}

#[gpui_kit::test]
fn library_headers_groups_and_record_rows(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::{px, size, test::TestWindowExt};
    let (workspace, cx, root) = crate::visual::open_workspace(cx);
    cx.simulate_resize(size(px(1522.), px(797.)));
    cx.update(|w, cx| {
        for page in [Page::Keys, Page::Proxies, Page::Records] {
            workspace.update(cx, |ws, cx| {
                ws.set_library_fixture(page);
                cx.notify();
            });
            w.render_frame(cx);
            let card = w.find("manager-card").bounds();
            let header = w.find("library-head").bounds();
            assert_eq!(header.size.height, px(34.));
            if page == Page::Records {
                assert_eq!(header.left() - card.left(), px(1.));
                assert_eq!(w.find("record-0").bounds().size.height, px(36.));
                assert!(w.try_find("manager-search").is_none());
            } else {
                assert_eq!(header.left() - card.left(), px(225.));
                assert_eq!(w.find("manager-search").bounds().size.height, px(36.));
                assert_eq!(w.find("library-group-").selected(), Some(true));
                if page == Page::Proxies {
                    w.click("library-group-socks5", cx);
                    assert_eq!(w.find("library-group-socks5").selected(), Some(true));
                    w.click(("library-scope", 1usize), cx);
                    assert!(w.try_find("manager-search").is_none());
                } else {
                    assert_eq!(w.find("library-row-0").bounds().size.height, px(36.));
                }
            }
        }
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn background_sort_and_masked_filter(cx: &mut gpui_kit::TestAppContext) {
    use crate::manager::Sort;
    use gpui_kit::{px, size, test::TestWindowExt};
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.simulate_resize(size(px(1440.), px(800.)));
    cx.update(|w,cx|{
        view.update(cx,|ws,cx|{
            ws.set_library_fixture(Page::Background);
            ws.store.profiles=vec![json!({"id":"p","host":"demo.example.test","username":"demo-user","port":22,"type":"ssh"})];
            ws.sessions.snapshot=json!({"tabs":[
                {"id":"first","isBackground":true,"profileId":"p","title":"node10","source":"cli","status":"connected"},
                {"id":"second","isBackground":true,"profileId":"p","title":"node2","source":"mcp","status":"connected"},
                {"id":"child","isBackground":true,"paneRootTabId":"second"}
            ],"sessions":{"second":{"connected":true}}});
            ws.store.preferences["maskConnectionAddresses"]=false.into();
            assert_eq!(ws.library_rows("demo-user").len(),2);
            assert_eq!(ws.library_rows("second").len(),1);
            assert_eq!(ws.library_rows("node").len(),2);
            assert_eq!(ws.library_rows("example.test").len(),2);
            assert_eq!(ws.library_rows("cli").len(),1);
            assert!(ws.library_rows("connected").is_empty());
            ws.store.preferences["maskConnectionAddresses"]=true.into();
            assert!(ws.library_rows("demo-user").is_empty());
            assert!(ws.library_rows("example.test").is_empty());
            ws.library.set_sort(Sort::library("status-asc",Page::Background));
            assert_eq!(ws.library_rows("")[0].id,"second");
            ws.library.set_sort(Sort::default());
            cx.notify();
        });
        w.render_frame(cx);
        assert_eq!(w.find("background-first").bounds().size.height,px(44.));
        w.click("connection-sort",cx);
    });
    cx.simulate_keystrokes("down enter");
    cx.update(|_, cx| {
        let ws = view.read(cx);
        assert_eq!(ws.library.sort.preference(), "name-asc");
        assert_eq!(ws.library_rows("")[0].id, "second");
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(target_os = "macos")]
impl Workspace {
    pub(crate) fn preview_tunnel_result(&mut self, state: &str, cx: &mut gpui_kit::Context<Self>) {
        if state == "rejected" {
            let token = self.library.tunnel_pending["t"].clone();
            self.finish_tunnel_toggle(
                "t",
                &token,
                self.library.revision,
                Err("停止隧道失败，请重试。".into()),
                cx,
            );
        } else {
            self.library.tunnel_error = None;
            self.library.items[0]["standaloneStatus"] = if state == "failed" {
                json!({"status":"error","error":"隧道启动失败，请检查监听端口。"})
            } else {
                json!({"status":"stopping"})
            };
            cx.notify();
        }
    }
}
