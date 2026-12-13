pub mod applied;
pub mod landed;
pub mod log;

use crate::house::seller::Tone;
use crate::house::shell::Toast;
use eravon_literals::json::Out;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub head: String,
    pub next: String,
    pub detail: String,
    pub tone: Tone,
    pub copy: Option<(String, String)>,
}

impl Notice {
    pub fn note(head: String) -> Notice {
        Notice { head, next: String::new(), detail: String::new(), tone: Tone::Note, copy: None }
    }

    pub fn bad(head: String) -> Notice {
        Notice { head, next: String::new(), detail: String::new(), tone: Tone::Bad, copy: None }
    }

    pub fn out(&self) -> Out {
        Out::O(vec![
            ("copy", self.copy.as_ref().map_or(Out::Null, |(label, value)| Out::O(vec![("label", Out::S(label.clone())), ("value", Out::S(value.clone()))]))),
            ("detail", Out::S(self.detail.clone())),
            ("head", Out::S(self.head.clone())),
            ("next", Out::S(self.next.clone())),
            ("tone", Out::S(self.tone.word().to_string())),
        ])
    }
}

pub fn of_fault(sh: &crate::shell::Shell, f: &crate::fault::Fault) -> Notice {
    use crate::fault::Known;
    let mut next = f.next().to_string();
    if f.which() == Some(Known::Locked) && sh.vault.absent() {
        next = crate::lang::t(crate::lang::Key::FaultNextNoPinYet).to_string();
    }
    let copy = if f.which() == Some(Known::InsufficientFunds) { sh.anchor.map(|a| (crate::lang::t(crate::lang::Key::IdDoCopy).to_string(), a.hex())) } else { None };
    Notice { head: f.human().to_string(), next, detail: f.shown(), tone: Tone::Bad, copy }
}

pub fn faults(sh: &crate::shell::Shell, told: &mut usize, skip: &dyn Fn(&crate::fault::Fault) -> bool) -> Vec<Notice> {
    use crate::fault::Known;
    let n = sh.faults.len();
    if *told > n {
        *told = n;
    }
    let shut = sh.vault.gate_up();
    let mut out = Vec::new();
    for f in &sh.faults[*told..n] {
        let locked = f.which() == Some(Known::Locked);
        let pin = matches!(f.which(), Some(Known::PinWrong));
        if (shut && (locked || pin)) || skip(f) {
            continue;
        }
        out.push(of_fault(sh, f));
    }
    *told = n;
    out
}

pub fn toast_key(sh: &crate::house::shell::Shell) -> Option<(String, String, u64)> {
    sh.toasts.first().map(|t| (t.head.clone(), t.next.clone(), sh.toast_bumps))
}

pub fn of_toast(lang: crate::lang::Lang, t: &Toast) -> Notice {
    use crate::house::shown::said::split_raw;
    let tone = match t.tone {
        Tone::Bad => Tone::Bad,
        Tone::Ok | Tone::Note => Tone::Note,
    };
    let refusal = match (&t.tone, t.detail.as_deref()) {
        (Tone::Bad, Some(name)) if !name.is_empty() && name.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_') => Some(name),
        _ => None,
    };
    let t_head = match refusal {
        Some(name) => crate::house::refusal::line(lang, name, &t.head),
        None => crate::house::i18n::library(lang, &t.head),
    };
    let t_next = crate::house::i18n::library(lang, &t.next);
    let (head, raw_h) = split_raw(&t_head);
    let (next, raw_n) = split_raw(&t_next);
    let mut detail = match refusal {
        Some(name) if t_head != t.head && !t.head.is_empty() => format!("{name} · {}", t.head),
        _ => t.detail.as_deref().map(|d| crate::house::i18n::library(lang, d)).unwrap_or_default(),
    };
    for r in raw_h.iter().chain(&raw_n) {
        if !detail.is_empty() {
            detail.push_str(" · ");
        }
        detail.push_str(r);
    }
    let head = if head.is_empty() { t_head } else { head };
    Notice { head, next, detail, tone, copy: None }
}

pub fn step_fallback(before: &[Toast], now: &[Toast], e: &str) -> Option<Toast> {
    let split = named_head(e);
    let head = split.map_or(e, |(_, said)| said);
    (now == before && !before.iter().any(|t| t.head == e || t.head == head)).then(|| Toast { tone: Tone::Bad, head: head.to_string(), next: String::new(), detail: split.map(|(name, _)| name.to_string()) })
}

fn named_head(e: &str) -> Option<(&str, &str)> {
    let (name, said) = e.split_once(['·', ':'])?;
    let (name, said) = (name.trim(), said.trim());
    let named = name.len() > 2 && name.starts_with("E_") && name.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
    (named && !said.is_empty()).then_some((name, said))
}

pub fn moved() -> Option<Notice> {
    crate::home::moved_unsaid().map(|was| Notice::note(crate::lang::fill1(crate::lang::Key::MachineMovedFrom, &was.display().to_string())))
}

#[cfg(test)]
mod tests {
    use crate::house::seller::Tone;
    use crate::house::shell::Toast;

