use eravon_literals::json::Out;

use super::face::{obj, opt, pairs, s};
use crate::house::i18n::{filln_in, get, Key, Lang};
use crate::house::settings::Section;

fn w(lang: Lang, k: Key) -> String {
    get(lang, k).0
}

pub const PHONE_GROUPS: [&[&str]; 2] = [&["security", "network", "tokens", "addrbook", "notify", "data"], &["general", "look", "about"]];

pub fn section_word(lang: Lang, id: &str) -> String {
    w(
        lang,
        match id {
            "security" => Key::PhoneSecSecurity,
            "network" => Key::SetNetwork,
            "tokens" => Key::SetSecTokens,
            "addrbook" => Key::NavAddrbook,
            "notify" => Key::SetSecMessages,
            "data" => Key::SetSecData,
            "general" => Key::SetSecGeneral,
            "look" => Key::SetAppearance,
            "about" => Key::PageAbout,
            _ => Key::SetKeys,
        },
    )
}

pub fn phone_sections(lang: Lang) -> Out {
    Out::A(PHONE_GROUPS.iter().map(|g| Out::A(g.iter().map(|id| obj(vec![("id", s(*id)), ("label", s(section_word(lang, id)))])).collect())).collect())
}

pub fn section_of(id: &str) -> Option<Section> {
    match id {
        "identity" => Some(Section::Identity),
        "security" => None,
        other => Section::of(other).filter(|x| !matches!(x, Section::Company | Section::Zikaron | Section::Opening)),
    }
}

pub fn kind_word(lang: Lang, k: crate::identity::Kind) -> String {
    w(
        lang,
        match k {
            crate::identity::Kind::Words => Key::IdKindWords,
            crate::identity::Kind::Existing => Key::IdKindExisting,
        },
    )
}

pub fn backed_word(lang: Lang, r: &crate::identity::Row) -> (String, bool) {
    let k = match (r.backed_words, r.backed_file) {
        (true, true) => Key::IdBackedBoth,
        (true, false) => Key::IdBackedWords,
        (false, true) => Key::IdBackedFile,
        (false, false) => Key::IdNotBacked,
    };
    (w(lang, k), r.backed_words || r.backed_file)
}

pub fn created_word(lang: Lang, r: &crate::identity::Row) -> String {
    if r.created == crate::identity::NO_CREATED { w(lang, Key::IdCreatedNone) } else { r.created.get(0..10).unwrap_or(&r.created).to_string() }
}

pub fn ledger_say(lang: Lang, seats: &[crate::roles::Role]) -> Option<String> {
    let names: Vec<String> = seats.iter().map(|r| w(lang, if *r == crate::roles::Role::Author { Key::IdSeatRowAuthor } else { Key::IdSeatRowGrantee })).collect();
    (!names.is_empty()).then(|| filln_in(lang, Key::IdDeleteLedgerSome, &[&names.join(" \u{b7} ")]))
}

