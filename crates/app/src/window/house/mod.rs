use super::*;
use crate::house::act::Act;
use crate::house::action::Action as Step;
use crate::house::seller::Page as HPage;
use crate::house::routing::{depth, follow, Follow};
use crate::house::shell::Seat;

mod widgets;
mod chat;
pub(super) mod chatcard;
#[cfg(test)]
mod chat_live;
use widgets::*;
mod home;
use home::*;
mod orders;
use orders::*;
mod order_cards;
mod complaint;
mod judge;
mod casepages;
mod goods;
pub(super) mod addrbook;
mod cands;
mod payways;
mod seller_wallet;
mod buyer_home;
mod export;
mod queue;
mod buyer_orders;
mod paylink;
mod history;
pub(in crate::window) mod first_run;
mod consent;
mod settings;
mod swap;
mod cross;
pub(crate) mod windrive;
pub(crate) mod pageframes;
mod pages;

#[derive(Default)]
pub(super) struct Hx {
    pub(super) every: fields::SavedEdit,
    pub(super) hush: eravon_ui::hush::Hush,
    pub(super) toast_fed: Option<(String, String, u64)>,
    pub(super) page_at: (String, f64),
    pub(super) place_open: Option<&'static str>,
    pub(super) places: std::collections::BTreeMap<&'static str, String>,
    pub(super) home_seen: String,
    pub(super) goods_open: Option<String>,
    pub(super) published: Option<Option<eravon_goods::goods::Saved>>,
    pub(super) route_was: Option<Route>,
    pub(super) rail_landing: bool,
    pub(super) inner_open: Vec<(Route, Step, Vec<(&'static str, String)>)>,
    pub(super) entering: Option<Route>,
    pub(super) reopen: Option<Route>,
    pub(super) reopen_tried: Option<Route>,
    pub(super) clipboard: Option<arboard::Clipboard>,
    pub(super) opens: bool,
    pub(super) woke: bool,
}

pub(super) enum Placed {
    Go(String),
    Close,
    Open,
}

const SHEET_ACTING: &str = "sheet-acting";

fn sheet_acting(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(egui::Id::new(SHEET_ACTING)).unwrap_or(false))
}

fn go_key(ui: &mut egui::Ui, label: &str, tone: Role, on: bool, first: bool, acting: bool) -> egui::Response {
    let busy = first && acting && matches!(tone, Role::Primary | Role::Commit | Role::Danger);
    key::show(ui, key::Key::new(label, tone).enabled(on).phase(if busy { key::Phase::Busy { frac: None } } else { key::Phase::Idle }))
}

#[derive(Default)]
pub(super) struct Keys {
    pub(super) cancel: String,
    pub(super) go: Vec<(String, Role, bool)>,
    pub(super) pick: Option<(String, crate::platform::Pick)>,
    pub(super) picked: String,
    pub(super) left: Vec<(String, Role, bool)>,
    pub(super) note: (String, bool),
}

impl Win {
    pub(super) fn house(&mut self, a: Act) -> crate::house::act::Said {
        if a.step == Step::PePublish || a.step == Step::PePublishGo {
            self.hx.published = Some(self.shell.desk.sh.seller.goods.as_ref().and_then(|g| g.edit.as_ref()).and_then(|e| e.last.clone()));
        }
        match apply(&mut self.shell, Action::House(a)) {
            Applied::House(said) => said,
            Applied::Trouble(f) => Err(f.said().to_string()),
            _ => Ok(String::new()),
        }
    }

    pub(super) fn step(&mut self, step: Step, args: &[(&str, &str)]) {
        self.run(Act::with(step, args));
    }

    pub(super) fn way_step(&mut self, way: Option<crate::house::flows::KeyView>) {
        if let Some(k) = way {
            let refs: Vec<(&str, &str)> = k.args.iter().map(|(n, x)| (*n, x.as_str())).collect();
            self.step(k.step, &refs);
        }
    }

    pub(super) fn stepped(&mut self, step: Step, args: &[(&str, &str)]) -> bool {
        self.ran(Act::with(step, args))
    }

    pub(super) fn run(&mut self, a: Act) {
        let _ = self.ran(a);
    }

    fn ran(&mut self, a: Act) -> bool {
        let before = self.shell.desk.sh.toasts.clone();
        let Err(e) = self.house(a) else { return true };
        if let Some(t) = crate::house::notice::step_fallback(&before, &self.shell.desk.sh.toasts, &e) {
            self.shell.desk.sh.toast(t);
        }
        false
    }

