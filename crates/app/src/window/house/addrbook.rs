use super::*;
use crate::house::addrbook::{Form, Mode};
use crate::house::i18n::Key;

fn t(k: Key) -> String {
    crate::house::i18n::get(crate::lang::lang(), k).0
}

fn short(a: &str) -> String {
    eravon_orders::table::short(a)
}

pub(in crate::window) enum BookWrite {
    Add { to: String, label: String },
    Readdress { was: String, to: String },
    Rename { to: String, label: String },
    Remove { to: String },
    Party { instance: String, address: String, label: String },
}

impl Win {
    pub(super) fn addrbook_page(&mut self, ui: &mut egui::Ui) {
        let mut q = self.shell.desk.book_q.clone();
        let hint = t(Key::BookSearchHint);
        if input::search(ui, &mut q, &hint, ui.available_width()).changed() {
            self.shell.desk.book_q = q.clone();
        }
        ui.add_space(eravon_ui::metrics::CARD_GAP);
        let Some(b) = self.own_book() else {
            Self::home_skeleton(ui, 0);
            return;
        };
        match &b.entries {
            Some(Err((n, d))) => states::err_box(ui, "addrbook", &crate::house::refusal::line(crate::lang::lang(), n, d), "", &t(Key::U3RawError), &crate::house::shown::said::raw_of(n, d)),
            _ => {
                let hits = b.hits(&q);
                let heads = [t(Key::BookColName), t(Key::Address)];
                let cols = [table::col(&heads[0], eravon_ui::house::REST), table::col(&heads[1], table::Col::Auto { min: eravon_ui::house::COL_WHO, max: f32::MAX }), table::CHEV];
                let make = |i: usize| {
                    let h = &hits[i];
                    let name = match h.orders.first() {
                        Some(o) => table::Cell::Two(h.entry.label.clone(), crate::fill!(Key::BookRelated; o.number.clone())),
                        None => table::Cell::Text(h.entry.label.clone()),
                    };
                    table::Row { cells: vec![name, table::Cell::Mono(short(&h.entry.address)), table::Cell::Chev], click: true, gone: false, on: false }
                };
                let empty = t(if q.trim().is_empty() { Key::HomeNone } else { Key::OrdersNoHit });
                if let Some(i) = (!self.own_book_none_yet(ui, hits.len())).then(|| table::table_with(ui, "addrbook", table::Spec::new(&cols, self.shell.desk.rows_gen).head(true).empty(&empty), hits.len(), make)).and_then(|h| h.clicked) {
                    let e = &hits[i].entry;
                    self.shell.desk.book_bad = None;
                    self.shell.desk.book_form = Some(Form::of(Mode::Edit(e.address.clone()), &e.label));
                }
            }
        }
    }

    pub(super) fn addrbook_add_key(&mut self, ui: &mut egui::Ui) {
        if key::key(ui, &t(Key::BookAdd), Role::Primary, true).clicked() {
            self.shell.desk.book_bad = None;
            self.shell.desk.book_form = Some(Form::of(Mode::Add, ""));
        }
    }

    fn bad_on(&self, field_name: &str) -> Option<String> {
        self.shell.desk.book_bad.as_ref().filter(|(f, ..)| f == field_name).map(|(_, _, said)| said.clone())
    }

