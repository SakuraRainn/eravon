use eravon_literals::misuse::Misuse;
use eravon_literals::schema::{T_ARR, T_BOOL, T_INT, T_PATH, T_STR};

use crate::seam;

const TYPES: [(&str, &str); 168] = [
    ("--address", T_STR),
    ("--advance", T_STR),
    ("--after", T_INT),
    ("--again", T_STR),
    ("--amanah", T_ARR),
    ("--amount", T_STR),
    ("--amount-text", T_STR),
    ("--anchor", T_STR),
    ("--asks", T_INT),
    ("--attach", T_ARR),
    ("--auto-open", T_BOOL),
    ("--auto-relist", T_BOOL),
    ("--base", T_STR),
    ("--block", T_PATH),
    ("--buyer", T_STR),
    ("--buyer-bps", T_INT),
    ("--buyer-key", T_STR),
    ("--buyer-may-open", T_BOOL),
    ("--buyer-payout", T_STR),
    ("--by-call", T_BOOL),
    ("--candidate", T_ARR),
    ("--case", T_STR),
    ("--chain", T_INT),
    ("--chain-token", T_ARR),
    ("--check", T_BOOL),
    ("--check-only", T_BOOL),
    ("--company", T_STR),
    ("--continue", T_BOOL),
    ("--bundle", T_STR),
    ("--count", T_INT),
    ("--data", T_PATH),
    ("--deadline-mins", T_INT),
    ("--decimals", T_STR),
    ("--draft", T_BOOL),
    ("--draft-file", T_PATH),
    ("--dry-run", T_BOOL),
    ("--endpoint", T_ARR),
    ("--log-index", T_ARR),
    ("--every-chain", T_BOOL),
    ("--expiry", T_INT),
    ("--expiry-word", T_STR),
    ("--export-proposal", T_PATH),
    ("--fees-seen", T_STR),
    ("--file", T_PATH),
    ("--file-passcode", T_STR),
    ("--flow", T_STR),
    ("--from", T_STR),
    ("--from-block", T_INT),
    ("--from-chain", T_INT),
    ("--from-token", T_STR),
    ("--fund", T_STR),
    ("--fund-own", T_BOOL),
    ("--gas-limit", T_INT),
    ("--gasless", T_BOOL),
    ("--guild", T_STR),
    ("--guild-panel", T_ARR),
    ("--guild-seq", T_ARR),
    ("--guild-sig", T_ARR),
    ("--home", T_PATH),
    ("--id", T_STR),
    ("--identity", T_STR),
    ("--instance", T_STR),
    ("--judge-sig", T_ARR),
    ("--key", T_STR),
    ("--kind", T_STR),
    ("--kit", T_STR),
    ("--label", T_STR),
    ("--mnemonic-out", T_PATH),
    ("--let-expire", T_ARR),
    ("--limit-orders", T_BOOL),
    ("--line", T_STR),
    ("--link", T_STR),
    ("--listing", T_PATH),
    ("--logic", T_STR),
    ("--machine", T_PATH),
    ("--manifest", T_STR),
    ("--manifest-dir", T_PATH),
    ("--manifest-file", T_PATH),
    ("--max-fee", T_STR),
    ("--max-orders", T_INT),
    ("--media-type", T_STR),
    ("--member", T_ARR),
    ("--message", T_STR),
    ("--messages", T_STR),
    ("--new-home", T_PATH),
    ("--new-passcode", T_STR),
    ("--nodes", T_STR),
    ("--note", T_STR),
    ("--now", T_INT),
    ("--old", T_STR),
    ("--on", T_BOOL),
    ("--once-more", T_BOOL),
    ("--open-by", T_INT),
    ("--open-window", T_INT),
    ("--orders-left", T_INT),
    ("--out", T_PATH),
    ("--out-pack", T_PATH),
    ("--out-receipt", T_PATH),
    ("--own", T_BOOL),
    ("--pack", T_STR),
    ("--passcode", T_STR),
    ("--payout", T_STR),
    ("--phrase", T_STR),
    ("--preset", T_STR),
    ("--price", T_STR),
    ("--price-feed", T_STR),
    ("--priority-fee", T_STR),
    ("--proxy", T_STR),
    ("--publish-chain", T_ARR),
    ("--pull", T_BOOL),
    ("--q", T_STR),
    ("--queue", T_BOOL),
    ("--reason", T_STR),
    ("--receipt", T_STR),
    ("--registry", T_ARR),
    ("--reimport", T_BOOL),
    ("--reminder", T_STR),
    ("--rest-key-file", T_PATH),
    ("--revoke", T_ARR),
    ("--role", T_STR),
    ("--roots", T_PATH),
    ("--scan", T_BOOL),
    ("--seat", T_STR),
    ("--segment", T_STR),
    ("--seller", T_STR),
    ("--send", T_BOOL),
    ("--series-id", T_STR),
    ("--settle", T_STR),
    ("--sig", T_STR),
    ("--sig-buyer", T_STR),
    ("--sig-seller", T_STR),
    ("--slippage-bps", T_INT),
    ("--stage", T_INT),
    ("--stages", T_INT),
    ("--t1", T_STR),
    ("--t1h", T_STR),
    ("--t1m", T_STR),
    ("--t2", T_STR),
    ("--t2h", T_STR),
    ("--t2m", T_STR),
    ("--tab", T_STR),
    ("--table", T_PATH),
    ("--terms", T_PATH),
    ("--terms-hash", T_STR),
    ("--test-mode", T_STR),
    ("--text", T_STR),
    ("--through", T_INT),
    ("--time-check", T_STR),
    ("--title", T_STR),
    ("--to", T_STR),
    ("--to-again", T_STR),
    ("--to-block", T_STR),
    ("--to-chain", T_INT),
    ("--to-token", T_STR),
    ("--token", T_STR),
    ("--tx", T_STR),
    ("--units-text", T_BOOL),
    ("--unread", T_BOOL),
    ("--url", T_STR),
    ("--usd", T_BOOL),
    ("--via", T_STR),
    ("--wait", T_INT),
    ("--was", T_STR),
    ("--way", T_STR),
    ("--who", T_STR),
    ("--writer", T_STR),
    ("--zikaron-dir", T_STR),
    ("--zone", T_STR),
];

