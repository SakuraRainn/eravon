use super::*;
use crate::landing::{self, Back};

impl Win {
    pub(super) fn land(&mut self, ctx: &egui::Context, now: f64) {
        let landed = self.shell.drain_at(now);
        self.paths_landed(ctx, &landed);
        self.sync_landed(&landed, now);
        let claimed: Vec<_> = landed.into_iter().filter(|o| !landing::goes_back(o.kind, Back::Said)).filter(|o| self.ux.claim(o.kind).is_some()).collect();
        for o in claimed {
            let kind = o.kind;
            if o.renoded {
                continue;
            }
            let good = match &o.result {
                Ok(d) => !done_is_bad(d),
                Err(_) => false,
            };
            if !(o.stale && o.result.is_ok()) {
                self.ux.landed.insert(kind, (good, now));
            }
            if crate::house::notice::landed::quiet(&o) {
                continue;
            }
            let Some(n) = crate::house::notice::landed::of_landed(&o) else { continue };
            let view = self.task_away(kind).then(|| vec![(t(Key::NavLook).to_string(), eravon_ui::toast::Act::Tag(kind as u64))]).unwrap_or_default();
            self.toasts.say_keys(n.head, "", "", super::house::notice_tone(n.tone), now, view);
        }

        for k in crate::task::Kind::ALL.into_iter().filter(|k| landing::goes_back(*k, Back::Said)) {
            if let Some(a) = self.shell.said.remove(&k) {
                self.said_back(k, a, now);
            }
        }
        if let Some(a) = self.shell.vault_said.take() {
            let site = self.ux.vault_site.take();
            self.ux.acting = own::gate_word(&self.ux.gated);
            let a = self.told(a, None, now);
            self.ux.acting = None;
            if let Some(site) = site {
                self.vault_back(site, a, now);
            }
        }
    }
}
