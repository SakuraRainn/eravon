mod common;

use std::process::Command;

use common::{Home, PIN};

const SELLER: &str = "0x1967d6cea47d32a74894aec89dfe9c483bf1a4bd";
const NOW: &str = "1758412900";

fn shop(tag: &str) -> (Home, String) {
    let mut h = Home::bare(tag);
    h.lay_released("tests/fixtures/round-start-shop");
    h.address = SELLER.into();
    // SAFETY: only one test in this file sets the home, and the other reads no environment in this process; the in-process reads and writes below take the home it names.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(h.data.clone()), user_home: None });
    app::keybox::unlock(PIN).expect("the vault opens in this process");
    let why = (eravon_watch::E_NO_ENDPOINT.to_string(), String::new());
    let t = eravon_orders::table::table_unread(h.data_s(), SELLER, eravon_scan::scan::Side::Seller, 1, why).expect("the records read");
    let instance = t.rows.first().map(|r| r.instance.to_ascii_lowercase()).expect("the shop's order");
    eravon_vault::store::change_home(h.data_s(), SELLER, |s| {
        eravon_vault::chains::set_nodes(s, 1, Vec::new());
        let sepolia = eravon_seal::ground::Chain { nodes: Vec::new(), ..eravon_vault::chains::factory(&eravon_literals::constants::NETWORK_SEPOLIA) };
        eravon_vault::chains::put(s, sepolia, eravon_vault::chains::Measured::default());
    })
    .expect("no node, and a second chain");
    eravon_store::writer::let_go(h.data_s());
    (h, instance)
}

fn drive(h: &Home, steps: &str) -> String {
    let script = h.root.join("link.json");
    std::fs::write(&script, format!("{{\"steps\":[{steps}]}}")).expect("script");
    let out = Command::new(env!("CARGO_BIN_EXE_eravon-app"))
        .args(["drive", "--data", h.data_s(), "--script", &script.display().to_string(), "--now", NOW, "--passcode", PIN, "--budget-ms", "30000"])
        .env(eravon_os::HOME_VAR, &h.home)
        .output()
        .expect("the binary runs");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert_eq!(out.status.code(), Some(0), "{text}");
    text
}

fn toasts(t: &str) -> String {
    let v = common::answer(t.as_bytes());
    let mut last = None;
    let mut stack = vec![&v];
    while let Some(x) = stack.pop() {
        match x {
            eravon::json::Value::Obj(m) => {
                for (k, y) in m {
                    if k == "toasts" {
                        last = Some(y);
                    }
                    stack.push(y);
                }
            }
            eravon::json::Value::Arr(a) => stack.extend(a.iter()),
            _ => {}
        }
    }
    last.map(|x| String::from_utf8_lossy(&eravon::json::canon_bytes(x)).into_owned()).unwrap_or_default()
}

