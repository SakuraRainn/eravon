use super::*;
use crate::house::action::Action as Step;
use eravon_ui::sheetparts as parts;

pub(in crate::window) fn choice_row(ui: &mut egui::Ui, f: &mut card::Form, salt: &str, title: &str, sub: &str, on: bool) -> bool {
    let (resp, _) = f.line(ui, None, title, sub, false, false, c(C::Ink), |ui| parts::radio(ui, salt, on));
    let hit = ui.interact(resp.rect, egui::Id::new(("eravon-wiz-choice", salt)), egui::Sense::click());
    let pressed = hit.clicked();
    let _ = hit.on_hover_cursor(egui::CursorIcon::PointingHand);
    pressed
}


#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::window) enum Pick {
    Main,
    Custom,
    Test,
}

impl Win {
    fn wiz_held(&self) -> Pick {
        let s = &self.shell.settings;
        if self.shell.home.is_none() {
            return Pick::Main;
        }
        if s.test_mode() {
            Pick::Test
        } else if eravon_literals::constants::network_of(crate::house::coin::home(s)).is_some() {
            Pick::Main
        } else {
            Pick::Custom
        }
    }

    pub(in crate::window) fn wiz_pick(&self) -> Pick {
        let d = &self.shell.desk;
        if d.wiz_test {
            Pick::Test
        } else if d.wiz_custom {
            Pick::Custom
        } else if d.wiz_chain == Some(eravon_vault::chains::Ground::Factory) {
            Pick::Main
        } else if d.wiz_chain.is_some() {
            Pick::Custom
        } else {
            self.wiz_held()
        }
    }

    fn wiz_custom_open(&mut self) {
        self.ux.wiz_own_page = true;
        self.ux.wiz_asked = false;
        self.ux.wiz_trouble = None;
        self.ux.wiz_empty.clear();
        self.ux.wiz_tab = 0;
        let s = &self.shell.settings;
        let own = eravon_vault::chains::home_record(s).filter(|c| eravon_literals::constants::network_of(c.chain_id).is_none() && !s.test_mode());
        let cells = match own {
            Some(c) => {
                let mut cells = eravon_vault::chains::blank_cells();
                cells[eravon_vault::chains::CELL_NAME] = c.name.clone().unwrap_or_default();
                cells[eravon_vault::chains::CELL_CHAIN] = c.chain_id.to_string();
                cells[eravon_vault::chains::CELL_FROM] = c.from_block.to_string();
                cells[eravon_vault::chains::CELL_NODES] = c.nodes.join("\n");
                cells[eravon_vault::chains::CELL_INDEXES] = c.log_indexes.join(" ");
                cells[eravon_vault::chains::CELL_TOKEN] = eravon_vault::tokens::on_chain(&eravon_vault::tokens::list(&self.shell.desk.data), c.chain_id).first().map(|r| r.address.clone()).unwrap_or_default();
                crate::own::index_by_hand(&mut cells, "");
                cells
            }
            None => eravon_vault::chains::blank_cells(),
        };
        self.chain_cells_put(super::super::chainpages::CellsAt::Wizard, cells);
    }

    pub(in crate::window) fn house_wiz_network(&mut self, ui: &mut egui::Ui) {
        if self.ux.wiz_own_page {
            let tabs = vec![t(Key::SetTokensCustom).to_string()];
            let checking = self.own_chain_checking();
            let trouble = self.ux.wiz_trouble.clone();
            let o = self.chain_cells(ui, super::super::chainpages::CellsAt::Wizard, &tabs, 0, checking, trouble.as_ref());
            if o.changed {
                self.ux.wiz_trouble = None;
                self.ux.wiz_empty.clear();
            }
            self.first_said(ui);
            return;
        }
        let pick = self.wiz_pick();
        let rows = [t(Key::ChainFactoryPick).to_string(), t(Key::SetTokensCustom).to_string()];
        let at = usize::from(pick == Pick::Custom);
        let sub = if pick == Pick::Test { t(Key::ChainSepoliaFull) } else { "" };
        match self.chain_pick(ui, &rows, at, pick == Pick::Test, sub) {
            Some(super::super::chainpages::PickHit::Row(i)) => {
                self.shell.desk.wiz_test = false;
                self.shell.desk.wiz_custom = i == 1;
                if i == 0 {
                    self.shell.desk.wiz_chain = Some(eravon_vault::chains::Ground::Factory);
                }
            }
            Some(super::super::chainpages::PickHit::Test(on)) => {
                self.shell.desk.wiz_test = on;
                self.shell.desk.wiz_custom = false;
                if !on {
                    self.shell.desk.wiz_chain = Some(eravon_vault::chains::Ground::Factory);
                }
            }
            None => {}
        }
        self.first_said(ui);
    }