const WRITES: [&str; 181] = [
    "seller-book-add", "seller-book-rename", "seller-book-readdress", "seller-book-remove",
    "buyer-book-add", "buyer-book-rename", "buyer-book-readdress", "buyer-book-remove",
    "seller-vault-init", "seller-vault-import", "seller-vault-unlock", "seller-vault-passcode",
    "seller-vault-recover", "seller-vault-new-key", "seller-vault-import-words", "seller-vault-switch", "seller-vault-rotate",
    "seller-vault-remove", "seller-vault-primary", "seller-vault-reset", "seller-vault-backup", "seller-vault-restore",
    "seller-vault-rebuild", "seller-vault-phrase", "seller-payout-set", "seller-terms-build", "seller-offer-sign",
    "seller-receipt-paste", "seller-claim", "seller-dossier-export", "seller-product-new", "seller-product-edit",
    "seller-product-save", "seller-product-publish", "seller-product-import", "seller-product-left", "seller-product-link", "seller-product-qr",
    "seller-product-resign", "seller-candidate-add", "seller-candidate-remove", "buyer-vault-init",
    "buyer-vault-import", "buyer-vault-unlock", "buyer-vault-passcode", "buyer-vault-recover", "buyer-vault-new-key",
    "buyer-vault-import-words", "buyer-vault-switch", "buyer-vault-rotate", "buyer-vault-remove", "buyer-vault-primary", "buyer-vault-reset", "buyer-vault-backup",
    "buyer-vault-restore", "buyer-vault-rebuild", "buyer-vault-phrase", "buyer-payout-set", "buyer-open",
    "buyer-order-sign", "buyer-import", "seller-vault-rename", "seller-seat-set", "seller-backup-export",
    "seller-backup-restore", "seller-settings-endpoints", "seller-chain-add", "seller-chain-remove", "seller-chain-home", "seller-settings-rest-add", "seller-settings-rest-remove", "seller-settings-log-index-add", "seller-settings-log-index-remove", "seller-settings-rest-mode", "seller-settings-log-asks", "seller-face-consent", "seller-home-change", "seller-home-move", "seller-settings-zikaron",
    "seller-settings-zikaron-link", "seller-settings-zone", "seller-settings-cli-path", "seller-settings-proxy",
    "seller-update-check", "seller-update-fetch", "seller-update-cancel", "seller-update-install", "seller-settings-update-check", "seller-settings-update-fetch", "seller-settings-update-small",
    "seller-settings-token-add", "seller-settings-token-remove", "seller-settings-token-decimals",
    "seller-settings-company", "seller-settings-time-check", "seller-settings-past-cases", "seller-note-handle", "seller-export",
    "seller-direct-check", "seller-direct-give-up", "seller-direct-resend", "seller-payways-set", "seller-candidate-rename",
    "seller-product-listed", "seller-product-delete", "seller-product-export-proposal", "seller-pending-bump",
    "seller-pending-void", "seller-order-label", "buyer-order-label", "seller-deliver-save", "seller-statement-export",
    "buyer-vault-rename", "buyer-seat-set", "buyer-backup-export", "buyer-backup-restore", "buyer-settings-endpoints", "buyer-chain-add", "buyer-chain-remove", "buyer-chain-home", "buyer-settings-rest-add", "buyer-settings-rest-remove", "buyer-settings-log-index-add", "buyer-settings-log-index-remove", "buyer-settings-rest-mode", "buyer-settings-log-asks", "buyer-face-consent", "buyer-home-change", "buyer-home-move",
    "buyer-settings-zikaron", "buyer-settings-zikaron-link", "buyer-settings-zone",
    "buyer-settings-cli-path", "buyer-settings-proxy", "buyer-settings-token-add", "buyer-settings-token-remove",
    "buyer-update-check", "buyer-update-fetch", "buyer-update-cancel", "buyer-update-install", "buyer-settings-update-check", "buyer-settings-update-fetch", "buyer-settings-update-small",
    "buyer-settings-token-decimals", "buyer-settings-company", "buyer-settings-time-check", "buyer-settings-past-cases", "buyer-note-handle",
    "buyer-export", "buyer-direct-check", "buyer-direct-give-up", "buyer-direct-resend", "seller-product-post", "seller-product-revoke", "seller-product-refresh",
    "buyer-attach", "buyer-confirm",
    "seller-message-read", "seller-message-send", "seller-message-send-file", "seller-message-resend", "seller-message-fetch", "seller-message-mute", "seller-message-receiving", "seller-settings-messages", "seller-settings-inbox-add", "seller-settings-inbox-remove", "seller-settings-files-add", "seller-settings-files-remove", "buyer-message-read", "buyer-message-send", "buyer-message-send-file", "buyer-message-resend", "buyer-message-fetch", "buyer-message-mute", "buyer-message-receiving", "buyer-settings-messages", "buyer-settings-inbox-add", "buyer-settings-inbox-remove", "buyer-settings-files-add", "buyer-settings-files-remove",
];