    pub(super) fn house_go(&mut self, p: Option<HPage>) {
        let to = p.map_or(crate::house::seam::PAGE_HOME, |p| p.name());
        self.step(Step::Page, &[("to", to)]);
    }

    pub(super) fn place_of(p: Option<HPage>) -> Place {
        crate::house::routing::place_of(p)
    }

    pub(super) fn page_of(place: Place) -> Option<Option<HPage>> {
        crate::house::routing::page_of(place)
    }

    pub(super) fn house_detail(&self) -> Option<Route> {
        crate::house::routing::detail(&self.shell, self.hx.goods_open.as_deref())
    }

    pub(super) fn house_detail_open(&mut self, d: &crate::nav::Detail) {
        match d {
            crate::nav::Detail::Order(i) => {
                self.hx.entering = Some(Route::House(d.clone()));
                self.step(Step::OrderRow, &[("instance", i)]);
            }
            crate::nav::Detail::BuyerOrder(i) => {
                self.hx.entering = Some(Route::House(d.clone()));
                self.step(Step::BoOpen, &[("instance", i)]);
            }
            crate::nav::Detail::Goods(id) if !id.is_empty() && !self.goods_ready() => self.hx.goods_open = Some(id.clone()),
            crate::nav::Detail::Goods(id) if !id.is_empty() => self.step(Step::PdOpen, &[("id", id)]),
            crate::nav::Detail::Cand(a) => {
                self.hx.entering = Some(Route::House(d.clone()));
                self.step(Step::CandOpen, &[("a", a)]);
            }
            crate::nav::Detail::Goods(_) | crate::nav::Detail::PayLink => {}
            crate::nav::Detail::Inner(under, _) => {
                let below = Route::House((**under).clone());
                let at = Route::House(d.clone());
                let open = self.under_open(&below);
                if !open || self.shell.page_opening() {
                    if !open {
                        self.house_detail_open(&under.clone());
                    }
                    self.hx.entering = Some(at.clone());
                    self.hx.reopen = Some(at);
                    self.hx.reopen_tried = None;
                    return;
                }
                self.hx.reopen = Some(at.clone());
                self.hx.reopen_tried = None;
                self.reopen_next(&at);
            }
        }
    }

    fn reopen_next(&mut self, route: &Route) {
        let Route::House(crate::nav::Detail::Inner(under, _)) = route else {
            self.hx.reopen = None;
            return;
        };
        let below = Route::House((**under).clone());
        let have = self.house_detail().map_or(0, |d| depth(&d));
        if !self.under_open(&below) {
            self.hx.reopen = None;
            self.hx.reopen_tried = None;
            return;
        }
        let over = |r: &Route| matches!(r, Route::House(crate::nav::Detail::Inner(u, _)) if **u == **under);
        let mut way: Vec<Route> = self.hist().back.iter().rev().take_while(|r| over(r) && depth(r) > have).cloned().collect();
        way.reverse();
        way.push(route.clone());
        let next = way[0].clone();
        if self.house_detail().as_ref() == Some(route) || self.hx.reopen_tried.as_ref() == Some(&next) {
            self.hx.reopen = None;
            self.hx.reopen_tried = None;
            return;
        }
        self.hx.reopen_tried = Some(next.clone());
        self.inner_reopen(&next);
    }

    fn under_open(&self, below: &Route) -> bool {
        crate::house::routing::under_open(&self.shell, below, self.hx.goods_open.as_deref())
    }

    fn inner_reopen(&mut self, at: &Route) {
        if let Some((step, args)) = self.hx.inner_open.iter().find(|(r, ..)| r == at).map(|(_, s, a)| (*s, a.clone())) {
            self.hx.entering = Some(at.clone());
            let args: Vec<(&str, &str)> = args.iter().map(|(k, v)| (*k, v.as_str())).collect();
            self.step(step, &args);
        }
    }

    fn goods_ready(&self) -> bool {
        crate::house::routing::goods_ready(&self.shell)
    }

    fn goods_follow(&mut self) {
        let on_goods = self.shell.desk.seat() == Seat::Seller && self.shell.desk.sh.seller.page() == Some(HPage::Goods);
        if !on_goods {
            self.hx.goods_open = None;
            self.hx.published = None;
            return;
        }
        if !self.goods_ready() {
            return;
        }
        if let Some(id) = self.hx.goods_open.take() {
            self.step(Step::PdOpen, &[("id", &id)]);
        }
        if let Some(before) = self.hx.published.take() {
            let last = self.shell.desk.sh.seller.goods.as_ref().and_then(|g| g.edit.as_ref()).and_then(|e| e.last.clone());
            if let Some(l) = last.filter(|l| Some(l) != before.as_ref() && !l.draft) {
                self.step(Step::PdOpen, &[("id", &l.id)]);
            }
        }
    }