    fn wiz_network_go(&mut self) {
        let landed = match self.wiz_pick() {
            Pick::Custom => return self.wiz_custom_open(),
            Pick::Test => self.stepped(Step::Network, &[("test", "on")]),
            Pick::Main => self.stepped(Step::Network, &[]),
        };
        self.ux.wiz_asked = landed;
    }

    pub(in crate::window) fn house_wiz_network_keys(&mut self, ui: &mut egui::Ui) {
        if self.ux.wiz_own_page {
            let checking = self.own_chain_checking();
            let failed = self.chain_marks(super::super::chainpages::CellsAt::Wizard).is_some_and(|m| m.iter().any(Option::is_some));
            let phase = if checking { Phase::Busy { frac: None } } else { Phase::Idle };
            if key::show(ui, key::Key::new(t(Key::WizardNext), Role::Primary).enabled(crate::chainpages::may_next(failed, checking)).phase(phase)).clicked() {
                let empty = self.own_chain_wanted(&self.typed.wiz_cells);
                if !empty.is_empty() {
                    self.ux.wiz_empty = empty;
                    return;
                }
                let a = Action::ChooseChain { cells: self.typed.wiz_cells.clone() };
                match self.act(a, self.ux.now) {
                    Applied::Started(_) => self.ux.wiz_asked = true,
                    Applied::Trouble(f) => self.ux.wiz_trouble = Some(f),
                    _ => {}
                }
            }
            return;
        }
        if page::Page::new().primary_with(ui, &crate::house::i18n::t(crate::house::i18n::Key::WizardNext), !self.shell.tasks.in_flight(crate::task::Kind::First)).1.clicked() {
            self.wiz_network_go();
        }
    }

    pub(in crate::window) fn house_wiz_role(&mut self, ui: &mut egui::Ui) {
        use crate::house::i18n::Key;
        let waiting = !self.shell.desk.pending_url.is_empty();
        let now = self.shell.desk.wiz_role.unwrap_or(if waiting { crate::house::shell::Seat::Buyer } else { self.shell.desk.seat() });
        let word = |k: Key| crate::house::i18n::get(crate::lang::lang(), k).0;
        let mut chose = None;
        eravon_ui::fields::rows(ui, |ui, f| {
            for (key, seat) in [(Key::IdSeatAuthor, crate::house::shell::Seat::Seller), (Key::IdSeatGrantee, crate::house::shell::Seat::Buyer)] {
                if choice_row(ui, f, &format!("wiz-role-{}", seat.name()), &word(key), "", now == seat) {
                    chose = Some(seat);
                }
            }
        });
        if let Some(seat) = chose {
            self.shell.desk.wiz_role = Some(seat);
        }
        self.first_said(ui);
    }

    pub(in crate::window) fn house_wiz_card(&mut self, ui: &mut egui::Ui, st: &mut eravon_ui::fields::Stack, s: crate::nav::SeatStep, role: crate::roles::Role) {
        match s {
            crate::nav::SeatStep::Network => self.house_wiz_network(ui),
            crate::nav::SeatStep::Role => self.house_wiz_role(ui),
            crate::nav::SeatStep::Tail => self.house_wiz_tail(ui, st, role),
        }
    }

    pub(in crate::window) fn own_wiz_card(&mut self, ui: &mut egui::Ui, st: &mut eravon_ui::fields::Stack, o: crate::own::OwnStep, now: f64) {
        let _ = now;
        let role = self.shell.settings.role;
        self.house_wiz_card(ui, st, o, role);
    }

    pub(in crate::window) fn own_wiz_keys(&mut self, ui: &mut egui::Ui, o: crate::own::OwnStep) -> (Option<Action>, bool) {
        let role = self.shell.settings.role;
        self.house_wiz_keys(ui, o, role);
        (None, false)
    }

    pub(in crate::window) fn own_wiz_next(&mut self, o: crate::own::OwnStep) -> (Option<Action>, bool) {
        if o != crate::nav::SeatStep::Network {
            return (None, true);
        }
        if self.wiz_landed() {
            return (None, true);
        }
        self.wiz_network_go();
        (None, false)
    }

    fn wiz_landed(&self) -> bool {
        let shown = self.wiz_pick();
        shown == self.wiz_held() && !(shown == Pick::Custom && self.shell.desk.wiz_custom)
    }

    pub(in crate::window) fn own_wiz_readable(&self, o: crate::own::OwnStep) -> bool {
        o == crate::nav::SeatStep::Network
    }