fn typed(flag: &str) -> Option<(&'static str, &'static str)> {
    TYPES.iter().find(|(n, _)| n.trim_start_matches("--") == flag).copied()
}

pub fn repeats(flag: &str) -> bool {
    typed(flag).is_some_and(|(_, t)| t == T_ARR)
}

pub fn is_path(flag: &str) -> bool {
    typed(flag).is_some_and(|(_, t)| t == T_PATH)
}

pub fn verb_names(buyer: bool) -> Vec<&'static str> {
    (if buyer { seam::BUYER_VERBS } else { seam::SELLER_VERBS }).to_vec()
}

pub fn args_at(seat: &str, verb: &str) -> Option<Vec<(&'static str, &'static str)>> {
    let row = crate::verbs::accepts(&format!("{seat}-{verb}"), false)?;
    Some(row.into_iter().filter_map(typed).collect())
}

pub fn writes(seat: &str, verb: &str) -> bool {
    WRITES.contains(&format!("{seat}-{verb}").as_str())
}

pub fn sends(seat: &str, verb: &str) -> bool {
    args_at(seat, verb).is_some_and(|a| a.iter().any(|(n, _)| *n == "--send"))
}

pub fn passcode_only(verb: &str) -> bool {
    let secret = |n: &str| n.strip_prefix("--").is_some_and(|f| f != "passcode" && eravon_literals::schema::SECRET_FLAGS.contains(&f));
    [seam::SEAT_SELLER, seam::SEAT_BUYER]
        .into_iter()
        .any(|seat| args_at(seat, verb).is_some_and(|a| (verb.starts_with("vault-") && writes(seat, verb) && !sends(seat, verb)) || a.iter().any(|(n, _)| secret(n))))
}