pub fn identities(sh: &crate::shell::Shell, lang: Lang) -> Out {
    let Some(reg) = sh.identities.as_ref() else { return Out::Null };
    let now = reg.now().map(|(r, _)| r.id.clone());
    let primary = sh.primary.as_ref().map(|(p, _)| p.clone());
    let rows: Vec<Out> = reg
        .rows
        .iter()
        .map(|r| {
            let is_primary = primary.as_deref().is_some_and(|p| p.eq_ignore_ascii_case(&r.id));
            let (backed, ok) = backed_word(lang, r);
            let sub = if is_primary { format!("{} · {}", kind_word(lang, r.kind()), w(lang, Key::IdPrimaryTag)) } else { kind_word(lang, r.kind()) };
            obj(vec![
                ("backed", s(backed)),
                ("backedOk", Out::B(ok)),
                ("backedWords", Out::B(r.backed_words)),
                ("backedFile", Out::B(r.backed_file)),
                ("created", s(created_word(lang, r))),
                ("current", Out::B(now.as_deref() == Some(r.id.as_str()))),
                ("id", s(r.id.clone())),
                ("kind", s(if r.kind() == crate::identity::Kind::Words { "words" } else { "existing" })),
                ("kindWord", s(kind_word(lang, r.kind()))),
                ("name", s(crate::house::notice::applied::id_name(r))),
                ("primary", Out::B(is_primary)),
                ("sub", s(sub)),
                ("words", Out::B(r.kind() == crate::identity::Kind::Words)),
            ])
        })
        .collect();
    let current = reg.now().map(|(r, _)| r.clone());
    let primary_name = primary.as_ref().and_then(|p| reg.find(p)).map(crate::house::notice::applied::id_name).unwrap_or_else(|| w(lang, Key::IdNone));
    let details = current.as_ref().map(|r| {
        let mut v: Vec<(String, String)> = Vec::new();
        for which in crate::roles::Role::ALL {
            let key = if which == crate::roles::Role::Author { Key::IdSeatAuthor } else { Key::IdSeatGrantee };
            v.push((w(lang, key), r.current(which).map(|a| a.hex()).unwrap_or_else(|| w(lang, Key::IdSeatEmpty))));
        }
        v.push((w(lang, Key::IdCreated), created_word(lang, r)));
        v.push((w(lang, Key::IdStore), w(lang, Key::IdKeybox)));
        if r.kind() == crate::identity::Kind::Words {
            v.push((w(lang, Key::IdPaths), crate::roles::Role::ALL.iter().map(|x| crate::family::path_text(*x)).collect::<Vec<_>>().join(" · ")));
        }
        v
    });
    let ledgers = current.as_ref().map(|r| crate::action::seats_with_entries(r).0).unwrap_or_default();
    obj(vec![
        ("count", Out::N(reg.rows.len() as u64)),
        ("countWord", s(if reg.rows.len() > 1 { filln_in(lang, Key::CountN, &[&reg.rows.len().to_string()]) } else { w(lang, Key::IdOnlyOne) })),
        ("details", details.map_or(Out::Null, |d| pairs(&d))),
        ("ledgerSay", s(ledger_say(lang, &ledgers).unwrap_or_else(|| w(lang, Key::IdDeleteLedgerNone)))),
        ("ledgers", if ledgers.is_empty() { Out::Null } else { s(w(lang, Key::IdDeleteLedgers)) }),
        ("primaryName", s(primary_name)),
        ("rows", Out::A(rows)),
    ])
}

pub fn rotate_out(sh: &crate::shell::Shell, lang: Lang) -> Out {
    let Some(st) = sh.desk.sh.seller.settings.as_ref() else { return Out::Null };
    let (open, keep) = match &sh.desk.set_card {
        Some(crate::house::cards::SetCard::Rotate { keep, .. }) => (true, *keep),
        _ => (false, false),
    };
    let busy = sh.house_in_flight(crate::task::Kind::Settings);
    let name = |c: u64| crate::house::coin::chain_name(c, sh.settings.chain(c).and_then(|x| x.name.as_deref()));
    let head = vec![("busy", Out::B(busy)), ("keep", Out::B(keep)), ("open", Out::B(open))];
    match &st.rotate {
        None => obj(head),
        Some(Err(e)) => {
            let mut m = head;
            m.push(("fault", s(crate::house::settings::rotate_refused_line(lang, &e.name, &e.detail))));
            m.push(("held", Out::B(e.name == eravon_cli::vaultverbs::rotate::E_ROTATE_HELD)));
            obj(m)
        }
        Some(Ok(v)) => {
            let listing = v.new.is_empty() && keep;
            let chains: Vec<(String, String)> = v.seat_groups(lang, keep).into_iter().flat_map(|(_, n, rows)| rows.into_iter().map(move |(k, c)| (format!("{n} \u{b7} {k}"), c.text().to_string()))).collect();
            let mut m = head;
            m.extend([
                ("after", Out::A(if keep { v.after_lines(lang, &name).into_iter().map(s).collect() } else { Vec::new() })),
                ("awaiting", Out::B(v.awaiting())),
                ("backupAgain", opt(v.backup_again.then(|| w(lang, Key::IdRotateBackupAgain)))),
                ("blocked", Out::B(v.blocked())),
                ("chains", if keep { pairs(&chains) } else { Out::Null }),
                ("fee", opt(v.fee_line(lang).filter(|_| listing))),
                ("fresh", opt((!keep).then(|| w(lang, if v.new.is_empty() { Key::IdRotateFreshSay } else { Key::IdRotateFreshDone })))),
                ("left", Out::A(v.left.iter().map(|x| s(x.clone())).collect())),
                ("local", opt(listing.then(|| v.local_lines(lang).join("\n")).filter(|x| !x.is_empty()))),
                ("new", opt((!v.new.is_empty()).then(|| v.new.clone()))),
                ("orderIds", Out::A(v.order_ids.iter().map(|x| s(x.clone())).collect())),
                ("phrase", Out::B(!v.phrase.is_empty())),
                ("productIds", Out::A(v.product_ids.iter().map(|x| s(x.clone())).collect())),
                ("refused", Out::A(v.refused_lines(lang).into_iter().map(s).collect())),
                ("sent", Out::N(v.sent as u64)),
                ("txs", if listing { Out::N(v.txs) } else { Out::Null }),
                ("unswept", Out::A(v.unswept.iter().map(|c| s(name(*c))).collect())),
            ]);
            obj(m)
        }
    }
}