    fn toast(tone: Tone, head: &str, detail: Option<&str>) -> Toast {
        Toast { tone, head: head.into(), next: String::new(), detail: detail.map(str::to_string) }
    }

    #[test]
    fn a_step_refused_with_nothing_said_gets_its_words_said_once() {
        let was = vec![toast(Tone::Note, "已保存", None)];
        let got = super::step_fallback(&was, &was, "E_V_DOWN · 底层服务拒绝了请求").expect("nothing said: said now");
        assert_eq!((got.tone, got.head.as_str(), got.detail.as_deref()), (Tone::Bad, "底层服务拒绝了请求", Some("E_V_DOWN")));
        assert_eq!(super::step_fallback(&[toast(Tone::Bad, "底层服务拒绝了请求", Some("E_V_DOWN"))], &[toast(Tone::Bad, "底层服务拒绝了请求", Some("E_V_DOWN"))], "E_V_DOWN · 底层服务拒绝了请求"), None, "already said, with its name taken out");
        for (e, head, name) in [("E_GOODS_ORDERS_LEFT:这件商品已下架", "这件商品已下架", "E_GOODS_ORDERS_LEFT"), ("E_GOODS_ORDERS_LEFT: too many orders left", "too many orders left", "E_GOODS_ORDERS_LEFT")] {
            let got = super::step_fallback(&was, &was, e).expect("a name and its words joined by a colon");
            assert_eq!((got.head.as_str(), got.detail.as_deref()), (head, Some(name)), "victim: a seller shown a refusal code in the toast head");
        }
        assert_eq!(super::step_fallback(&was, &was, "e_low: 下层拒了").map(|t| t.head), Some("e_low: 下层拒了".to_string()), "no name before the colon: said whole");
        assert_eq!(super::step_fallback(&was, &[toast(Tone::Bad, "x", None)], "e"), None, "the step said something itself");
        assert_eq!(super::step_fallback(&[toast(Tone::Bad, "e", None)], &[toast(Tone::Bad, "e", None)], "e"), None, "already said");
    }

    #[test]
    fn a_fallback_toast_says_a_refusal_in_peoples_words_and_keeps_the_name_and_raw_words_in_the_detail() {
        use crate::lang::Lang;
        let raw = eravon_cli::send::fee_short(1, "0", "2500000000000000").detail();
        let coin = eravon_literals::constants::native_of(1).expect("chain 1 has its coin");
        for sep in [" · ", "·", ":", ": "] {
            let t = super::step_fallback(&[], &[], &format!("E_V_PRECHECK{sep}{raw}")).expect("said");
            for lang in [Lang::Zh, Lang::En] {
                let n = super::of_toast(lang, &t);
                assert!(n.head.contains(coin), "victim: a buyer told of a fee without the coin to send; {lang:?} {}", n.head);
                assert!(!n.head.contains("E_V_PRECHECK") && !n.head.contains("wei"), "victim: a buyer shown an error code and a wei count; {lang:?} {}", n.head);
                assert!(n.detail.starts_with(&format!("E_V_PRECHECK · {raw}")), "{lang:?} {}", n.detail);
            }
        }
        let t = super::step_fallback(&[], &[], "节点没答").expect("said");
        assert_eq!((t.head.as_str(), t.detail), ("节点没答", None), "a head with no refusal name in it stays as it was");
        let bare = eravon_cli::fault::Fault::Precheck { gate: eravon_cli::fault::GATE_FEE.into(), why: format!("{coin} 余额 读不出") }.detail();
        for lang in [Lang::Zh, Lang::En] {
            let line = crate::house::refusal::line(lang, "E_V_PRECHECK", &bare);
            assert_eq!(line, crate::house::i18n::filln_in(lang, crate::house::i18n::Key::ErrGateFee, &[coin]), "the fee gate with no gap says the chain's coin; {lang:?}");
            let none = crate::house::refusal::line(lang, "E_V_PRECHECK", &eravon_cli::fault::Fault::Precheck { gate: eravon_cli::fault::GATE_FEE.into(), why: String::new() }.detail());
            assert_eq!(none, crate::house::i18n::filln_in(lang, crate::house::i18n::Key::ErrGateFee, &[&crate::house::i18n::get(lang, crate::house::i18n::Key::WlNative).0]), "no coin named: the word for the native coin; {lang:?}");
        }
    }

    #[test]
    fn a_house_toast_reads_in_the_language_with_its_raw_words_moved_to_the_detail() {
        let lang = crate::lang::Lang::Zh;
        let n = super::of_toast(lang, &toast(Tone::Ok, "已导出提案 · /tmp/x/p.json", None));
        assert_eq!((n.head.as_str(), n.tone), ("已导出提案", Tone::Note));
        assert_eq!(n.detail, "/tmp/x/p.json");
        let n = super::of_toast(lang, &toast(Tone::Bad, "底层服务拒绝了请求", Some("E_V_DOWN")));
        assert_eq!(n.tone, Tone::Bad);
        assert_eq!(n.head, crate::house::refusal::line(lang, "E_V_DOWN", "底层服务拒绝了请求"));
    }
}