pub fn rekeys(verb: &str) -> bool {
    verb == "vault-rotate"
}

const HERE: [&str; 11] = [
    "seller-vault-lock", "seller-vault-list", "seller-home-stand", "seller-terms-hash", "seller-terms-check",
    "seller-link-encode", "seller-link-decode", "buyer-vault-lock", "buyer-vault-list", "buyer-home-stand", "buyer-choose",
];

pub fn runs_here(flat: &str) -> bool {
    HERE.contains(&flat)
}

pub fn door_row(seat: &str, verb: &str) -> bool {
    (seat == seam::SEAT_SELLER || seat == seam::SEAT_BUYER) && args_at(seat, verb).is_some() && !runs_here(&format!("{seat}-{verb}"))
}

pub fn door_takes(seat: &str, verb: &str) -> bool {
    door_row(seat, verb) && !passcode_only(verb)
}

pub fn row_parts(verb: &str) -> Option<(&'static [&'static str], &'static [&'static str])> {
    crate::verbs_own::ACCEPTS.iter().find(|r| r.0 == verb).map(|r| (r.1, r.2))
}

pub fn counts_write(seat: &str, verb: &str) -> bool {
    writes(seat, verb) || sends(seat, verb) || SIGNING.contains(&verb) || args_at(seat, verb).unwrap_or_default().iter().any(|(n, _)| *n == "--out")
}

pub fn door_reads(seat: &str, verb: &str) -> bool {
    door_takes(seat, verb) && !counts_write(seat, verb)
}

const SIGNING: [&str; 16] = ["address-prove", "login-sign", "offer-sign", "order-sign", "product-publish", "product-resign", "settle-offer", "confirm", "dispute", "settle-sign", "complaint-write", "message-send", "message-send-file", "message-resend", "message-receiving", "settings-messages"];

pub fn signs(seat: &str, verb: &str, args: &[(String, String)]) -> bool {
    let ours = (seat == seam::SEAT_SELLER || seat == seam::SEAT_BUYER) && args_at(seat, verb).is_some();
    let flag = |name: &str| args.iter().any(|(k, v)| k.trim_start_matches('-') == name && v == "true");
    let countersigns = seat == seam::SEAT_BUYER && verb == "settle" && !flag("by-call");
    ours && (SIGNING.contains(&verb) || countersigns || (sends(seat, verb) && flag("send")))
}

const OPENS: [&str; 1] = ["receipt-paste"];

pub fn may_wait(seat: &str, verb: &str) -> bool {
    let ours = (seat == seam::SEAT_SELLER || seat == seam::SEAT_BUYER) && args_at(seat, verb).is_some();
    ours && (SIGNING.contains(&verb) || sends(seat, verb) || (seat == seam::SEAT_SELLER && OPENS.contains(&verb)))
}

const OWN_CHAIN: [&str; 8] = ["chain-add", "chain-check", "chain-home", "chain-remove", "settings-endpoints", "settings-rest-add", "settings-rest-remove", "vault-rotate"];

const LAYS_SEAT: [&str; 3] = ["seat-set", "vault-init", "vault-import"];

pub fn lays_seat(verb: &str) -> bool {
    LAYS_SEAT.contains(&verb)
}