fn st_said(sh: &crate::shell::Shell, lang: Lang) -> Out {
    let Some(x) = sh.desk.sh.seller.settings.as_ref().and_then(|st| st.said.as_ref()) else { return Out::Null };
    let (text, tone) = super::said::strip(lang, x);
    obj(vec![("text", s(text)), ("tone", s(tone))])
}

pub fn past_cases_shown(settings: &eravon_vault::settings::Settings) -> bool {
    eravon_literals::constants::PRESETS.iter().any(|n| !n.past.is_empty() && settings.chain(n.chain_id).is_some())
}

pub fn proxy_out(sh: &crate::shell::Shell) -> Out {
    let saved = sh.machine.proxy.as_deref().map(str::trim).unwrap_or_default().to_string();
    match saved.as_str() {
        "" | "system" => obj(vec![("choice", s("system"))]),
        "none" => obj(vec![("choice", s("none"))]),
        written => match crate::proxycells::of_saved(written) {
            Some((c, pass)) => obj(vec![
                ("choice", s("custom")),
                ("host", s(c.host)),
                ("kind", s(crate::proxycells::KINDS.iter().find(|(k, _)| *k == c.kind).map_or("HTTP", |(_, n)| *n))),
                ("passSaved", Out::B(pass)),
                ("port", s(c.port)),
                ("user", s(c.user)),
            ]),
            None => obj(vec![("choice", s("system"))]),
        },
    }
}

pub fn chains_out(sh: &crate::shell::Shell, lang: Lang) -> Out {
    Out::A(
        sh.settings
            .chains
            .iter()
            .map(|c| {
                let live = sh.desk.sh.on.iter().find(|x| x.chain == c.chain_id);
                let (say, shade) = match live {
                    Some(x) if x.failed.is_some() => (w(lang, Key::PhoneNetOffline), "bad"),
                    Some(x) if x.late => (w(lang, Key::SyncSyncing), "warn"),
                    Some(_) => (w(lang, Key::PhoneNetOnline), "ok"),
                    None => (w(lang, Key::SyncSyncing), "grey"),
                };
                obj(vec![("chainId", Out::N(c.chain_id)), ("name", s(crate::house::coin::chain_name(c.chain_id, c.name.as_deref()))), ("say", s(say)), ("shade", s(shade)), ("test", Out::B(eravon_literals::constants::network_of(c.chain_id).is_some_and(|n| n.kind == eravon_literals::constants::PresetKind::Test)))])
            })
            .collect(),
    )
}