    pub(in crate::window) fn own_wiz_made(&self, o: crate::own::OwnStep) -> Option<(Key, String)> {
        if o != crate::nav::SeatStep::Tail || self.shell.settings.role == crate::roles::Role::Grantee {
            return None;
        }
        let payout = Some(self.shell.desk.ready.payout.clone()).filter(|p| !p.is_empty())?;
        Some((crate::house::i18n::Key::SetPayout, payout))
    }

    pub(in crate::window) fn own_wiz_turn(&mut self, ctx: &egui::Context, step: crate::nav::Step, done: bool, now: f64) -> bool {
        let _ = (ctx, done, now);
        if step != crate::nav::Step::Own(crate::nav::SeatStep::Network) || !self.ux.wiz_asked || self.own_chain_checking() {
            return false;
        }
        self.ux.wiz_asked = false;
        if !self.ux.wiz_own_page {
            return self.wiz_landed();
        }
        let cells = self.typed.wiz_cells.clone();
        if self.shell.wiz_chain_landed(&cells) {
            self.ux.wiz_own_page = false;
            return true;
        }
        false
    }

    pub(in crate::window) fn house_wiz_keys(&mut self, ui: &mut egui::Ui, s: crate::nav::SeatStep, role: crate::roles::Role) {
        match s {
            crate::nav::SeatStep::Network => self.house_wiz_network_keys(ui),
            crate::nav::SeatStep::Role => self.house_wiz_role_keys(ui),
            crate::nav::SeatStep::Tail => self.house_wiz_tail_keys(ui, role),
        }
    }

    pub(in crate::window) fn house_wiz_role_keys(&mut self, ui: &mut egui::Ui) {
        let waiting = !self.shell.desk.pending_url.is_empty();
        let seat = self.shell.desk.wiz_role.unwrap_or(if waiting { crate::house::shell::Seat::Buyer } else { self.shell.desk.seat() });
        if page::Page::new().primary_with(ui, &crate::house::i18n::t(crate::house::i18n::Key::WizardNext), !self.shell.key_busy(crate::task::Kind::First, Step::Role)).1.clicked() {
            self.step(Step::Role, &[("to", seat.name())]);
        }
    }

    pub(in crate::window) fn house_wiz_tail(&mut self, ui: &mut egui::Ui, st: &mut eravon_ui::fields::Stack, _role: crate::roles::Role) {
        let data = self.shell.desk.data.clone();
        let f = self.shell.desk.first.get_or_insert_with(|| crate::house::first::First::new(&data));
        let (mut v, mut again, mut own) = (f.payout.clone(), f.again.clone(), f.own);
        let look = eravon_ui::fields::Look { read_only: own, ..eravon_ui::fields::Look::default() };
        ui.add_enabled_ui(!own, |ui| {
            st.field(ui, &crate::house::i18n::t(crate::house::i18n::Key::SetPayout), None, None, |ui, w| eravon_ui::fields::line(ui, &mut v, crate::house::seam::PAYOUT_PLACEHOLDER, w, look));
            st.field(ui, &crate::house::i18n::t(crate::house::i18n::Key::SetAgain), None, None, |ui, w| eravon_ui::fields::line(ui, &mut again, crate::house::seam::PAYOUT_PLACEHOLDER, w, look));
        });
        if eravon_ui::toggle::toggle(ui, &mut own, &crate::house::i18n::t(crate::house::i18n::Key::WlPayoutOwn), "", true) {
            f.set_own(own);
        }
        if v != f.payout {
            f.set_payout(&v);
        }
        if again != f.again {
            f.set_again(&again);
        }
        self.first_said(ui);
    }

    pub(in crate::window) fn house_wiz_tail_keys(&mut self, ui: &mut egui::Ui, _role: crate::roles::Role) {
        let busy = self.shell.key_busy(crate::task::Kind::First, Step::Payout);
        let filled = self.shell.desk.first.as_ref().is_some_and(crate::house::first::First::ready);
        if page::Page::new().primary_with(ui, &crate::house::i18n::t(crate::house::i18n::Key::WizardNext), filled && !busy).1.clicked() {
            self.step(Step::Payout, &[]);
        }
    }

    fn first_said(&mut self, ui: &mut egui::Ui) {
        let says = self.shell.desk.first.as_ref().map(|f| f.line(crate::lang::lang())).unwrap_or_default();
        if !says.is_empty() {
            states::err_box(ui, "wiz-house", &says, "", "", "");
        }
        if self.first_busy() {
            let line = crate::house::i18n::t(crate::house::i18n::Key::VaultBusy);
            ui.vertical_centered(|ui| {
                eravon_ui::mark::mark_line(ui, eravon_ui::mark::Mark::Busy, &line, eravon_ui::tokens::Type::Small, c(C::Ink2));
            });
        }
    }

    pub(super) fn first_busy(&self) -> bool {
        self.shell.house_in_flight(crate::task::Kind::First)
    }
}