pub fn chain_is_own(verb: &str) -> bool {
    OWN_CHAIN.contains(&verb)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Pick {
    #[default]
    Free,
    Object,
    Link,
    List,
    Write,
    Whole,
}

const PER_CHAIN_READS: [&str; 5] = ["order-list", "fund-check", "history", "list", "offers"];

const WHOLE_HOME_READS: [&str; 2] = ["wallet-balance", "wallet-tx"];

const PER_CHAIN_WRITES: [&str; 3] = ["settings-token-add", "settings-token-remove", "settings-token-decimals"];

const ONE_CHAIN_READS: [&str; 1] = ["wallet-quote"];

pub fn all_kinds(verb: &str) -> bool {
    verb.starts_with("wallet-") || PER_CHAIN_WRITES.contains(&verb)
}

pub fn pick_of(seat: &str, verb: &str) -> Pick {
    let Some(row) = args_at(seat, verb) else { return Pick::Free };
    let by_record = row.iter().any(|(n, _)| *n == "--flow") && !row.iter().any(|(n, _)| *n == "--token");
    if chain_is_own(verb) || verb.starts_with("product-") || by_record || row.iter().any(|(n, _)| *n == "--from-chain") {
        Pick::Free
    } else if row.iter().any(|(n, _)| *n == "--instance" || *n == "--pack") || (sends(seat, verb) && row.iter().any(|(n, _)| *n == "--id") && verb != "fund-check") {
        Pick::Object
    } else if row.iter().any(|(n, _)| *n == "--link" || *n == "--settle") {
        Pick::Link
    } else if WHOLE_HOME_READS.contains(&verb) {
        Pick::Whole
    } else if PER_CHAIN_READS.contains(&verb) {
        Pick::List
    } else if sends(seat, verb) || PER_CHAIN_WRITES.contains(&verb) || ONE_CHAIN_READS.contains(&verb) {
        Pick::Write
    } else {
        Pick::Free
    }
}

pub fn place_flags(seat: &str, verb: &str) -> Vec<&'static str> {
    args_at(seat, verb).unwrap_or_default().into_iter().filter(|(_, t)| *t == T_PATH).map(|(n, _)| n).collect()
}