    pub(super) fn house_rail_root(&mut self) -> bool {
        self.house_leave_to(None)
    }

    pub(super) fn house_leave_to(&mut self, keep: Option<&Route>) -> bool {
        let editing = |w: &Self| w.shell.desk.sh.seller.goods.as_ref().is_some_and(|g| g.edit.is_some());
        if let Some(id) = self.hx.goods_open.clone()
            && keep != Some(&Route::House(crate::nav::Detail::Goods(id)))
        {
            self.hx.goods_open = None;
        }
        loop {
            let Some(r) = self.house_detail().filter(|d| Some(d) != keep) else { return true };
            let was = editing(self) && matches!(r, Route::House(crate::nav::Detail::Goods(_)));
            let Some(s) = (if was { Some(Step::PeLeave) } else { Self::back_step(&r) }) else { return true };
            self.step(s, &[]);
            if self.house_detail().as_ref() == Some(&r) && was == editing(self) {
                return false;
            }
        }
    }

    fn back_step(route: &Route) -> Option<Step> {
        crate::house::routing::back_step(route)
    }

    pub(super) fn house_follow(&mut self, now: f64) {
        self.hx.home_seen = self.shell.home.as_ref().map(|h| h.root().display().to_string()).unwrap_or_default();
        if let Some(p) = self.shell.desk.goto.take() {
            let place = Self::place_of(p);
            let on_section = matches!(self.route(), Route::Section(_)) && p == Some(HPage::Settings);
            if !on_section && (self.ux.nav.place != Some(place) || !self.route().is_root()) {
                self.go(place, now);
            }
        }
        if let Some(sec) = self.shell.desk.goto_section.take() {
            self.go(Place::Settings(sec), now);
        }
        self.goods_follow();
        let route = self.route();
        if self.hx.reopen.as_ref() == Some(&route) && !self.shell.page_opening() {
            self.reopen_next(&route);
        } else if self.hx.reopen.as_ref().is_some_and(|r| *r != route) {
            self.hx.reopen = None;
            self.hx.reopen_tried = None;
        }
        let want = self.house_detail();
        let held = self.shell.page_opening() && (self.hx.entering.as_ref() == Some(&route) || self.hx.reopen.as_ref() == Some(&route));
        match (&want, route.is_root()) {
            (Some(r), true) => self.push(r.clone(), now),
            (Some(r), false) if Self::back_step(&route).is_some() && *r != route && !held => {
                let behind = self.hist().back.last().cloned();
                match follow(r, &route, behind.as_ref()) {
                    Follow::Push => self.push(r.clone(), now),
                    Follow::Back => self.back(now),
                    Follow::Replace => self.hist_mut().cur = r.clone(),
                }
            }
            (None, false) if Self::back_step(&route).is_some() && !held => {
                let root = self.hist().bottom().clone();
                if let Route::Root(p) = root {
                    self.go(p, now);
                }
            }
            _ => {}
        }
        let shown = self.route();
        if self.hx.entering.as_ref().is_some_and(|e| *e != shown || self.house_detail().as_ref() == Some(e) || !self.shell.page_opening()) {
            self.hx.entering = None;
        }
        if self.house_detail().as_ref() == Some(&shown)
            && let Some((step, args)) = self.house_inner_step()
        {
            self.hx.inner_open.retain(|(r, ..)| *r != shown);
            self.hx.inner_open.push((shown.clone(), step, args));
        }
        self.hx.route_was = Some(shown);
        self.house_toasts(now);
    }