    pub(super) fn book_sheet(&mut self, ctx: &egui::Context) {
        let Some(mut form) = self.shell.desk.book_form.clone() else { return };
        if matches!(form.mode, Mode::Party(_)) {
            self.party_sheet(ctx, form);
            return;
        }
        let cancel = t(Key::CfBack);
        let save = t(Key::ReadNetSave);
        let (bad_address, bad_label) = (self.bad_on("address"), self.bad_on("label"));
        let (body, hit, back) = match form.mode.clone() {
            Mode::Add | Mode::Readdress(_) => {
                let readdress = match &form.mode {
                    Mode::Readdress(a) => Some(a.clone()),
                    _ => None,
                };
                let title = if readdress.is_some() { form.label.clone() } else { t(Key::BookAdd) };
                Self::sheet_pick(ctx, "book-form", eravon_ui::metrics::MODAL_W, |ui, keys| {
                    Self::sheet_head(ui, &title, "");
                    if readdress.is_none() {
                        field(ui, &t(Key::BookColName), None, |ui| {
                            input::field(ui, &mut form.label, "", ui.available_width(), input::Look { bad: bad_label.is_some(), ..input::Look::default() });
                            if let Some(s) = &bad_label {
                                states::hint_ex(ui, s, true);
                            }
                        });
                    }
                    field(ui, &t(Key::Address), None, |ui| {
                        input::field(ui, &mut form.to, "0x…", ui.available_width(), input::Look { mono: true, bad: bad_address.is_some(), ..input::Look::default() });
                        if let Some(s) = &bad_address {
                            states::hint_ex(ui, s, true);
                        }
                    });
                    if readdress.is_some() {
                        sheet::foot_note(ui, &t(Key::BookReaddressNote));
                    }
                    let ready = !form.to.trim().is_empty() && (readdress.is_some() || !form.label.trim().is_empty());
                    Self::sheet_keys_sides(keys, "", &[(&save, Role::Primary, ready)], &[(&cancel, Role::Secondary, true)]);
                })
            }
            Mode::Edit(address) => {
                let empty = form.label.trim().is_empty();
                let (del, readdr) = (t(Key::SetRemove), t(Key::SetCoChange));
                Self::sheet_pick(ctx, "book-form", eravon_ui::metrics::MODAL_W, |ui, keys| {
                    Self::sheet_head(ui, &t(Key::CandsRename), "");
                    field(ui, &t(Key::BookColName), None, |ui| {
                        input::field(ui, &mut form.label, "", ui.available_width(), input::Look { bad: empty, ..input::Look::default() });
                        if empty {
                            states::hint_ex(ui, &t(Key::ErrECANDSLABEL), true);
                        }
                    });
                    let copied = card::form(ui, |ui, f| f.info(ui, &t(Key::Address), card::Show::Copy(&address)));
                    tell_copied(ui.ctx(), copied);
                    Self::sheet_keys_sides(keys, "", &[(&save, Role::Primary, !empty), (&readdr, Role::Secondary, true), (&del, Role::Danger, true)], &[(&cancel, Role::Secondary, true)]);
                })
            }
            Mode::Delete(address) => {
                let del = t(Key::SetRemove);
                Self::sheet_pick(ctx, "book-form", eravon_ui::metrics::MODAL_W, |ui, keys| {
                    Self::sheet_head(ui, &t(Key::BookDeleteTitle), &t(Key::GoodsDeleteSub));
                    kv::kv(ui, &[(&t(Key::BookColName), kv::Val::Text(form.label.clone())), (&t(Key::Address), kv::Val::Mono(address.clone()))]);
                    Self::sheet_keys_sides(keys, "", &[(&del, Role::Danger, true)], &[(&cancel, Role::Secondary, true)]);
                })
            }
            Mode::Party(_) => return,
        };
        let _ = body;
        let mode = form.mode.clone();
        let n = match mode {
            Mode::Edit(_) => 3,
            _ => 1,
        };
        if back || hit == Some(n) {
            self.shell.desk.book_form = None;
            self.shell.desk.book_bad = None;
            return;
        }
        self.shell.desk.book_form = Some(form.clone());
        match (mode, hit) {
            (Mode::Add, Some(0)) => self.own_book_write(BookWrite::Add { to: form.to.trim().to_string(), label: form.label.trim().to_string() }),
            (Mode::Readdress(was), Some(0)) => self.own_book_write(BookWrite::Readdress { was, to: form.to.trim().to_string() }),
            (Mode::Edit(a), Some(0)) => self.own_book_write(BookWrite::Rename { to: a, label: form.label.trim().to_string() }),
            (Mode::Edit(a), Some(1)) => {
                self.shell.desk.book_bad = None;
                self.shell.desk.book_form = Some(Form::of(Mode::Readdress(a), &form.label));
            }
            (Mode::Edit(a), Some(2)) => self.shell.desk.book_form = Some(Form::of(Mode::Delete(a), &form.label)),
            (Mode::Delete(a), Some(0)) => self.own_book_write(BookWrite::Remove { to: a }),
            _ => {}
        }
    }

    pub(super) fn party_open(&mut self, address: &str, label: &str) {
        self.shell.desk.book_bad = None;
        self.shell.desk.book_form = Some(Form::of(Mode::Party(address.to_string()), label));
    }

    pub(super) fn party_row(ui: &mut egui::Ui, f: &mut card::Form, title: &str, address: &str, label: &str) -> bool {
        let unnamed = t(Key::OrdersNoLabel);
        let (name, ink) = if label.trim().is_empty() { (unnamed.as_str(), C::Ink3) } else { (label, C::Ink) };
        let mut copy = false;
        let resp = f.row_with(ui, None, title, "", card::Value::Nav, |ui| {
            let a = ui.add(egui::Label::new(egui::RichText::new(short(address)).font(Type::MonoSmall.font()).color(c(C::Ink3))).sense(egui::Sense::click()));
            let a = a.on_hover_cursor(egui::CursorIcon::PointingHand);
            if a.clicked() {
                copy = true;
            }
            ui.label(egui::RichText::new(name).color(c(ink)));
        });
        if copy {
            ui.ctx().copy_text(address.to_string());
            tell_copied(ui.ctx(), Some(address.to_string()));
            return false;
        }
        resp.clicked()
    }

    fn party_sheet(&mut self, ctx: &egui::Context, mut form: Form) {
        let Mode::Party(address) = form.mode.clone() else { return };
        let instance = self.own_book_party();
        let (cancel, save) = (t(Key::CfBack), t(Key::ReadNetSave));
        let (_, go, back) = Self::sheet_with(ctx, "book-party", eravon_ui::metrics::MODAL_W, |ui, keys| {
            Self::sheet_head(ui, &t(Key::CandsRename), "");
            let copied = card::form(ui, |ui, f| f.info(ui, &t(Key::Address), card::Show::Copy(&address)));
            tell_copied(ui.ctx(), copied);
            field(ui, &t(Key::OrdersLabelHint), None, |ui| {
                input::line(ui, &mut form.label, "");
            });
            sheet::foot_note(ui, &t(Key::BookPartyNote));
            Self::sheet_keys(keys, &cancel, Some((&save, Role::Primary, instance.is_some())));
        });
        if back {
            self.shell.desk.book_form = None;
            return;
        }
        self.shell.desk.book_form = Some(form.clone());
        if let (true, Some(i)) = (go, instance) {
            self.own_book_write(BookWrite::Party { instance: i, address, label: form.label.trim().to_string() });
        }
    }
}