fn link(i: &str, tail: &str) -> String {
    format!(r#"{{"do":"url","u":"eravon://order?i={i}{tail}"}}"#)
}

#[test]
fn an_order_link_opens_its_order_or_says_why_not_and_writes_nothing() {
    let (h, instance) = shop("order-link");
    let sepolia = eravon_literals::constants::NETWORK_SEPOLIA.chain_id;
    let t = drive(&h, &link(&instance, &format!("&c={sepolia}&tab=fee")));
    let said = toasts(&t);
    assert!(!t.contains(&format!(r#""sel":"{instance}""#)) && said.contains("未找到这笔订单") && said.contains("请切换到下这笔订单的身份后再试。") && said.contains("E_ORDERS_NONE"), "victim: a user sent by a link with the wrong chain to an order on another chain and told it was the right one: {said} {t}");

    let t = drive(&h, &link(&instance, "&c=1&tab=fee"));
    assert!(t.contains(&format!(r#""sel":"{instance}","sigConfirm":"","sigSettle":"","tab":"fee""#)), "victim: a buyer sent from a shop's page who lands on the orders list and has to find the order: {t}");
    assert!(t.contains(r#""routeNow":"Order","seat":"seller""#) && t.contains(r#""say":"order · "#), "the order way, recorded as a link: {t}");

    let t = drive(&h, &link("0x00000000000000000000000000000000000000ab", "&c=1"));
    let said = toasts(&t);
    assert!(said.contains("未找到这笔订单") && said.contains("请切换到下这笔订单的身份后再试。") && said.contains("E_ORDERS_NONE"), "victim: an app's user told nothing when the order is under another identity: {said}");
    assert!(!t.contains(r#""sel":"0x00000000000000000000000000000000000000ab""#));

    let t = drive(&h, &link(&instance, "&c=10"));
    let said = toasts(&t);
    assert!(said.contains("未添加这条链") && said.contains("请在「设置 › 网络」里添加后再试。") && said.contains("E_ORDER_LINK_CHAIN"), "a chain this home has not added is named and not added: {said}");

    let kept = |h: &Home| common::tree(&h.data).into_iter().filter(|(p, _)| p.file_name().is_none_or(|n| n != ".lock")).collect::<Vec<_>>();
    let before = kept(&h);
    drive(&h, &format!("{},{}", link(&instance, "&c=1&tab=messages"), link(&instance, "&c=1&seat=seller")));
    let after = kept(&h);
    let changed: Vec<String> = after.iter().filter(|x| !before.contains(x)).chain(before.iter().filter(|x| !after.contains(x))).map(|(p, _)| p.display().to_string()).collect();
    assert!(changed.is_empty(), "victim: a user whose order, messages or notes change because an app handed over a link: {changed:?}");

    let t = drive(&h, &format!(r#"{{"do":"seat","to":"buyer"}},{}"#, link(&instance, "&c=1&tab=delivery")));
    assert!(t.contains(&format!(r#""sel":"{instance}","sigConfirm":"","sigSettle":"","tab":"delivery""#)) && t.contains(r#""routeNow":"Order","seat":"seller""#), "an order in the other seat: the seat is switched and the order opened: {t}");

    let t = drive(&h, &format!(r#"{{"do":"seat","to":"buyer"}},{}"#, link(&instance, "&c=1&seat=buyer")));
    let said = toasts(&t);
    assert!(said.contains("未找到这笔订单") && t.contains(r#""seat":"buyer""#), "seat=buyer looks in the buyer seat only and does not move to the seller seat: {said}");

    let said = toasts(&drive(&h, r#"{"do":"url","u":"eravon://order?i=0x12&c=1"}"#));
    assert!(said.contains("订单链接无效") && said.contains("E_ORDER_LINK_FORM"), "{said}");

}

#[test]
fn the_command_line_refuses_an_order_link_where_a_payment_link_goes_and_reads_one_apart() {
    let h = Home::new("order-link-cli");
    let a = "0x00000000000000000000000000000000000000ab";
    let r = h.run(&["buyer-open", "--data", h.data_s(), "--now", NOW, "--link", &format!("eravon://order?i={a}&c=1")], |_| {});
    assert_eq!((r.code, r.get("reason").as_str()), (1, "E_LINK_IS_ORDER"), "victim: a script told a payment link failed when it handed over an order link: {} {}", r.text, r.err);
    let read = |text: &str| Command::new(env!("CARGO_BIN_EXE_eravon")).args(["order-link-read", "--link", text]).output().expect("the binary runs");
    let ok = read(&format!("eravon://order?tab=messages&i={}&c=10&seat=buyer", a.to_ascii_uppercase().replacen("0X", "0x", 1)));
    let v = common::answer(&ok.stdout);
    assert_eq!(ok.status.code(), Some(0), "{v:?}");
    assert_eq!((v.member("instance").and_then(|x| x.as_str()), v.member("chain").and_then(|x| x.as_int()), v.member("seat").and_then(|x| x.as_str()), v.member("tab").and_then(|x| x.as_str())), (Some(a), Some(10), Some("buyer"), Some("messages")));
    let bad = read("eravon://order?c=10");
    let v = common::answer(&bad.stdout);
    assert_eq!((bad.status.code(), v.member("reason").and_then(|x| x.as_str())), (Some(1), Some("E_ORDER_LINK_FORM")), "{v:?}");
}