    fn house_inner_step(&self) -> Option<(Step, Vec<(&'static str, String)>)> {
        crate::house::routing::inner_step(&self.shell)
    }

    fn house_toasts(&mut self, now: f64) {
        self.hx.hush.set(&mut self.toasts, self.shell.covered(), now);
        let ms = std::time::Duration::from_secs_f64(now.max(0.0)).as_millis() as u64;
        self.shell.desk.sh.at(ms);
        match crate::house::notice::toast_key(&self.shell.desk.sh) {
            None => self.hx.toast_fed = None,
            Some(key) => {
                if self.hx.toast_fed.as_ref() != Some(&key) {
                    if let Some(t) = self.shell.desk.sh.toasts.first() {
                        let n = crate::house::notice::of_toast(crate::lang::lang(), t);
                        self.hx.hush.say_keys(&mut self.toasts, n.head, &n.next, &n.detail, notice_tone(n.tone), now, Vec::new());
                    }
                    self.hx.toast_fed = Some(key);
                }
            }
        }
        if self.toast_gone() {
            self.shell.desk.sh.toast_done();
            self.hx.toast_fed = None;
        }
    }

    fn toast_gone(&self) -> bool {
        self.hx.toast_fed.is_some() && self.toasts.live() == 0 && self.hx.hush.held() == 0
    }


    pub(super) fn sheet_said(ui: &mut egui::Ui, id: &str, said: Option<&crate::house::seller::Said>) {
        if let Some((line, raw)) = crate::house::shown::said::sheet_line(crate::lang::lang(), said) {
            ui.add_space(eravon_ui::metrics::CARD_GAP);
            states::err_box(ui, id, &line, "", &crate::house::i18n::t(crate::house::i18n::Key::U3RawError), &raw);
        }
    }

    pub(super) fn none_yet(&self, ui: &mut egui::Ui, kind: crate::task::Kind, n: usize) -> bool {
        let reading = self.shell.skeleton_due(kind, n);
        if reading {
            eravon_ui::states::skeleton_lines(ui, &eravon_ui::house::SKELETON_TWO);
        }
        reading
    }

    pub(super) fn sheet_head(ui: &mut egui::Ui, title: &str, sub: &str) {
        sheet::title(ui, title, sub);
    }

    pub(super) fn sheet_keys(keys: &mut Keys, cancel: &str, go: Option<(&str, Role, bool)>) {
        Self::sheet_keys_n(keys, cancel, go.as_slice());
    }

    pub(super) fn sheet_keys_n(keys: &mut Keys, cancel: &str, go: &[(&str, Role, bool)]) {
        *keys = Keys { cancel: cancel.to_string(), go: go.iter().map(|(l, t, on)| (l.to_string(), *t, *on)).collect(), pick: None, picked: String::new(), left: Vec::new(), note: (String::new(), false) };
    }

    pub(super) fn sheet_keys_sides(keys: &mut Keys, cancel: &str, go: &[(&str, Role, bool)], left: &[(&str, Role, bool)]) {
        Self::sheet_keys_n(keys, cancel, go);
        keys.left = left.iter().map(|(l, t, on)| (l.to_string(), *t, *on)).collect();
    }

    pub(super) fn sheet_keys_left(keys: &mut Keys, cancel: &str, go: Option<(&str, Role, bool)>, pick: Option<(&str, crate::platform::Pick)>) {
        Self::sheet_keys_n(keys, cancel, go.as_slice());
        keys.pick = pick.map(|(s, k)| (s.to_string(), k));
    }

    pub(super) fn sheet_picked(ctx: &egui::Context, salt: &str) -> Option<String> {
        ctx.data_mut(|d| d.remove_temp::<String>(egui::Id::new(("eravon-sheet-picked", salt))))
    }

    pub(super) fn sheet_pick<B>(ctx: &egui::Context, id: &str, width: f32, body: impl FnOnce(&mut egui::Ui, &mut Keys) -> B) -> (B, Option<usize>, bool) {
        Self::sheet_pick_as(ctx, sheet::Spec::new(id, width), body)
    }

    pub(super) fn sheet_pick_as<B>(ctx: &egui::Context, spec: sheet::Spec<'_>, body: impl FnOnce(&mut egui::Ui, &mut Keys) -> B) -> (B, Option<usize>, bool) {
        let mut keys = Keys::default();
        let acting = sheet_acting(ctx);
        let out = sheet::show(ctx, spec, &mut keys, body, |ui, k| {
            let mut hit = None;
            for (i, (label, tone, on)) in k.go.iter().enumerate() {
                if go_key(ui, label, *tone, *on, i == 0, acting).clicked() {
                    hit = Some(i);
                }
            }
            let back = !k.cancel.is_empty() && key::key(ui, &k.cancel, Role::Secondary, true).clicked();
            if !k.left.is_empty() || !k.note.0.is_empty() {
                let n = k.go.len();
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    for (i, (label, tone, on)) in k.left.iter().enumerate() {
                        if key::key(ui, label, *tone, *on).clicked() {
                            hit = Some(n + i);
                        }
                    }
                    eravon_ui::house::foot_line(ui, &k.note.0, k.note.1);
                });
            }
            if let Some((salt, kind)) = &k.pick {
                let got = ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    let got = foot_pick(ui, salt, *kind);
                    picked_beside(ui, &k.picked);
                    got
                });
                if let Some(p) = got.inner {
                    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new(("eravon-sheet-picked", salt.as_str())), p));
                }
            }
            (hit, back)
        });
        (out.body, out.foot.0, out.foot.1 || out.esc)
    }

    pub(super) fn sheet_take<B>(&mut self, ctx: &egui::Context, id: &str, width: f32, kind: crate::platform::Pick, body: impl FnOnce(&mut egui::Ui, &mut Keys) -> B) -> (B, bool, bool, Option<String>) {
        let mut keys = Keys::default();
        let mut picked = None;
        let acting = sheet_acting(ctx);
        let out = sheet::show(ctx, sheet::Spec::new(id, width), &mut keys, body, |ui, k| {
            let mut hit = false;
            for (i, (label, tone, on)) in k.go.iter().enumerate() {
                if go_key(ui, label, *tone, *on, i == 0, acting).clicked() {
                    hit = true;
                }
            }
            let back = !k.cancel.is_empty() && key::key(ui, &k.cancel, Role::Secondary, true).clicked();
            picked = foot_pick(ui, id, kind);
            (hit, back)
        });
        let taken = self.sheet_dropped(ctx).or(picked);
        (out.body, out.foot.0, out.foot.1 || out.esc, taken)
    }

    pub(super) fn sheet_dropped(&mut self, ctx: &egui::Context) -> Option<String> {
        let dropped = eravon_ui::drop::take_dropped(ctx);
        let now = self.ux.now;
        match dropped.as_slice() {
            [] => None,
            [one] => Some(one.clone()),
            _ => {
                self.toasts.say(t(Key::U3OneAtATime), Tone::Bad, now);
                None
            }
        }
    }

    pub(super) fn sheet_with<B>(ctx: &egui::Context, id: &str, width: f32, body: impl FnOnce(&mut egui::Ui, &mut Keys) -> B) -> (B, bool, bool) {
        let (b, hit, back) = Self::sheet_pick(ctx, id, width, body);
        (b, hit == Some(0), back)
    }

    pub(super) fn place_sheet(&mut self, ctx: &egui::Context, id: &'static str, title: &str, rows: &[(String, String)], commit: &str, start: impl FnOnce() -> String) -> Placed {
        if self.hx.place_open != Some(id) {
            return Placed::Open;
        }
        let at = match self.hx.places.get(id) {
            Some(p) => p.clone(),
            None => {
                let p = start();
                self.hx.places.insert(id, p.clone());
                p
            }
        };
        let label = crate::house::i18n::t(crate::house::i18n::Key::ExSaveTo);
        let none = crate::house::i18n::t(crate::house::i18n::Key::ExNoDir);
        let cancel = crate::house::i18n::t(crate::house::i18n::Key::CfBack);
        let (mut go, mut close, mut picked) = (false, false, None);
        let out = sheet::show(
            ctx,
            sheet::Spec::new(id, eravon_ui::tokens::SHEET_W),
            &mut (),
            |ui, _| {
                sheet::title(ui, title, "");
                card::form(ui, |ui, f| {
                    for (k, v) in rows {
                        f.info(ui, k, eravon_ui::card::Show::Text(v));
                    }
                    f.folder(ui, &label, &at, &none);
                });
            },
            |ui, _| {
                go = key::show(ui, key::Key::new(commit, Role::Primary).enabled(!at.trim().is_empty())).clicked();
                close = key::key(ui, &cancel, Role::Secondary, true).clicked();
                picked = foot_pick(ui, id, crate::platform::Pick::Folder);
            },
        );
        if let Some(p) = picked {
            self.hx.places.insert(id, p);
        }
        if close || out.esc {
            self.hx.place_open = None;
            return Placed::Close;
        }
        if go {
            self.hx.place_open = None;
            return Placed::Go(at);
        }
        Placed::Open
    }

    pub(super) fn hero(ui: &mut egui::Ui, title: &str, sub: &str, pills: &[card::HeroPill]) {
        card::hero(ui, title, sub, false, pills);
    }

    pub(super) fn hero_beside(ui: &mut egui::Ui, title: &str, sub: &str, pills: &[card::HeroPill], right: impl FnOnce(&mut egui::Ui)) {
        let w = ui.available_width();
        let gap = ui.spacing().item_spacing.x;
        ui.allocate_ui_with_layout(egui::vec2(w, 0.0), egui::Layout::right_to_left(egui::Align::Min), |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            egui::Frame::new().inner_margin(egui::Margin { left: 0, right: 0, top: HERO_TOP, bottom: 0 }).show(ui, |ui| {
                ui.allocate_ui_with_layout(egui::vec2(0.0, HERO_TITLE_H), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = tk::S2;
                    right(ui);
                    for p in pills {
                        if p.live {
                            mark::pill_live(ui, &p.words, p.tone);
                        } else {
                            mark::pill(ui, &p.words, p.tone);
                        }
                    }
                });
            });
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.x = gap;
                card::hero(ui, title, sub, false, &[])
            });
        });
    }

    pub(super) fn hero_keys(&mut self, ui: &mut egui::Ui, title: &str, sub: &str, pills: &[card::HeroPill]) {
        let (route, now) = (self.route(), self.ux.now);
        Self::hero_beside(ui, title, sub, pills, |ui| {
            ui.spacing_mut().item_spacing.x = tk::S2;
            self.house_toolbar(ui, &route, now);
        });
    }

    pub(super) fn write_banner(&mut self, ui: &mut egui::Ui, w: crate::house::shell::Write) -> bool {
        let Some(cause) = self.shell.write_cause(w) else { return true };
        let why = crate::house::shown::said::write_why(crate::lang::lang(), cause);
        let _ = states::banner(ui, states::Banner::Warn, &why, |_| false);
        false
    }

    pub(super) fn write_banner_each(&mut self, ui: &mut egui::Ui, chains: &[u64]) -> Vec<u64> {
        let chains = self.shell.chains_to_write(chains);
        if let Some(why) = self.shell.write_said_each(&chains) {
            let _ = states::banner(ui, states::Banner::Warn, &why, |_| false);
        }
        self.shell.chains_open(&chains)
    }

    pub(super) fn said_box(&self, ui: &mut egui::Ui, id: &str, s: &crate::house::seller::Said, next: &str) {
        let f = crate::house::shown::said::face(crate::lang::lang(), s, next);
        if f.bad {
            states::err_box(ui, id, &f.head, &f.next, &crate::house::i18n::t(crate::house::i18n::Key::U3RawError), &f.detail);
            return;
        }
        states::okline(ui, Mark::Ok, &f.head);
        if !f.raw.is_empty() {
            fold::fold(ui, &format!("{id}-raw"), &crate::house::i18n::t(crate::house::i18n::Key::ToastDetail), |ui| {
                for r in &f.raw {
                    ui.add(egui::Label::new(egui::RichText::new(r).font(Type::Mono.font()).color(c(C::Ink2))).selectable(true).wrap());
                }
            });
        }
    }
}