pub fn path_gate(seat: &str, verb: &str, pairs: &[(String, String)]) -> Result<(), Misuse> {
    let Some(args) = args_at(seat, verb) else { return Ok(()) };
    eravon_literals::schema::one_value(pairs, |k| args.iter().any(|(n, t)| *n == k && *t == T_ARR))?;
    for (k, v) in pairs {
        if v.is_empty() && args.iter().any(|(n, t)| n == k && *t == T_PATH) {
            return Err(Misuse::bad(k, v, eravon_literals::misuse::EMPTY_PATH));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_door_takes_every_verb_that_opens_the_vault() {
        for (seat, verb, taken) in [
            (seam::SEAT_SELLER, "payout-set", false),
            (seam::SEAT_BUYER, "payout-set", false),
            (seam::SEAT_SELLER, "watch", true),
            (seam::SEAT_SELLER, "terms-hash", false),
            (seam::SEAT_BUYER, "choose", false),
            (seam::SEAT_SELLER, "vault-lock", false),
            (seam::SEAT_BUYER, "vault-passcode", false),
            (seam::SEAT_BUYER, "import", true),
            (seam::SEAT_SELLER, "product-new", true),
            (seam::SEAT_SELLER, "fund-check", true),
            (seam::SEAT_SELLER, "order-list", true),
            (seam::SEAT_SELLER, "candidate-list", true),
            (seam::SEAT_BUYER, "list", true),
            (seam::SEAT_BUYER, "offers", true),
            (seam::SEAT_BUYER, "settle-sign", true),
            (seam::SEAT_SELLER, "vault-rotate", true),
            (seam::SEAT_BUYER, "vault-rotate", true),
            ("judge", "product-new", false),
        ] {
            assert_eq!(door_takes(seat, verb), taken, "{seat} {verb}");
        }
    }

    #[test]
    fn the_door_rows_are_the_verb_books_under_one_judgement() {
        let mut want: Vec<String> = Vec::new();
        for (seat, books) in [(seam::SEAT_SELLER, seam::SELLER_VERBS), (seam::SEAT_BUYER, seam::BUYER_VERBS)] {
            want.extend(books.iter().filter(|v| door_row(seat, v)).map(|v| format!("{seat}-{v}")));
        }
        let mut have: Vec<String> = crate::verbs::HOME.iter().map(|(v, _)| v.to_string()).collect();
        want.sort();
        have.sort();
        assert_eq!(have, want, "the door's rows are the verbs that open the vault");
        for flat in HERE {
            assert!(crate::verbwire::split(flat).is_some(), "{flat} is a verb of a seat");
        }
        let secret = |f: &str| eravon_literals::schema::SECRET_FLAGS.contains(&f);
        for (verb, row) in crate::verbs::HOME {
            let (shared, own) = row_parts(verb).expect("a verb");
            let derived: Vec<&str> = shared
                .iter()
                .copied()
                .filter(|f| !["data", "passcode", "rest-keys"].contains(f))
                .chain(own.iter().copied().filter(|f| !secret(f) && *f != crate::verbs::HOME_FLAG))
                .collect();
            assert_eq!(crate::doorverbs::names(row), derived, "{verb}: its door row is its flags less the data root and the secrets");
        }
        for verb in crate::verbs::VERBS {
            let homed = crate::verbs::HOME.iter().any(|(v, _)| *v == verb);
            let takes = row_parts(verb).is_some_and(|(_, own)| own.contains(&crate::verbs::HOME_FLAG));
            assert_eq!(takes, homed, "{verb}: takes --desktop exactly when it is a row of the door");
        }
    }

    #[test]
    fn each_door_flag_is_a_path_exactly_when_its_verb_book_says_so() {
        for (verb, row) in crate::verbs::HOME {
            for (flag, kind) in row.iter() {
                assert_eq!(kind.is_path(), crate::deskwire::is_place(verb, flag), "{verb} --{flag}: its door row's kind against its verb book");
            }
        }
    }

    #[test]
    fn the_key_rotation_goes_through_the_door_by_the_cell() {
        let p = |k: &str, v: &str| (k.to_string(), v.to_string());
        assert!(signs(seam::SEAT_BUYER, "settle", &[]), "the buyer's settlement countersigns, sent or not");
        assert!(!signs(seam::SEAT_BUYER, "settle", &[p("by-call", "true")]), "by call it signs nothing");
        assert!(signs(seam::SEAT_BUYER, "settle", &[p("by-call", "true"), p("send", "true")]), "by call and sent, it sends");
        assert!(!signs(seam::SEAT_SELLER, "settle", &[]), "the seller's settle forms its call from given signatures");
        let send = vec![("send".to_string(), "true".to_string())];
        let list = vec![("continue".to_string(), "true".to_string())];
        for seat in [seam::SEAT_SELLER, seam::SEAT_BUYER] {
            assert!(door_takes(seat, "vault-rotate") && !passcode_only("vault-rotate"), "{seat}: the door takes the rotation");
            assert!(signs(seat, "vault-rotate", &send), "{seat}: a rotation asked to send goes by the cell");
            assert!(!signs(seat, "vault-rotate", &list), "{seat}: its list runs at once");
            for kept in ["vault-new-key", "vault-switch", "vault-remove", "vault-primary", "vault-rename", "vault-phrase", "vault-unlock"] {
                assert!(passcode_only(kept) && !door_takes(seat, kept), "{seat} {kept}: the vault's own, done on the desktop");
            }
        }
    }

    #[test]
    fn the_chain_verbs_take_their_own_chain_and_the_door_takes_them_on_both_seats() {
        for seat in [seam::SEAT_SELLER, seam::SEAT_BUYER] {
            let books = if seat == seam::SEAT_BUYER { seam::BUYER_VERBS } else { seam::SELLER_VERBS };
            assert!(!books.contains(&"settings-network"), "{seat}: retired");
            for v in crate::deskport::LOCAL {
                assert!(books.contains(&v) && crate::deskverbs::VERBS.contains(&v), "{seat} {v}: in the book and the desktop's table");
                assert!(door_takes(seat, v) && !passcode_only(v), "{seat} {v}: a local verb the door takes");
                let row = crate::verbs::HOME.iter().find(|(f, _)| *f == format!("{seat}-{v}")).map(|(_, r)| crate::doorverbs::names(r)).unwrap_or_default();
                assert!(!may_wait(seat, v) || row.contains(&"wait"), "{seat} {v}: a local verb that signs or sends goes by the card and can wait on it");
            }
            for v in ["chain-add", "chain-check", "chain-remove", "settings-rest-add", "settings-rest-remove"] {
                assert!(chain_is_own(v), "{seat} {v}: its --chain names the chain it acts on");
            }
        }
    }

    #[test]
    fn a_verb_that_names_the_chain_it_leaves_is_not_asked_to_pick_one() {
        for seat in [seam::SEAT_SELLER, seam::SEAT_BUYER] {
            assert_eq!(pick_of(seat, "wallet-bridge"), Pick::Free, "{seat}: --from-chain names the chain the deposit leaves");
            for v in ["wallet-balance", "wallet-tx"] {
                assert_eq!(pick_of(seat, v), Pick::Whole, "{seat} {v}: victim, a person whose balance on a three-chain home comes back once per chain, each copy holding every chain");
            }
            assert_eq!(pick_of(seat, "wallet-bridge-next"), Pick::Free, "{seat}: victim, a two-chain home asked for --chain on every claim though the record names it");
            for v in ["wallet-quote", "wallet-swap", "wallet-wrap", "wallet-unwrap", "wallet-allowance-revoke"] {
                assert_eq!(pick_of(seat, v), Pick::Write, "{seat} {v}: victim, a multi-chain home quoting or swapping on a chain the person did not name");
            }
        }
    }

    #[test]
    fn every_verb_that_can_wait_on_the_card_takes_wait_and_no_other() {
        let send = vec![("send".to_string(), "true".to_string())];
        let mut waiting = 0;
        for (flat, row) in crate::verbs::HOME {
            let (seat, verb) = crate::verbwire::split(flat).expect("a seat's verb");
            assert_eq!(crate::doorverbs::names(row).contains(&"wait"), may_wait(seat, verb), "{flat}: takes --wait exactly when it can wait on the card");
            assert!(!signs(seat, verb, &send) || may_wait(seat, verb), "{flat}: a request that signs or sends is of a verb that can wait");
            waiting += usize::from(may_wait(seat, verb));
        }
        for flat in ["seller-offer-sign", "seller-product-resign", "buyer-order-sign", "buyer-settle-sign"] {
            let (seat, verb) = crate::verbwire::split(flat).expect("a seat's verb");
            assert!(may_wait(seat, verb), "{flat}: signs whether or not it sends");
        }
        assert!(waiting > 4);
    }

    #[test]
    fn every_request_that_signs_or_sends_goes_by_the_cell_and_none_else() {
        let send = vec![("--send".to_string(), "true".to_string())];
        let bare = vec![("send".to_string(), "true".to_string())];
        let dry = vec![("--send".to_string(), "false".to_string())];
        let none: Vec<(String, String)> = Vec::new();
        for (seat, verb, args, asks) in [
            (seam::SEAT_SELLER, "offer-sign", &none, true),
            (seam::SEAT_SELLER, "settle-offer", &none, true),
            (seam::SEAT_SELLER, "product-publish", &none, true),
            (seam::SEAT_BUYER, "order-sign", &none, true),
            (seam::SEAT_BUYER, "confirm", &none, true),
            (seam::SEAT_BUYER, "dispute", &dry, true),
            (seam::SEAT_SELLER, "claim", &send, true),
            (seam::SEAT_SELLER, "claim", &bare, true),
            (seam::SEAT_BUYER, "wallet-send", &bare, true),
            (seam::SEAT_SELLER, "refund", &send, true),
            (seam::SEAT_SELLER, "watch", &send, true),
            (seam::SEAT_BUYER, "wallet-send", &send, true),
            (seam::SEAT_SELLER, "claim", &none, false),
            (seam::SEAT_SELLER, "watch", &dry, false),
            (seam::SEAT_SELLER, "watch", &none, false),
            (seam::SEAT_BUYER, "wallet-send", &dry, false),
            (seam::SEAT_BUYER, "wallet-bridge", &send, true),
            (seam::SEAT_SELLER, "wallet-bridge", &dry, false),
            (seam::SEAT_BUYER, "wallet-bridge-next", &send, true),
            (seam::SEAT_SELLER, "wallet-bridge-next", &dry, false),
            (seam::SEAT_BUYER, "wallet-flows", &send, false),
            (seam::SEAT_SELLER, "settings-zone", &send, false),
            (seam::SEAT_SELLER, "product-save", &none, false),
            (seam::SEAT_BUYER, "order-sign-x", &none, false),
        ] {
            assert_eq!(signs(seat, verb, args), asks, "{seat} {verb} {args:?}");
        }
    }
}
