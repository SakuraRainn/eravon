
#[cfg(test)]
mod tests {
    use crate::house::action::Action;
    use crate::house::i18n::{t, Key};
    use crate::house::shell::Seat;
    use crate::house::web::OPENED;
    use crate::shell::Shell;
    use crate::window::house::windrive::WinDrive;
    use eravon_literals::json::In;
    use eravon_ui::egui;

    const NOW: u64 = 1_765_000_000;
    const PIN: &str = "27618394";

    fn alone(name: &str, flag: &str) -> bool {
        if std::env::var(flag).is_ok() {
            return true;
        }
        let me = std::env::current_exe().expect("this test binary");
        let out = std::process::Command::new(me).args([format!("window::house::web_live::tests::{name}"), format!("--{}", "exact"), "--test-threads=1".to_string()]).env(flag, "1").output().expect("the child runs");
        assert!(out.status.success() && String::from_utf8_lossy(&out.stdout).contains("1 passed"), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        false
    }

    struct Keys {
        buyer: String,
        seller: String,
        other: String,
        old: String,
    }

    fn home(tag: &str) -> (std::path::PathBuf, Shell, Keys) {
        use eravon_vault::{identity, places, register, roles::Role};
        let root = std::env::temp_dir().join(format!("eravon-web-live-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let data = root.join("data").display().to_string();
        std::fs::create_dir_all(&data).expect("the data root");
        let _ = places::set(places::Places { key_account: places::ACCOUNT.to_string(), machine_dir: Some(std::path::PathBuf::from(&data)), user_home: None });
        assert!(eravon_vault::keybox::set_light_kdf(None), "the light level set once");
        eravon_vault::keybox::set_pin(PIN).expect("the key box opens");
        let made = |role: Role| {
            let s = eravon_vault::key::generate().expect("a fresh key");
            let row = register::change(|reg| identity::add_existing(reg, &s, role, false, "")).expect("listed");
            let was = row.home(role).expect("a seated home");
            register::change_listed(|reg| Ok(identity::rehome(reg, &was, std::path::Path::new(&data)))).expect("the register follows");
            row.address(role).expect("a seated key").hex()
        };
        let k = Keys { buyer: made(Role::Grantee), seller: made(Role::Author), other: made(Role::Grantee), old: made(Role::Grantee) };
        let st = eravon_vault::store::open_write(&data, crate::house::seam::WRITER, NOW).expect("the store opens");
        for a in [&k.buyer, &k.seller, &k.other] {
            st.init_identity(a, NOW).expect("in the store");
        }
        eravon_vault::store::change_identity(&data, &k.buyer, |t| t.former = vec![k.old.clone()]).expect("a key changed before");
        let run = crate::house::drive::Run { data: &data, lang: crate::house::i18n::Lang::Zh, budget_ms: 5_000, now: NOW, door_tallied: std::cell::Cell::new(0), registries: Vec::new(), home: String::new(), passcode: Some(PIN.into()) };
        let mut sh = crate::house::drive::booted(&run).expect("the home boots unlocked");
        sh.desk.addr = k.buyer.clone();
        sh.desk.sh.set_seat(Seat::Buyer);
        sh.desk.wizard_due = false;
        sh.desk.wizard_up = None;
        sh.desk.ready.seat = true;
        sh.desk.clock = Some(NOW);
        (root, sh, k)
    }

    fn b64(s: &str) -> String {
        eravon_terms::form::b64url_encode(s.as_bytes())
    }

    const NONCE: &str = "0123456789abcdefNONCE";
    const ACCOUNT: &str = "buyer_7f3a";

    fn prove(a: &str, x: u64) -> String {
        format!("eravon://prove?a={a}&u={ACCOUNT}&n={NONCE}&x={x}&back={}", b64("https://market.example/p?u=buyer_7f3a#top"))
    }

    fn login(a: Option<&str>, x: u64) -> String {
        format!("eravon://login?n={NONCE}&x={x}&back={}{}", b64("https://market.example/in"), a.map(|a| format!("&a={a}")).unwrap_or_default())
    }

    fn st(pairs: &[(&str, &str)]) -> In {
        let body = pairs.iter().map(|(k, v)| format!("\"{k}\":\"{v}\"")).collect::<Vec<_>>().join(",");
        eravon_literals::json::read(format!("{{{body}}}").as_bytes()).expect("a step")
    }

    fn opened() -> Vec<String> {
        std::mem::take(&mut OPENED.lock().expect("the stand-in").1)
    }

    fn signer(text: &str, url: &str) -> String {
        let sig = url.split("eravon_proof=").nth(1).and_then(|s| s.split(['&', '#']).next()).expect("a proof");
        let b = eravon::hexfmt::decode(sig).expect("hex");
        let mut m = format!("\x19Ethereum Signed Message:\n{}", text.len()).into_bytes();
        m.extend_from_slice(text.as_bytes());
        let (r, s) = (b[..32].try_into().expect("r"), b[32..64].try_into().expect("s"));
        eravon::cryptox::recover_address(&eravon::cryptox::keccak256(&m), &r, &s, b[64] - 27).map(|a| eravon::hexfmt::encode(&a)).unwrap_or_default()
    }

    fn painted(d: &mut WinDrive) -> String {
        d.frames(60);
        d.texts()
    }

    fn files(at: &std::path::Path, out: &mut std::collections::BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(at).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                files(&p, out);
            } else {
                out.insert(p.display().to_string(), std::fs::read(&p).unwrap_or_default());
            }
        }
    }

    #[test]
    fn a_proof_is_signed_by_whichever_key_here_holds_the_address_and_nothing_else_moves() {
        if !alone("a_proof_is_signed_by_whichever_key_here_holds_the_address_and_nothing_else_moves", "ERAVON_WEB_LIVE_PROVE") {
            return;
        }
        let (root, sh, k) = home("prove");
        let mut d = WinDrive::start(sh, None).expect("the window starts");
        d.frames(20);
        let disk = || {
            let mut m = std::collections::BTreeMap::new();
            files(&root, &mut m);
            m.retain(|k, _| !k.ends_with("/identity.json"));
            m
        };
        let data = root.join("data").display().to_string();
        let settings = |who: &str| eravon_vault::store::read_identity(&data, who).expect("the settings read");
        let (before, was) = (disk(), settings(&k.buyer));
        for (a, name) in [(&k.buyer, "买家"), (&k.other, "买家"), (&k.seller, "卖家"), (&k.old, "旧钥")] {
            let u = prove(&a.to_ascii_uppercase().replacen("0X", "0x", 1), NOW + 600);
            d.shell_mut().take_url(&u);
            let said = painted(&mut d);
            for w in ["证明地址归属", "market.example", ACCOUNT, "如果这不是你的账号,请取消。", a.as_str(), name, t(Key::CfBack).as_str(), t(Key::GoodsTabConfirm).as_str()] {
                assert!(said.contains(w), "{name}: the card says {w}: {said}");
            }
            d.step(Action::WebAnswer, &st(&[("v", "go")])).expect("confirmed");
            let got = opened();
            assert_eq!(got.len(), 1, "{name}");
            let l = eravon_cli::deskops::web::prove_of(&u).expect("one").expect("read");
            assert_eq!(signer(&eravon_cli::deskops::web::prove_text(&l), &got[0]), *a, "victim: a buyer whose proof names another key");
            assert!(got[0].starts_with(&format!("https://market.example/p?u=buyer_7f3a&eravon_status=proved&eravon_address={a}&eravon_proof=0x")) && got[0].ends_with("#top"), "{}", got[0]);
            let said = painted(&mut d);
            assert!([Key::PvDone, Key::WebReturn, Key::WebCopy, Key::ToastClose].into_iter().all(|w| said.contains(&t(w))) && !said.contains("无法打开浏览器"), "{said}");
            d.step(Action::WebAnswer, &st(&[("v", "again")])).expect("the site once more");
            assert_eq!(opened(), got, "the same address again");
            d.step(Action::WebAnswer, &st(&[("v", "cancel")])).expect("closed");
            let sh = d.shell_mut();
            assert!(sh.desk.web.is_none() && sh.desk.addr == k.buyer && sh.desk.seat() == Seat::Buyer, "{name}: the seat and the identity stay");
        }
        d.shell_mut().take_url(&prove(&k.buyer, NOW + 600));
        d.step(Action::WebAnswer, &st(&[("v", "cancel")])).expect("cancelled");
        assert!(opened().is_empty() && d.shell_mut().desk.web.is_none(), "a cancel signs nothing and opens nothing");
        OPENED.lock().expect("the stand-in").0 = false;
        d.shell_mut().take_url(&prove(&k.buyer, NOW + 600));
        d.step(Action::WebAnswer, &st(&[("v", "go")])).expect("confirmed");
        assert!(painted(&mut d).contains("无法打开浏览器。请复制返回地址,在浏览器中打开。"));
        assert_eq!(disk(), before, "nothing of it stays on this machine");
        let now = settings(&k.buyer);
        assert!([&k.buyer, &k.other, &k.seller, &k.old].iter().all(|a| now.signed_out.iter().any(|(_, x)| x.eq_ignore_ascii_case(a))), "only that these keys signed outside, for the fee taken from them later: {:?}", now.signed_out);
        assert_eq!(eravon_store::settings::Identity { signed_out: Vec::new(), ..now }, was, "and nothing of the site");
        let trace = format!("{:?}", d.shell_mut().desk.tr);
        assert!(!trace.contains(ACCOUNT) && !trace.contains(NONCE) && !trace.contains("eravon_proof"), "victim: a person whose trace, sent to someone, carries the proof: {trace}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_sign_in_takes_the_identity_picked_and_starts_from_the_one_the_site_remembers() {
        if !alone("a_sign_in_takes_the_identity_picked_and_starts_from_the_one_the_site_remembers", "ERAVON_WEB_LIVE_LOGIN") {
            return;
        }
        let (root, sh, k) = home("login");
        let mut d = WinDrive::start(sh, None).expect("the window starts");
        d.frames(20);
        let u = login(Some("0x00000000000000000000000000000000000000ab"), NOW + 600);
        d.shell_mut().take_url(&u);
        let said = painted(&mut d);
        for w in ["登录网站", "market.example", "如果不是你本人正在登录此网站,请取消。", "身份", k.buyer.as_str(), t(Key::CfBack).as_str(), t(Key::LgOk).as_str()] {
            assert!(said.contains(w), "{w}: {said}");
        }
        let ids: Vec<String> = d.shell_mut().desk.web.as_ref().expect("a card").ids.iter().map(|h| h.address.clone()).collect();
        assert_eq!(ids, vec![k.buyer.clone(), k.old.clone(), k.seller.clone(), k.other.clone()], "every identity here, an old key after its own");
        for (a, seat) in [(&k.seller, "seller"), (&k.old, "buyer"), (&k.other, "buyer")] {
            let i = ids.iter().position(|x| x == a).expect("listed").to_string();
            d.step(Action::WebPick, &st(&[("n", &i)])).expect("picked");
            assert!(painted(&mut d).contains(a.as_str()));
            d.step(Action::WebAnswer, &st(&[("v", "go")])).expect("signed in");
            let got = opened();
            let l = eravon_cli::deskops::web::login_of(&u).expect("one").expect("read");
            assert_eq!(signer(&eravon_cli::deskops::web::login_text(&l, a), &got[0]), *a);
            assert!(got[0].starts_with(&format!("https://market.example/in?eravon_status=login&eravon_address={a}&eravon_seat={seat}&eravon_proof=0x")), "{}", got[0]);
            let said = painted(&mut d);
            assert!(said.contains("已确认") && said.contains("请勿将返回地址发给他人。"), "{said}");
            d.step(Action::WebAnswer, &st(&[("v", "cancel")])).expect("closed");
            assert!(d.shell_mut().desk.addr == k.buyer && d.shell_mut().desk.seat() == Seat::Buyer);
            d.shell_mut().take_url(&u);
        }
        d.step(Action::WebAnswer, &st(&[("v", "cancel")])).expect("closed");
        d.shell_mut().take_url(&login(Some(&k.other), NOW + 600));
        assert_eq!(d.shell_mut().desk.web.as_ref().map(|c| c.ids[c.at].address.clone()), Some(k.other.clone()), "the one used on this site before");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_link_late_unheld_or_badly_formed_says_so_and_one_come_while_locked_waits() {
        if !alone("a_link_late_unheld_or_badly_formed_says_so_and_one_come_while_locked_waits", "ERAVON_WEB_LIVE_SAID") {
            return;
        }
        let (root, mut sh, k) = home("said");
        let none = "0x00000000000000000000000000000000000000ab";
        for (u, head, next) in [
            (prove(none, NOW + 600), Key::PvNoKey, Key::PvNoKeyNext),
            (prove(&k.buyer, NOW), Key::PvLate, Key::PvAgain),
            (prove(&k.buyer, NOW + 3601), Key::PvBad, Key::PvAgain),
            ("eravon://prove?a=0x1".to_string(), Key::PvBad, Key::PvAgain),
            (login(None, NOW), Key::LgLate, Key::LgAgain),
            (login(None, NOW + 3601), Key::LgBad, Key::LgAgain),
        ] {
            sh.take_url(&u);
            let toast = sh.desk.sh.toasts.last().expect("said");
            assert_eq!((toast.head.clone(), toast.next.clone()), (t(head), t(next)), "{u}");
            assert!(sh.desk.web.is_none(), "no card: {u}");
            assert!(!u.contains(none) || toast.detail.as_deref().is_some_and(|d| d.contains(none)), "the address is under the details");
        }
        for u in [prove(&k.buyer, NOW + 600), login(None, NOW + 600)] {
            sh.take_url(&u);
            assert!(sh.desk.web.is_some());
            sh.desk.clock = Some(NOW + 600);
            let said = crate::house::exec::run(&mut sh, &crate::house::act::Act::with(Action::WebAnswer, &[("v", "go")])).expect("answered");
            assert!(said.ends_with("_EXPIRED") && opened().is_empty() && sh.desk.web.is_none(), "victim: a person whose late press still signs: {said}");
            sh.desk.clock = Some(NOW);
        }
        let go = |sh: &mut crate::shell::Shell| crate::house::exec::run(sh, &crate::house::act::Act::with(Action::WebAnswer, &[("v", "go")])).expect("answered");
        let (first, second) = (login(None, NOW + 600), prove(&k.buyer, NOW + 600));
        sh.take_url(&first);
        sh.take_url(&second);
        assert!(crate::house::web::kind(&first) == "login" && sh.desk.pending_url.len() == 1, "a card that asks is not pushed aside");
        sh.desk.pending_url.clear();
        go(&mut sh);
        assert_eq!(opened().len(), 1);
        sh.take_url(&second);
        assert!(sh.desk.pending_url.is_empty() && sh.desk.web.as_ref().is_some_and(|c| c.done.is_none() && matches!(c.want, crate::house::web::Want::Prove(_))), "victim: a person signed in who goes on to prove an address and sees nothing happen until the old card is closed");
        OPENED.lock().expect("the stand-in").0 = false;
        go(&mut sh);
        assert_eq!(opened().len(), 1);
        sh.take_url(&first);
        assert!(sh.desk.pending_url.len() == 1 && sh.desk.web.as_ref().is_some_and(|c| c.done.is_some()), "victim: one whose browser did not open and whose return address, to be copied by hand, is taken off the screen");
        OPENED.lock().expect("the stand-in").0 = true;
        sh.desk.pending_url.clear();
        sh.desk.web = None;
        sh.desk.sh.set_seat(Seat::Buyer);
        sh.desk.sh.paylink = Some(crate::house::paylink::PayLink::default());
        for (u, head) in [(prove(&k.buyer, NOW + 600), Key::PvNotPay), (login(None, NOW + 600), Key::LgNotPay)] {
            let _ = crate::house::exec::run(&mut sh, &crate::house::act::Act::with(Action::PlOpen, &[("link", &u)]));
            let toast = sh.desk.sh.toasts.last().expect("said");
            assert_eq!((toast.head.clone(), toast.next.clone()), (t(head), t(Key::WebOpenIt)));
            assert!(sh.desk.web.is_none(), "the payment field opens no card");
        }
        sh.desk.wizard_up = Some("unlock");
        let u = prove(&k.buyer, NOW + 600);
        sh.take_url(&u);
        assert!(sh.desk.web.is_none() && sh.desk.pending_url.contains(&u), "behind the lock it waits");
        sh.desk.wizard_up = None;
        for _ in 0..200 {
            let _ = sh.drain_at(0.0);
            sh.house_tick();
            if sh.desk.web.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(sh.desk.web.is_some() && sh.desk.pending_url.is_empty(), "and is asked once it is open");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_cards_words_stand_inside_the_window() {
        if !alone("the_cards_words_stand_inside_the_window", "ERAVON_WEB_LIVE_FITS") {
            return;
        }
        let (root, sh, k) = home("fits");
        let mut d = WinDrive::start(sh, None).expect("the window starts");
        for size in [egui::vec2(1180.0, 760.0), egui::vec2(980.0, 640.0)] {
            d.size = size;
            for u in [prove(&k.buyer, NOW + 600), login(None, NOW + 600)] {
                d.shell_mut().take_url(&u);
                d.frames(40);
                let card = d.ctx().memory(|m| m.area_rect(egui::Id::new("web-ask")));
                if let Some(r) = card {
                    assert!(r.top() >= 0.0 && r.bottom() <= size.y, "{size:?}: {r:?}");
                }
                d.step(Action::WebAnswer, &st(&[("v", "cancel")])).expect("closed");
            }
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}