impl Win {
    pub(in crate::window) fn house_layers(&mut self, ctx: &egui::Context) {
        self.shell.desk.focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        let acting = self.shell.sheet_acting();
        ctx.data_mut(|d| d.insert_temp(egui::Id::new(SHEET_ACTING), acting));
        self.door_ask_modal(ctx);
        self.time_ask_modal(ctx);
    }

    fn door_ask_modal(&mut self, ctx: &egui::Context) {
        let t = |k: crate::house::i18n::Key| crate::house::i18n::t(k);
        let Some(q) = crate::house::approve::awaiting(&self.shell).cloned() else { return };
        if !self.shell.vault.absent() && crate::window::chrome::chord(ctx, egui::Key::L) {
            self.lock_now(eravon_ui::motion::now(ctx));
            return;
        }
        let flags = q.args.iter().map(|(k, v)| format!("--{k} {v}")).collect::<Vec<_>>().join("\n");
        let message = q.verb.contains("-message-");
        let judge_named = {
            let arg = |k: &str| q.args.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
            let inst = arg("instance").unwrap_or_default();
            let p = &self.shell.desk.post;
            p.lines.as_ref().and_then(|r| r.as_ref().ok()).filter(|_| p.instance.eq_ignore_ascii_case(&inst)).and_then(|l| crate::house::post::rows::list(l, "members").iter().filter(|m| crate::house::post::rows::text(m, "seat") == "judge").last().map(|m| {
                let label = crate::house::post::rows::text(m, "label");
                if label.is_empty() { eravon_orders::table::short(&crate::house::post::rows::text(m, "address")) } else { label }
            }))
        };
        let goods = q.args.iter().find(|(n, _)| n == "instance").and_then(|(_, i)| crate::house::post::page::goods_of(&self.shell, i));
        let (_, go, back) = Self::sheet_with(ctx, "door-ask", eravon_ui::metrics::MODAL_W, |ui, keys| {
            Self::sheet_head(ui, &t(crate::house::i18n::Key::DoorAskTitle), &if message { t(crate::house::i18n::Key::MsgAgentSub) } else { String::new() });
            let mut rows: Vec<(String, Val)> = vec![(t(crate::house::i18n::Key::DoorAskVerb), if message { Val::text(t(crate::house::i18n::Key::MsgAgentVerb)) } else { Val::mono(q.verb.clone()) })];
            if message {
                rows = crate::house::post::words::agent_rows(&q.args, goods.as_deref(), judge_named.as_deref()).into_iter().map(|(k, v, mono)| (k, if mono { Val::mono(v) } else { Val::text(v) })).collect();
            } else {
                let card = crate::house::shown::swap::card_rows(&self.shell, crate::lang::lang(), &q.verb, &q.args);
                let none = card.is_empty();
                rows.extend(card.into_iter().map(|(k, v)| (k, Val::text(v))));
                if none {
                    rows.push((t(crate::house::i18n::Key::DoorAskFlags), Val::mono(flags.clone())));
                }
            }
            let rows: Vec<(&str, Val)> = rows.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
            details_list(ui, "door-ask-details", &rows);
            Self::sheet_keys(keys, &t(crate::house::i18n::Key::DoorAskDecline), Some((&t(crate::house::i18n::Key::DoorAskApprove), Role::Commit, true)));
        });
        if go {
            self.step(Step::DoorApprove, &[]);
        } else if back {
            self.step(Step::DoorDecline, &[]);
        }
    }