pub fn tone_word(t: eravon_ui::palette::Tone) -> &'static str {
    use eravon_ui::palette::Tone;
    match t {
        Tone::Ok => "ok",
        Tone::Warn => "warn",
        Tone::Bad => "bad",
        Tone::Grey => "grey",
        Tone::Blue => "blue",
    }
}

pub fn chain_tags(s: &eravon_vault::settings::Settings, chain: u64) -> Vec<(Key, eravon_ui::palette::Tone)> {
    use eravon_ui::palette::Tone;
    let mut tags = Vec::new();
    if s.test_mode() {
        tags.push((Key::ChainTagTest, Tone::Warn));
    }
    let trade = eravon_vault::chains::trade_chains(s);
    if eravon_vault::chains::is_wallet(s, chain) {
        tags.push((Key::ChainTagWallet, Tone::Grey));
    }
    if eravon_vault::chains::home_record(s).is_some_and(|c| c.chain_id == chain) {
        tags.push((Key::ChainTagHome, Tone::Blue));
    }
    if trade.len() > 1 && eravon_vault::chains::publish_chain(s) == chain {
        tags.push((Key::ChainTagPublish, Tone::Grey));
    }
    tags
}

pub fn gas_say(sh: &crate::shell::Shell, lang: Lang, chain: u64) -> String {
    let Some(who) = sh.anchor else { return String::new() };
    match sh.chain_gas.of(chain, &who) {
        Some(crate::chainpages::Gas::Held(wei)) => {
            let shown = crate::house::coin::figure_tip(lang, &wei.to_string(), Some(u64::from(eravon_literals::constants::NATIVE_DECIMALS))).shown;
            match eravon_literals::constants::native_of(chain) {
                Some(unit) => format!("{shown} {unit}"),
                None => shown,
            }
        }
        Some(crate::chainpages::Gas::Failed(why)) => filln_in(lang, Key::SetReadFailedNow, &[why.of(lang)]),
        None => w(lang, Key::SetNotRead),
    }
}

pub fn chain_says(sh: &crate::shell::Shell, lang: Lang, chain: u64) -> Vec<(&'static str, Out)> {
    let kept = crate::action::chain::removable(sh, chain).err().and_then(crate::action::chain::kept_word).unwrap_or_default();
    let home = eravon_vault::chains::home_record(&sh.settings).is_some_and(|c| c.chain_id == chain);
    let next = home.then(|| {
        let mut left = sh.settings.clone();
        eravon_vault::chains::remove(&mut left, chain);
        eravon_vault::chains::home_record(&left).map(|c| crate::house::coin::chain_name_in(lang, c.chain_id, c.name.as_deref()))
    })
    .flatten();
    let homing = eravon_vault::chains::set_home(&mut sh.settings.clone(), chain);
    let home_say = homing.err().map(|u| {
        let no = eravon_cli::deskops::chain::unhomed_no(u);
        crate::house::refusal::said(lang, &no.name, &no.detail())
    });
    let kind = if eravon_vault::chains::is_wallet(&sh.settings, chain) { "wallet" } else { "trade" };
    let bridge = crate::house::flows::bridge_at(sh, chain).map_or(Out::Null, |b| {
        let mut o = vec![("word", s(w(lang, crate::house::flows::to_word(&crate::house::flows::home_of(sh), chain))))];
        if let Out::O(rows) = crate::house::flows::bridge_out(&b) {
            o.extend(rows);
        }
        o.sort_by(|a, b| a.0.cmp(b.0));
        Out::O(o)
    });
    let rows: Vec<&eravon_wallet::flows::Row> = sh.desk.sh.flows.as_ref().map(|f| f.on(&sh.desk.addr, chain)).unwrap_or_default();
    let flows: Vec<Out> = crate::house::flows::net_views(sh, lang, chain).iter().zip(rows).map(|(v, r)| {
        let mut m = match crate::house::flows::view_out(v) {
            Out::O(m) => m,
            _ => Vec::new(),
        };
        m.push(("explorer", r.explorer.clone().map_or(Out::Null, s)));
        m.push(("state", s(r.state.word())));
        m.sort_by(|a, b| a.0.cmp(b.0));
        Out::O(m)
    }).collect();
    vec![
        ("bridge", bridge),
        ("bridgeSheet", crate::house::flows::sheet_out(sh, lang, chain)),
        ("flows", Out::A(flows)),
        ("gasSay", s(gas_say(sh, lang, chain))),
        ("home", Out::B(home)),
        ("homeSay", s(home_say.unwrap_or_default())),
        ("homeable", Out::B(homing == Ok(true))),
        ("keptSay", s(kept)),
        ("kind", s(kind)),
        ("removeSay", s(next.map(|n| filln_in(lang, Key::ChainRemoveMoves, &[&n])).unwrap_or_default())),
        ("tags", Out::A(chain_tags(&sh.settings, chain).into_iter().map(|(k, tone)| obj(vec![("tone", s(tone_word(tone))), ("word", s(w(lang, k)))])).collect())),
    ]
}

