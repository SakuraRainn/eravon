use eravon_literals::json::Out;

use super::face::{obj, opt, pairs, s};
use crate::house::i18n::{filln, get, Key, Lang};

fn w(lang: Lang, k: Key) -> String {
    get(lang, k).0
}

pub fn what_word(lang: Lang, what: &str) -> String {
    use eravon_watch::send::{PENDING_DEPLOY, PENDING_EXPIRE, PENDING_INIT};
    w(
        lang,
        match what {
            PENDING_DEPLOY => Key::OrdersPendingDeploy,
            PENDING_INIT => Key::DoingOpenCase,
            PENDING_EXPIRE => Key::BoActExpire,
            _ => Key::SendTx,
        },
    )
}

pub fn waiting_line(lang: Lang, n: usize) -> Option<String> {
    (n > 0).then(|| crate::house::i18n::filln_in(lang, Key::QueueWaitingN, &[&n.to_string()]))
}

pub fn shown(sh: &crate::shell::Shell) -> Vec<(&'static str, Out)> {
    let lang = crate::lang::lang();
    let Some(v) = sh.desk.sh.queue.as_ref() else { return vec![("state", s("loading"))] };
    let err = |(n, d): &(String, String)| obj(vec![("head", s(crate::house::refusal::line(lang, n, d))), ("next", s(String::new())), ("raw", s(super::said::raw_of(n, d))), ("rawTitle", s(w(lang, Key::U3RawError)))]);
    let chain_said = |c: u64| crate::house::coin::chain_name(c, sh.settings.chain(c).and_then(|x| x.name.as_deref()));
    let direct = v.direct.as_ref().and_then(|d| d.as_ref().ok()).cloned().unwrap_or_default();
    let orders = v.orders.as_ref().and_then(|o| o.as_ref().ok()).cloned().unwrap_or_default();
    let boxes: Vec<Out> = [v.direct.as_ref().and_then(|d| d.as_ref().err()), v.orders.as_ref().and_then(|o| o.as_ref().err())].into_iter().flatten().map(err).collect();
    let rows: Vec<Out> = direct
        .iter()
        .map(|d| obj(vec![("kind", s("direct")), ("nonce", Out::N(d.at.nonce)), ("tag", s(w(lang, Key::QueueSrcDirect))), ("title", s(eravon_orders::table::short(&d.to))), ("sub", s(format!("{} · #{}", eravon_orders::table::short(d.last()), d.at.nonce))), ("tx", s(d.last().to_string())), ("find", s(format!("{} {} {}", d.to, d.from, d.txs.join(" "))))]))
        .chain(orders.iter().map(|o| obj(vec![("kind", s("order")), ("instance", s(o.instance.clone())), ("tag", s(w(lang, Key::QueueSrcOrder))), ("title", s(what_word(lang, &o.what))), ("sub", s(format!("{} · {}", eravon_literals::constants::order_number(o.chain, &o.instance), eravon_orders::table::short(&o.tx)))), ("tx", s(o.tx.clone())), ("find", s(format!("{} {} {}", o.instance, what_word(lang, &o.what), o.tx)))])))
        .collect();
    let all = direct.len() + orders.len();
    let mut m: Vec<(&'static str, Out)> = vec![
        ("boxes", Out::A(boxes)),
        ("empty", s(w(lang, Key::QueueEmpty))),
        ("noMatch", s(w(lang, Key::QueueNoMatch))),
        ("rows", Out::A(rows)),
        ("search", s(w(lang, Key::QueueSearch))),
        ("state", s("ok")),
        ("count", Out::N(all as u64)),
    ];
    let open = v.open_direct.as_ref().and_then(|tx| direct.iter().find(|x| x.txs.contains(tx)));
    if let Some(d) = open {
        let tx = d.last().to_string();
        let mut rows = vec![(w(lang, Key::QueueDirectTo), d.to.clone())];
        if !d.from.is_empty() {
            rows.push((w(lang, Key::QueueDirectFrom), d.from.clone()));
        }
        rows.push(("nonce".to_string(), d.at.nonce.to_string()));
        rows.push((w(lang, Key::SendTx), tx.clone()));
        let lost = v.said.as_ref().is_some_and(|x| x.name == eravon_cli::deskops::direct::E_LOST);
        let said = v.said.as_ref().filter(|_| !lost).map_or(Out::Null, |x| {
            let (text, tone) = super::said::strip(lang, x);
            obj(vec![("text", s(text)), ("tone", s(tone)), ("raw", s(super::said::raw_of(&x.name, &x.detail)))])
        });
        m.push((
            "open",
            obj(vec![
                ("chain", opt(d.chain.map(chain_said))),
                ("explorer", opt(d.chain.and_then(|ch| eravon_literals::constants::explorer_tx(ch, &tx)))),
                ("lost", Out::B(lost)),
                ("checkable", Out::B(!sh.tasks.in_flight(crate::task::Kind::Wallet))),
                ("rows", pairs(&rows)),
                ("said", said),
                ("title", s(format!("{} · {}", w(lang, Key::QueueSrcDirect), eravon_orders::table::short(&d.to)))),
                ("tx", s(tx.clone())),
                ("txs", if d.txs.len() > 1 { Out::A(d.txs.iter().map(|t| s(t.clone())).collect()) } else { Out::Null }),
                ("waiting", s(w(lang, if lost { Key::LostHead } else { Key::QueueWaiting }))),
                ("waitingSub", s(filln(if lost { Key::LostSub } else { Key::OrdersNoteSentWaiting }, &[&eravon_orders::table::short(&tx)]))),
            ]),
        ));
    }
    m.sort_by(|a, b| a.0.cmp(b.0));
    m
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_pending_order_transaction_is_named_in_words_in_both_languages() {
        use eravon_watch::send::{PENDING_DEPLOY, PENDING_EXPIRE, PENDING_INIT};
        for lang in [crate::house::i18n::Lang::Zh, crate::house::i18n::Lang::En] {
            for raw in [PENDING_DEPLOY, PENDING_INIT, PENDING_EXPIRE] {
                let said = super::what_word(lang, raw);
                assert!(!said.is_empty() && said != raw, "victim: a buyer or seller reading the queue sees the inner word {raw:?}");
            }
        }
        assert_eq!(super::waiting_line(crate::house::i18n::Lang::Zh, 0), None, "none waiting: no line");
        assert!(super::waiting_line(crate::house::i18n::Lang::Zh, 3).is_some_and(|l| l.contains('3')));
    }
}