    fn time_ask_modal(&mut self, ctx: &egui::Context) {
        let t = |k: crate::house::i18n::Key| crate::house::i18n::t(k);
        let d = &self.shell.desk.sh;
        let say = [d.seller.goods.as_ref().and_then(|x| x.ask.clone()), d.seller.orders.as_ref().and_then(|x| x.open.ask.clone()), d.buyer_orders.as_ref().and_then(|x| x.ask.clone()), d.paylink.as_ref().and_then(|x| x.ask.clone())]
            .into_iter()
            .flatten()
            .next()
            .map(|a| a.say);
        let Some(say) = say else { return };
        use crate::task::Kind;
        if [Kind::Goods, Kind::Orders, Kind::Bo, Kind::PayLink].into_iter().any(|k| self.shell.key_busy(k, Step::TimeAsk)) {
            return;
        }
        let (_, go, back) = Self::sheet_with(ctx, "time-ask", eravon_ui::metrics::MODAL_W, |ui, keys| {
            Self::sheet_head(ui, &t(crate::house::i18n::Key::SetCoTime), "");
            ui.add_space(eravon_ui::metrics::CARD_GAP);
            states::note_box(ui, &say);
            Self::sheet_keys(keys, &t(crate::house::i18n::Key::CfBack), Some((&t(crate::house::i18n::Key::AskGo), Role::Commit, true)));
        });
        if go || back {
            self.step(Step::TimeAsk, &[("v", if go { "go" } else { "cancel" })]);
        }
    }
}

