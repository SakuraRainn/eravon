use crate::house::act::{Act, Said};
use crate::house::action::Action as Step;
use crate::house::i18n::Key;
use crate::house::shell::{Seat, Toast};
use crate::house::seller::Tone;
use crate::shell::Shell;

pub(super) fn run(sh: &mut Shell, a: &Act) -> Option<Said> {
    (a.step == Step::TermsExport).then(|| export(sh, a))
}

fn open_order(sh: &Shell) -> Result<(String, u64), String> {
    let first = || format!("E_ORDERS_NONE:{}", crate::house::i18n::t(Key::BoOpenFirst));
    match sh.desk.seat() {
        Seat::Seller => {
            let o = sh.desk.sh.seller.orders.as_ref().ok_or_else(first)?;
            let sel = o.sel.clone().ok_or_else(first)?;
            Ok((sel, o.chain()))
        }
        Seat::Buyer => {
            let b = sh.desk.sh.buyer_orders.as_ref().and_then(|b| b.open.as_ref()).ok_or_else(first)?;
            Ok((b.instance.clone(), b.chain.unwrap_or_else(|| crate::house::coin::home(&sh.settings))))
        }
    }
}

fn export(sh: &mut Shell, a: &Act) -> Said {
    let dir = a.arg("dir")?;
    let (instance, chain) = open_order(sh)?;
    let (data, addr) = (sh.desk.data.clone(), sh.desk.addr.clone());
    let place = eravon_cli::deskops::terms::Place::Folder(dir);
    let got = eravon_watch::wire_parts(&data, &addr, chain)
        .map_err(|(n, d)| eravon_cli::fault::Fault::Down { layer: "A3", token: n, why: d })
        .and_then(|(t, table)| eravon_cli::deskops::terms::export(&t, &table, &eravon_cli::deskops::terms::Asked::Order(instance.clone()), &place));
    let t = |k: Key| crate::house::i18n::t(k);
    let said = match got {
        Ok(x) => {
            sh.desk.sh.toast(Toast { tone: Tone::Ok, head: t(Key::TermsExported), next: crate::fill!(Key::TermsExportedAt; x.out.clone()), detail: None });
            Ok(format!("{} · {}", t(Key::TermsExported), x.out))
        }
        Err(e) => {
            let (name, detail) = (e.name().to_string(), e.detail());
            let head = crate::house::refusal::line(crate::lang::lang(), &name, &detail);
            let next = crate::house::refusal::next(crate::lang::lang(), &name).unwrap_or_default();
            sh.desk.sh.toast(Toast { tone: Tone::Bad, head, next, detail: Some(format!("{name} · {detail}")) });
            Err(format!("{name}:{detail}"))
        }
    };
    sh.desk.tr.push(a.step, eravon_literals::trace::Feature::A3, instance);
    said
}
