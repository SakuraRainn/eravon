
#[cfg(test)]
mod tests {
    use crate::house::action::Action;
    use crate::house::shell::Seat;
    use crate::shell::Shell;
    use crate::window::house::windrive::WinDrive;
    use eravon_casepost::letter::{Case, Draft, Line, Type};
    use eravon_literals::json::In;
    use eravon_ui::egui;

    const INST: &str = "0x00000000000000000000000000000000000000aa";
    const NOW: u64 = 1_765_000_000;

    #[test]
    fn an_open_conversation_on_the_phone_bridge_follows_each_change_the_listener_finds_without_leaving_it() {
        if !alone("window::house::chat_live::tests::an_open_conversation_on_the_phone_bridge_follows_each_change_the_listener_finds_without_leaving_it", "ERAVON_CHAT_LIVE_BRIDGE") {
            return;
        }
        let (root, mut sh) = home("bridge", true, 1);
        let data = sh.desk.data.clone();
        crate::house::post::ops::write_set(&data, NOW, |p| {
            p.inbox = vec!["ws://127.0.0.1:9".into()];
            p.files = vec!["http://127.0.0.1:9".into()];
            Ok(())
        })
        .expect("stations nobody answers");
        let settle = |sh: &mut Shell| {
            for _ in 0..400 {
                let _ = sh.drain_at(0.0);
                if !sh.house_in_flight(crate::task::Kind::Post) && sh.desk.post.queued.is_empty() {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        };
        let _ = crate::house::exec::run(&mut sh, &crate::house::act::Act::with(Action::MsgList, &[("instance", INST), ("line", "all")]));
        settle(&mut sh);
        let count = |sh: &Shell| {
            let post = crate::house::handset::shown_out(sh, "post");
            let list = crate::house::post::rows::get(&post, "list").cloned().unwrap_or(eravon_literals::json::Out::Null);
            crate::house::post::rows::list(&list, "messages").len()
        };
        assert_eq!(count(&sh), 1, "the open conversation shows its one letter");
        sh.post_listen();
        let me = sh.desk.addr.clone();
        let c = crate::house::post::case_ref(&data, &me, eravon_store::vault::Seat::Buyer, INST).expect("the case");
        let home = crate::house::post::ops::Home { now: NOW, ..crate::house::post::ops::Home::of(&data) };
        let mut book = crate::house::post::ops::book_of(&data, &me, &c).expect("the book");
        let case = Case::new(1, INST, "0x7").expect("a case");
        book.push(Line::Group, letter(&case, "监听这一轮收到的新信", 9, NOW + 600), Vec::new(), "0x00000000000000000000000000000000000000c2", false, NOW + 600, 0);
        book.save(&home).expect("the letter the listener kept");
        crate::house::post::listen::bump();
        sh.post_tick(true);
        settle(&mut sh);
        assert_eq!(count(&sh), 2, "victim: a person watching an open conversation on the phone who has to leave and come back to see what changed");
        sh.post_unlisten();
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_file_on_its_way_shows_a_moving_bar_with_its_direction() {
        use crate::window::house::chatcard::{Body, FileState, Item};
        use eravon_literals::json::Out;
        let s = |x: &str| Out::S(x.to_string());
        let row = Out::O(vec![
            ("at", Out::N(NOW)),
            ("file", Out::O(vec![("bytes", Out::N(45)), ("name", s("交付清单.txt")), ("path", Out::Null), ("sha256", s("0x01")), ("state", s("new"))])),
            ("from", Out::O(vec![("address", s("0x00000000000000000000000000000000000000c2")), ("label", s("")), ("me", Out::B(false)), ("seat", s("seller")), ("former", Out::B(false))])),
            ("id", s("f1")),
            ("kind", s("file")),
            ("line", s("all")),
            ("seq", Out::N(1)),
            ("text", s("附件是交付清单")),
            ("unread", Out::B(false)),
        ]);
        let up = Out::O(vec![
            ("at", Out::N(NOW + 1)),
            ("delivery", Out::O(vec![("sending", Out::B(true)), ("to", Out::A(Vec::new()))])),
            ("file", Out::O(vec![("bytes", Out::N(45)), ("name", s("样张.pdf")), ("path", Out::Null), ("sha256", s("0x02")), ("state", s("sent"))])),
            ("from", Out::O(vec![("address", s("0x00000000000000000000000000000000000000b1")), ("label", s("")), ("me", Out::B(true)), ("seat", s("buyer")), ("former", Out::B(false))])),
            ("id", s("u1")),
            ("kind", s("file")),
            ("line", s("all")),
            ("seq", Out::N(2)),
            ("text", s("样张")),
            ("unread", Out::B(false)),
        ]);
        let extra = super::super::chat::Extra { set_up_at: None, lock: None, fetching: Some("f1".into()) };
        let mut first = None;
        let items = super::super::chat::stream_of(&[row, up], false, &[], NOW, &mut first, &extra);
        let states: Vec<(String, String)> = items.iter().filter_map(|i| match i {
            Item::Msg(m) => match &m.body {
                Body::File { state: FileState::Moving(up, said), caption, .. } => Some((if *up { "up".to_string() } else { "down".to_string() }, format!("{said}|{caption}"))),
                _ => None,
            },
            _ => None,
        }).collect();
        let t = |k| crate::house::i18n::t(k);
        assert_eq!(states, vec![("down".to_string(), format!("{}|附件是交付清单", t(crate::house::i18n::Key::MsgDownloading))), ("up".to_string(), format!("{}|样张", t(crate::house::i18n::Key::MsgUploading)))], "victim: a person who taps download or send and sees nothing happen");
    }

    #[test]
    fn a_file_on_its_way_shows_the_share_of_its_bytes_and_returns_to_the_bar_or_its_state_when_it_ends() {
        use crate::window::house::chatcard::{Body, FileState, Item};
        use eravon_literals::json::Out;
        let s = |x: &str| Out::S(x.to_string());
        let row = Out::O(vec![
            ("at", Out::N(NOW)),
            ("file", Out::O(vec![("bytes", Out::N(2_100_000)), ("name", s("logo.png")), ("path", Out::Null), ("sha256", s("0x01")), ("state", s("new"))])),
            ("from", Out::O(vec![("address", s("0x00000000000000000000000000000000000000c2")), ("label", s("")), ("me", Out::B(false)), ("seat", s("seller")), ("former", Out::B(false))])),
            ("id", s("f9")),
            ("kind", s("file")),
            ("line", s("all")),
            ("seq", Out::N(1)),
            ("text", s("")),
            ("unread", Out::B(false)),
        ]);
        let up = Out::O(vec![
            ("at", Out::N(NOW + 1)),
            ("delivery", Out::O(vec![("sending", Out::B(true)), ("to", Out::A(Vec::new()))])),
            ("file", Out::O(vec![("bytes", Out::N(984)), ("name", s("样张.pdf")), ("path", Out::Null), ("sha256", s("0x02")), ("state", s("sent"))])),
            ("from", Out::O(vec![("address", s("0x00000000000000000000000000000000000000b1")), ("label", s("")), ("me", Out::B(true)), ("seat", s("buyer")), ("former", Out::B(false))])),
            ("id", s("u9")),
            ("kind", s("file")),
            ("line", s("all")),
            ("seq", Out::N(2)),
            ("text", s("")),
            ("unread", Out::B(false)),
        ]);
        let extra = super::super::chat::Extra { set_up_at: None, lock: None, fetching: Some("f9".into()) };
        let states = || {
            let mut first = None;
            super::super::chat::stream_of(&[row.clone(), up.clone()], false, &[], NOW, &mut first, &extra)
                .iter()
                .filter_map(|i| match i {
                    Item::Msg(m) => match &m.body {
                        Body::File { state, size, .. } => Some((state.clone(), size.clone())),
                        _ => None,
                    },
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let (down, up) = std::thread::scope(|sc| {
            let (tx, rx) = std::sync::mpsc::channel::<()>();
            let (back, seen) = std::sync::mpsc::channel::<()>();
            let a = sc.spawn(move || {
                let _d = eravon_casepost::moving::under("f9".into());
                eravon_casepost::moving::report(945_000, Some(2_100_000));
                back.send(()).unwrap();
                rx.recv().unwrap();
            });
            seen.recv().unwrap();
            let (tx2, rx2) = std::sync::mpsc::channel::<()>();
            let (back2, seen2) = std::sync::mpsc::channel::<()>();
            let b = sc.spawn(move || {
                let _u = eravon_casepost::moving::under("u9".into());
                eravon_casepost::moving::report(600, Some(1000));
                back2.send(()).unwrap();
                rx2.recv().unwrap();
            });
            seen2.recv().unwrap();
            let both = states();
            tx.send(()).unwrap();
            tx2.send(()).unwrap();
            a.join().unwrap();
            b.join().unwrap();
            (both[0].clone(), both[1].clone())
        });
        assert_eq!(down.0, FileState::Going(false, 45), "victim: one fetching a large file on a slow line who cannot tell slow from stuck");
        assert_eq!(up.0, FileState::Going(true, 60));
        assert_eq!(up.1, crate::house::shown::figure::size_say(1000), "a file on its way up shows its own size beside the share");
        use crate::window::house::chatcard::{tile_mark, TileMark};
        assert_eq!((tile_mark(&down.0), tile_mark(&up.0)), (TileMark::Ring(false, 45), TileMark::Ring(true, 60)), "the share is a ring in the icon tile with the way it goes, not a line along the card's edge");
        let after = states();
        assert!(matches!(after[0].0, FileState::Moving(false, _)) && matches!(after[1].0, FileState::Moving(true, _)), "with no bytes reported the card keeps its moving state: {after:?}");
        assert_eq!(tile_mark(&after[0].0), TileMark::Turning, "with no length known the tile turns an arc");
        assert_eq!(tile_mark(&FileState::Saved), TileMark::File, "once done the tile is the file icon again");
    }

    fn alone(name: &str, flag: &str) -> bool {
        if std::env::var(flag).is_ok() {
            return true;
        }
        let me = std::env::current_exe().expect("this test binary");
        let out = std::process::Command::new(me).args([name.to_string(), format!("--{}", "exact"), "--test-threads=1".to_string()]).env(flag, "1").output().expect("the child runs");
        assert!(out.status.success() && String::from_utf8_lossy(&out.stdout).contains("1 passed"), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        false
    }

    fn letter(case: &Case, text: &str, n: u8, at: u64) -> eravon_casepost::event::Event {
        let mut d = Draft::new(case, &Line::Group, Type::Note);
        d.content = text.into();
        eravon_casepost::event::Event { id: [n; 32], pubkey: [2; 32], created_at: at, kind: eravon_casepost::KIND_LETTER, tags: d.tags(), content: d.content.clone(), sig: [0; 64] }
    }

    fn home(tag: &str, set_up: bool, letters: usize) -> (std::path::PathBuf, Shell) {
        let nobody = |scheme: &str| vec![format!("{scheme}://127.0.0.1:9")];
        eravon_casepost::table::set_stations(Some(eravon_casepost::table::Stations { directory: nobody("ws"), inbox: nobody("ws"), files: nobody("http") }));
        let root = std::env::temp_dir().join(format!("eravon-chat-live-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let data = root.join("data").display().to_string();
        std::fs::create_dir_all(&data).expect("the data root");
        let me = {
            use eravon_vault::{identity, places, register, roles::Role};
            let _ = places::set(places::Places { key_account: places::ACCOUNT.to_string(), machine_dir: Some(std::path::PathBuf::from(&data)), user_home: None });
            assert!(eravon_vault::keybox::set_light_kdf(None), "the light level set once");
            eravon_vault::keybox::set_pin("27618394").expect("the key box opens");
            let s = eravon_vault::key::generate().expect("a fresh key");
            let row = register::change(|reg| identity::add_existing(reg, &s, Role::Grantee, false, "")).expect("the buyer is listed");
            let old = row.home(Role::Grantee).expect("a seated home");
            register::change_listed(|reg| Ok(identity::rehome(reg, &old, std::path::Path::new(&data)))).expect("the register follows");
            row.address(Role::Grantee).expect("a seated key").hex()
        };
        let st = eravon_vault::store::open_write(&data, crate::house::seam::WRITER, NOW).expect("the store opens");
        st.init_identity(&me, NOW).expect("the buyer is in the store");
        let fields = vec![("instance".to_string(), INST.to_string()), ("caseId".to_string(), format!("0x{:0>64}", "7")), (eravon_watch::order::CHAIN.to_string(), "1".to_string())];
        st.put(&me, eravon_store::record::Kind::OrderFile, "o1", &fields, &[], NOW).expect("the order the buyer holds");
        if set_up {
            crate::house::post::ops::write_set(&data, NOW, |_| Ok(())).expect("messages are set up");
        }
        let case = Case::new(1, INST, "0x7").expect("a case");
        let c = crate::house::post::case_ref(&data, &me, eravon_store::vault::Seat::Buyer, INST).expect("the order has its case on disk");
        let mut book = crate::house::post::keep::fresh(&me, &c.case, "buyer", &c.title);
        for i in 0..letters {
            book.push(Line::Group, letter(&case, &format!("第 {i} 封信:交付包里请附字体授权说明。"), i as u8 + 1, NOW + i as u64 * 60), Vec::new(), "0x00000000000000000000000000000000000000c2", false, NOW + i as u64 * 60, 0);
        }
        book.save(&crate::house::post::ops::Home { now: NOW, ..crate::house::post::ops::Home::of(&data) }).expect("the kept letters");
        let run = crate::house::drive::Run { data: &data, lang: crate::house::i18n::Lang::Zh, budget_ms: 5_000, now: NOW + 3600, door_tallied: std::cell::Cell::new(0), registries: Vec::new(), home: String::new(), passcode: Some("27618394".into()) };
        let mut sh = crate::house::drive::booted(&run).expect("the home boots unlocked");
        sh.desk.addr = me;
        sh.desk.sh.set_seat(Seat::Buyer);
        sh.desk.wizard_due = false;
        sh.desk.wizard_up = None;
        sh.desk.ready.seat = true;
        (root, sh)
    }

    fn st(pairs: &[(&str, &str)]) -> In {
        let body = pairs.iter().map(|(k, v)| format!("\"{k}\":\"{v}\"")).collect::<Vec<_>>().join(",");
        eravon_literals::json::read(format!("{{{body}}}").as_bytes()).expect("a step")
    }

    fn wait(d: &mut WinDrive, done: impl Fn(&Shell) -> bool) {
        for _ in 0..400 {
            if done(d.shell_mut()) {
                return;
            }
            d.frames(1);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    fn to_messages(d: &mut WinDrive) {
        let a = d.step(Action::WinPage, &st(&[("seat", "buyer"), ("page", "orders")])).expect("the orders page");
        d.shell_mut().load_bo();
        wait(d, |sh| sh.desk.sh.buyer_orders.as_ref().is_some_and(|b| b.rows.is_some()));
        let b = d.step(Action::BoOpen, &st(&[("instance", INST)]));
        wait(d, |sh| sh.desk.sh.buyer_orders.as_ref().is_some_and(|b| b.open.is_some()));
        let c = d.step(Action::WinSettle, &st(&[]));
        let e = d.step(Action::BoTab, &st(&[("v", "messages")]));
        let f = d.step(Action::WinSettle, &st(&[]));
        d.frames(6);
        let _ = (a, b, c, e, f);
    }

    fn card_rect(d: &WinDrive) -> Option<egui::Rect> {
        d.ctx().read_response(egui::Id::new(("chat", INST.to_string())).with("card")).map(|r| r.rect)
    }

    fn fits(d: &mut WinDrive, size: egui::Vec2, what: &str) {
        d.size = size;
        d.frames(8);
        let card = card_rect(d).unwrap_or_else(|| panic!("victim: one who opens the 消息 tab and sees no card ({what})"));
        assert!(card.bottom() <= size.y + 0.5 && card.top() >= 0.0, "victim: one who opens the 消息 tab in a {size:?} window and finds the card running past the window ({what}): {card:?}");
        assert!(card.height() >= crate::window::house::chatcard::MIN_H - 0.5, "the card keeps its least height ({what})");
    }

    #[test]
    fn the_message_card_sits_inside_the_window_with_its_input_row_on_the_real_order_page() {
        const NAME: &str = "window::house::chat_live::tests::the_message_card_sits_inside_the_window_with_its_input_row_on_the_real_order_page";
        if !alone(NAME, "ERAVON_CHAT_LIVE_FITS") {
            return;
        }
        let (root, sh) = home("fits", true, 30);
        let mut d = WinDrive::start(sh, None).expect("the window starts");
        to_messages(&mut d);
        for size in [egui::vec2(1180.0, 760.0), egui::vec2(980.0, 640.0)] {
            fits(&mut d, size, "thirty letters");
            let field = d.ctx().read_response(egui::Id::new(("chat", INST.to_string())).with("draft")).map(|r| r.rect).expect("victim: one who cannot find where to type");
            assert!(field.bottom() <= size.y + 0.5, "victim: one whose input row is below the window in a {size:?} window: {field:?}");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_set_up_block_sits_inside_the_window_on_the_real_order_page() {
        const NAME: &str = "window::house::chat_live::tests::the_set_up_block_sits_inside_the_window_on_the_real_order_page";
        if !alone(NAME, "ERAVON_CHAT_LIVE_BLOCK") {
            return;
        }
        let (root, sh) = home("block", false, 0);
        let mut d = WinDrive::start(sh, None).expect("the window starts");
        to_messages(&mut d);
        for size in [egui::vec2(1180.0, 760.0), egui::vec2(980.0, 640.0)] {
            fits(&mut d, size, "not set up");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    fn read_through(sh: &Shell) -> u64 {
        let c = crate::house::post::case_ref(&sh.desk.data, &sh.desk.addr, eravon_store::vault::Seat::Buyer, INST).expect("the case");
        crate::house::post::ops::book_of(&sh.desk.data, &sh.desk.addr, &c).map(|b| b.read_of(&Line::Group)).unwrap_or(0)
    }

    #[test]
    fn letters_are_read_only_once_they_have_been_seen_for_a_while_and_the_new_line_stays() {
        const NAME: &str = "window::house::chat_live::tests::letters_are_read_only_once_they_have_been_seen_for_a_while_and_the_new_line_stays";
        if !alone(NAME, "ERAVON_CHAT_LIVE_SEEN") {
            return;
        }
        let (root, sh) = home("seen", true, 40);
        let mut d = WinDrive::start(sh, None).expect("the window starts");
        d.shell_mut().desk.flush();
        to_messages(&mut d);
        let before = read_through(d.shell_mut());
        d.frames(3);
        assert_eq!(read_through(d.shell_mut()), before, "victim: one whose letters are marked read the moment the tab opens, before any was on screen long enough");
        for _ in 0..140 {
            d.frames(1);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        wait(&mut d, |sh| read_through(sh) > before);
        let after = read_through(d.shell_mut());
        assert!(after > before, "the letters seen for 1.4 seconds are read: {before} -> {after}");
        let id = egui::Id::new(("chat-new-from", INST.to_string()));
        assert!(d.ctx().data(|m| m.get_temp::<String>(id)).is_some(), "victim: one who loses the new-message line the moment the letters count as read");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_letter_refused_comes_back_into_the_field() {
        const NAME: &str = "window::house::chat_live::tests::a_letter_refused_comes_back_into_the_field";
        if !alone(NAME, "ERAVON_CHAT_LIVE_UNSENT") {
            return;
        }
        let (root, sh) = home("unsent", true, 1);
        let mut d = WinDrive::start(sh, None).expect("the window starts");
        to_messages(&mut d);
        let _ = d.step(Action::MsgSend, &st(&[("instance", INST), ("line", "all"), ("text", "这句话发不出去")]));
        let _ = d.step(Action::WinSettle, &st(&[]));
        d.frames(4);
        let draft = d.ctx().data(|m| m.get_temp::<String>(egui::Id::new(("chat-draft", INST.to_string())))).unwrap_or_default();
        assert_eq!(draft, "这句话发不出去", "victim: one whose words vanish when the send is refused (no case on chain here)");
        let _ = std::fs::remove_dir_all(&root);
    }
}