pub fn form_answer() -> eravon_literals::json::Out {
    use eravon_literals::json::Out;
    use eravon_ui::report;
    let num = |v: f32| Out::S(if (v - v.round()).abs() < f32::EPSILON { format!("{}", v as i64) } else { format!("{v}") });
    let rows = |t: Vec<(&'static str, f32)>| {
        Out::O(t.into_iter().map(|(k, v)| (k, num(v))).collect::<Vec<_>>())
    };
    let ctx = egui::Context::default();
    eravon_ui::skin::apply(&ctx);
    Out::O(vec![
        ("floorOk", Out::B(report::floor_ok(&ctx))),
        ("form", rows(report::metrics_rows())),
        (
            "frames",
            Out::O(
                eravon_ui::frames::read_all()
                    .into_iter()
                    .map(|(k, r)| {
                        let v = match r {
                            eravon_ui::frames::Reading::Nums(v) => Out::A(v.into_iter().map(num).collect()),
                            eravon_ui::frames::Reading::Words(v) => Out::A(v.into_iter().map(Out::S).collect()),
                            eravon_ui::frames::Reading::Flags(v) => Out::O(v.into_iter().map(|(k, b)| (k, Out::B(b))).collect()),
                        };
                        (k, v)
                    })
                    .collect::<Vec<_>>(),
            ),
        ),
        ("installed", rows(report::installed_rows(&ctx))),
        ("ok", Out::B(true)),
    ])
}

