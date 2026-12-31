use super::{Panel, View};
use crate::Page;
use gpui_kit::{Context, Window};
impl Panel {
    pub(super) fn navigate(&self, page: Page, cx: &mut Context<Self>) {
        let _ = self.owner.update(cx, |ws, cx| ws.navigate(page, cx));
    }
    pub(super) fn switch(&mut self, tab: View, w: &mut Window, cx: &mut Context<Self>) {
        if self.view == tab
            || !self
                .owner
                .upgrade()
                .is_some_and(|ws| self.current(ws.read(cx)))
            || (tab == View::Commands && !self.ssh)
            || (tab == View::Tunnels && !self.can_tunnel)
        {
            return;
        }
        if self.view == View::Tunnels {
            self.tunnels.invalidate(w, cx);
        }
        self.view = tab;
        self.resizing = None;
        self.feedback = None;
        match tab {
            View::Commands => {
                let _ = self.owner.update(cx, |ws, _| {
                    if ws.store.locked {
                        return;
                    }
                    if let Err(e) = ws.commands.load(&ws.store) {
                        self.feedback = Some(Err(e));
                        self.view = View::Files;
                    }
                });
            }
            View::Tunnels | View::Files => {}
        }
        let _ = self
            .owner
            .update(cx, |ws, _| ws.remember_section(self.view));
        self.transition_until = cx.background_executor().now() + super::loading::VIEW_SWITCH;
        cx.notify();
    }
}