pub fn zone_example(lang: Lang, now: u64) -> String {
    let _ = lang;
    eravon_orders::when::minute(now)
}

fn update_key(word: String, step: &str) -> Out {
    obj(vec![("step", s(step)), ("word", s(&word))])
}

fn update_out(sh: &crate::shell::Shell, lang: Lang) -> Out {
    use crate::update_phone::{Phase, Said, Seen};
    let p = &sh.update_phone;
    let size = |n: u64| crate::house::shown::figure::size_said(lang, n);
    let fill = |k: Key, a: &str| filln_in(lang, k, &[a]);
    let mut m: Vec<(&'static str, Out)> = vec![("autoCheck", Out::B(sh.machine.update_check)), ("go", s(&w(lang, Key::PhoneUpdateGo))), ("takesSmall", Out::B(sh.machine.takes_small()))];
    let (state, line, sub, key): (&str, String, String, Out) = match (&p.phase, &p.seen) {
        (Phase::Fetching { name, .. }, _) => {
            let (got, total, stage) = p.progress.read();
            if stage == crate::update::VERIFYING {
                m.push(("rows", Out::A(vec![obj(vec![("done", Out::B(true)), ("word", s(&w(lang, Key::PhoneUpdateSumsOk)))]), obj(vec![("done", Out::B(false)), ("word", s(&w(lang, Key::PhoneUpdateChainOk)))])])));
                ("verifying", fill(Key::UpdateVerifying, name), String::new(), Out::Null)
            } else {
                m.push(("progress", obj(vec![("got", Out::N(got)), ("text", s(&format!("{} / {}", size(got), size(total)))), ("total", Out::N(total))])));
                ("fetching", fill(Key::UpdateFetching, name), String::new(), update_key(w(lang, Key::CfBack), "cancel"))
            }
        }
        (Phase::Ready(r), _) => ("ready", fill(Key::UpdateReady, &r.name), fill(Key::UpdateReadySmall, &r.block.to_string()), update_key(w(lang, Key::UpdateInstall), "install")),
        (Phase::Summed(r), _) => ("summed", fill(Key::UpdateSummed, &r.name), w(lang, Key::UpdateSummedSmall), update_key(w(lang, Key::UpdateInstall), "install")),
        (Phase::Unverified { name, .. }, _) => ("unverified", fill(Key::UpdateUnverified, name), format!("{} · {}", w(lang, Key::UpdateNoMainnet), w(lang, Key::PhoneUpdateNoInstall)), update_key(w(lang, Key::UpdateRetry), "fetch")),
        (Phase::SumsFailed { name }, _) => ("sumsFailed", fill(Key::UpdateSumsFailed, name), w(lang, Key::UpdateDeletedSmall), update_key(w(lang, Key::UpdateRefetch), "fetch")),
        (Phase::ChainFailed { name }, _) => ("chainFailed", fill(Key::UpdateChainFailed, name), w(lang, Key::UpdateDeletedSmall), update_key(w(lang, Key::UpdateRefetch), "fetch")),
        (Phase::Broken { name }, _) => ("broken", w(lang, Key::PhoneUpdateBroken), fill(Key::UpdateFetching, name), update_key(w(lang, Key::UpdateRefetch), "fetch")),
        (Phase::Idle, Seen::Newer(n)) => {
            let bytes = n.release.as_ref().map(|r| r.package.size).unwrap_or(0);
            let when = n.release.as_ref().map(|r| r.published.clone()).unwrap_or_default();
            let small = filln_in(lang, Key::UpdateFoundSmall, &[&when, &size(bytes)]);
            let sub = if n.android_only { format!("{} · {small}", w(lang, Key::PhoneUpdateOnlyAndroid)) } else { small };
            match &n.release {
                Some(_) => ("newer", fill(Key::UpdateFound, &n.name), sub, update_key(w(lang, Key::UpdateFetchGo), "fetch")),
                None => ("pageOnly", fill(Key::UpdateFound, &n.name), w(lang, Key::PhoneUpdatePageOnly), Out::Null),
            }
        }
        (Phase::Idle, _) if p.updated.is_some() && !p.by_hand => ("updated", fill(Key::PhoneUpdated, p.updated.as_deref().unwrap_or_default()), String::new(), Out::Null),
        (Phase::Idle, Seen::Current) if p.by_hand => ("current", w(lang, Key::UpdateCurrent), String::new(), Out::Null),
        (Phase::Idle, Seen::Asking) => ("asking", w(lang, Key::UpdateChecking), String::new(), Out::Null),
        (Phase::Idle, Seen::Unchecked(_)) => ("unchecked", w(lang, Key::PhoneUpdateUnchecked), String::new(), Out::Null),
        (Phase::Idle, _) => ("none", String::new(), String::new(), Out::Null),
    };
    let url = match &p.seen {
        Seen::Newer(n) => s(&n.url),
        _ => Out::Null,
    };
    let said = match &p.said {
        None => Out::Null,
        Some(Said::Allow) => obj(vec![("allow", Out::B(true)), ("go", s(&w(lang, Key::PhoneAllowGo))), ("text", s(&w(lang, Key::PhoneAllowSay))), ("title", s(&w(lang, Key::PhoneAllowTitle)))]),
        Some(Said::NotInstalled) => obj(vec![("text", s(&w(lang, Key::PhoneNotInstalled)))]),
        Some(Said::Failed(status, message)) => {
            use crate::update_phone as up;
            let text = match *status {
                up::STATUS_BLOCKED => w(lang, Key::PhoneInstallBlocked),
                up::STATUS_ABORTED => w(lang, Key::PhoneNotInstalled),
                up::STATUS_INVALID => w(lang, Key::PhoneInstallInvalid),
                up::STATUS_CONFLICT => w(lang, Key::PhoneInstallConflict),
                up::STATUS_STORAGE => w(lang, Key::PhoneInstallStorage),
                up::STATUS_INCOMPATIBLE => w(lang, Key::PhoneInstallIncompatible),
                _ => fill(Key::PhoneInstallFailed, if message.is_empty() { "" } else { message }),
            };
            obj(vec![("status", Out::N(*status)), ("text", s(&text))])
        }
    };
    m.extend([("key", key), ("line", s(&line)), ("said", said), ("state", s(state)), ("sub", s(&sub)), ("url", url)]);
    m.sort_by(|a, b| a.0.cmp(b.0));
    obj(m)
}

pub fn shown(sh: &crate::shell::Shell) -> Vec<(&'static str, Out)> {
    let lang = crate::lang::lang();
    let mut m: Vec<(&'static str, Out)> = vec![("sections", phone_sections(lang)), ("identities", identities(sh, lang)), ("rotate", rotate_out(sh, lang))];
    m.push(("version", s(crate::about::version())));
    m.push(("proxy", proxy_out(sh)));
    m.push(("net", chains_out(sh, lang)));
    m.push(("pastShown", Out::B(past_cases_shown(&sh.settings))));
    m.push(("logAsks", Out::N(sh.settings.log_asks())));
    m.push(("base", s(crate::house::settings::about().1)));
    m.push(("archive", sh.archive.as_ref().map_or(Out::Null, |a| obj(vec![("records", Out::N(a.records as u64)), ("size", s(super::figure::size_say(a.bytes)))]))));
    m.push(("now", s(zone_example(lang, sh.desk.now()))));
    m.push(("selfCheck", s(sh.last.as_ref().map_or_else(|| w(lang, Key::PhoneSelfCheckNone), |r| crate::house::notice::landed::self_checked(r).head))));
    m.push(("update", update_out(sh, lang)));
    m.push(("said", st_said(sh, lang)));
    m.push(("chainAdd", super::pay::chain_add_out(sh, lang)));
    m.sort_by(|a, b| a.0.cmp(b.0));
    m
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_delete_card_names_the_seats_holding_entries_or_says_none() {
        use crate::house::i18n::{get, Key, Lang};
        use crate::roles::Role;
        assert_eq!(super::ledger_say(Lang::Zh, &[]), None, "no entries: the card says neither seat holds any");
        let one = super::ledger_say(Lang::Zh, &[Role::Grantee]).expect("a seat with entries is named");
        assert!(one.contains(&get(Lang::Zh, Key::IdSeatRowGrantee).0), "victim: a buyer deleting an identity not told which ledger loses its writer: {one}");
        let both = super::ledger_say(Lang::En, &[Role::Author, Role::Grantee]).expect("both named");
        assert!(both.contains(&get(Lang::En, Key::IdSeatRowAuthor).0) && both.contains(&get(Lang::En, Key::IdSeatRowGrantee).0), "{both}");
    }

    #[test]
    fn just_installed_is_said_whatever_this_check_answered() {
        use crate::update_phone::{Phase, Seen};
        let mut sh = crate::shell::Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        sh.update_phone.phase = Phase::Idle;
        sh.update_phone.updated = Some("0.1.5".to_string());
        let state = |sh: &crate::shell::Shell| match super::update_out(sh, crate::house::i18n::Lang::Zh) {
            eravon_literals::json::Out::O(m) => m.into_iter().find_map(|(k, v)| match v {
                eravon_literals::json::Out::S(x) if k == "state" => Some(x),
                _ => None,
            }),
            _ => None,
        };
        for seen in [Seen::Unchecked("offline".to_string()), Seen::Asking, Seen::Unasked, Seen::Current] {
            sh.update_phone.seen = seen.clone();
            assert_eq!(state(&sh).as_deref(), Some("updated"), "victim: a buyer who installed offline and is told nothing was checked instead of the version now installed ({seen:?})");
        }
        sh.update_phone.by_hand = true;
        sh.update_phone.seen = Seen::Asking;
        assert_eq!(state(&sh).as_deref(), Some("asking"), "a check asked by hand is answered, not covered by the install");
        sh.update_phone.by_hand = false;
        sh.update_phone.updated = None;
        sh.update_phone.seen = Seen::Unchecked("offline".to_string());
        assert_eq!(state(&sh).as_deref(), Some("unchecked"));
    }

    #[test]
    fn the_phone_settings_list_no_desktop_section() {
        for g in super::PHONE_GROUPS {
            for id in g {
                assert!(!["company", "zikaron", "opening", "cli"].contains(id), "victim: a phone buyer offered a section the phone refuses: {id}");
                if !["security", "addrbook"].contains(id) {
                    assert!(super::section_of(id).is_some(), "{id} opens a house section");
                }
                for lang in [crate::house::i18n::Lang::Zh, crate::house::i18n::Lang::En] {
                    assert!(!super::section_word(lang, id).is_empty());
                }
            }
        }
        assert_eq!(super::section_of("company"), None);
        assert_eq!(super::section_of("zikaron"), None);
    }
}