pub fn shell_headless() -> crate::shell::Shell {
    let ctx = egui::Context::default();
    crate::shell::Shell::boot(eravon_ui::skin::dress(&ctx))
}

pub(super) use crate::house::shown::order::{unread, unread_word};

pub(super) fn money_tile(ui: &egui::Ui, title: &str, amounts: &[(String, String)]) -> (String, String) {
    let room = ui.available_width() - 2.0 * eravon_ui::tokens::CARD_PAD_X;
    let fits = |s: &str| eravon_ui::width::elide_to(ui, s, eravon_ui::tokens::Type::Figure.font(), room) == s;
    let whole = |(f, u): &(String, String)| if u.is_empty() { f.clone() } else { format!("{f} {u}") };
    let all: Vec<String> = amounts.iter().map(whole).collect();
    match amounts {
        [] => (title.to_string(), String::new()),
        [one] if !fits(&all[0]) && !one.1.is_empty() => (format!("{title} · {}", one.1), one.0.clone()),
        [_] => (title.to_string(), all[0].clone()),
        _ => {
            let every = all.join(" · ");
            let shown = if fits(&every) { None } else { (1..all.len()).rev().map(|n| format!("{} · …", all[..n].join(" · "))).find(|s| fits(s)) };
            (title.to_string(), shown.unwrap_or(every))
        }
    }
}

pub(super) fn unread_block(ui: &mut egui::Ui, syncing: bool, widths: &[f32]) {
    if syncing {
        eravon_ui::states::skeleton_lines(ui, widths);
    } else {
        eravon_ui::states::hint(ui, &unread_word(false));
    }
}

#[cfg(test)]
mod money_tile_tests {
    use eravon_ui::egui;
    fn laid(w: f32, amounts: &[(&str, &str)]) -> (String, String) {
        let ctx = egui::Context::default();
        let _ = eravon_ui::skin::dress(&ctx);
        let amounts: Vec<(String, String)> = amounts.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        let mut out = (String::new(), String::new());
        for _ in 0..2 {
            let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0))), ..Default::default() };
            #[allow(deprecated)]
            let _ = ctx.run(raw, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.allocate_ui(egui::vec2(w, 100.0), |ui| out = super::money_tile(ui, "余额", &amounts));
                });
            });
        }
        out
    }

    #[test]
    fn a_short_token_name_is_never_cut_again_by_the_tile() {
        let unit = "未登载 0xdc64…f6c9";
        assert_eq!(laid(640.0, &[("12.5", unit)]), ("余额".to_string(), format!("12.5 {unit}")), "with room, beside its figure");
        let (title, figure) = laid(180.0, &[("12.5", unit)]);
        assert_eq!((title.as_str(), figure.as_str()), (format!("余额 · {unit}").as_str(), "12.5"), "without, up beside the title");
        let many = [("12.5 USDC", ""), ("3 DAI", ""), ("1000 USDT", ""), ("7 EURC", "")];
        let (title, figure) = laid(260.0, &many);
        assert_eq!(title, "余额");
        let shown: Vec<&str> = figure.split(" · ").collect();
        assert_eq!(shown.last(), Some(&"…"), "fewer shown, said: {figure}");
        assert!(shown[..shown.len() - 1].iter().all(|x| many.iter().any(|(m, _)| m == x)), "each shown amount whole: {figure}");
        assert_eq!(laid(900.0, &many).1, "12.5 USDC · 3 DAI · 1000 USDT · 7 EURC", "with room, every one");
    }
}

const HERO_TOP: i8 = 2;
const HERO_TITLE_H: f32 = tk::S6;

pub(super) fn hero_pill(words: &str, tone: eravon_ui::palette::Tone) -> card::HeroPill {
    card::HeroPill { words: words.to_string(), tone, live: false }
}

pub(in crate::window) fn notice_tone(t: crate::house::seller::Tone) -> Tone {
    match t {
        crate::house::seller::Tone::Bad => Tone::Bad,
        crate::house::seller::Tone::Ok | crate::house::seller::Tone::Note => Tone::Note,
    }
}

pub(in crate::window) fn cli_anchor_seg(ui: &mut egui::Ui, machine: &crate::machine::Machine, cells: &[seg::Cell], cur: usize) -> Option<usize> {
    let live = eravon_cli::home::anchor_live(machine);
    let r = ui.add_enabled_ui(live, |ui| seg::seg(ui, "set-cli-anchor", cells, cur));
    if !live {
        r.response.on_disabled_hover_text(t(Key::SetCliAnchorGrey));
    }
    r.inner.filter(|_| live)
}
