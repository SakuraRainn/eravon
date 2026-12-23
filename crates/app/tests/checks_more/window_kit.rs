use app::lang::{t, Key};
use std::path::PathBuf;

fn window_shell(ctx: &eravon_ui::egui::Context) -> app::shell::Shell {
    super::vault_open();
    app::shell::Shell::boot(eravon_ui::skin::dress(ctx))
}

fn seller_with_a_draft(tag: &str) -> app::shell::Shell {
    seller_on(tag, "goods")
}

fn seller_on(tag: &str, page: &str) -> app::shell::Shell {
    use app::house::i18n::Lang;
    let root = std::env::temp_dir().join(format!("ev-kit-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (data, home) = (root.join("data"), root.join("home"));
    std::fs::create_dir_all(&data).expect("data root");
    std::fs::create_dir_all(&home).expect("home");
    let (pin, now) = ("Qw7Rt2Lp", "1758412800");
    let data_s = data.display().to_string();
    let argv: Vec<String> = ["--chain", "1", "--data", &data_s, "--writer", "j", "--now", now, "--passcode", pin, "--phrase", "test test test test test test test test test test test junk"].iter().map(|x| x.to_string()).collect();
    let flags = eravon_cli::shared::Flags::read(&argv).expect("the init's flags");
    let made = eravon_cli::seller::run("vault-init", &flags).expect("vault-init runs");
    let made = String::from_utf8_lossy(&eravon_literals::json::write(&made)).into_owned();
    assert!(made.contains("\"ok\":true"), "vault-init: {made}");
    let script = r#"{"steps":[{"do":"set-way","to":"http://127.0.0.1:9"},{"do":"page","to":"goods"},{"do":"pe-new"},{"do":"pe-set","k":"name","v":"rail"},{"do":"pe-save"},{"do":"pe-leave"},{"do":"page","to":"PAGE"}]}"#.replace("PAGE", page);
    let r = app::house::drive::Run { data: &data_s, lang: Lang::Zh, budget_ms: 4000, now: 1_758_412_800, door_tallied: Default::default(), registries: Vec::new(), home: home.display().to_string(), passcode: Some(pin.to_string()) };
    match app::house::drive::run(script.as_bytes(), &r) {
        Ok(d) => d.shell,
        Err(e) => panic!("the drive run: {e}"),
    }
}

#[test]
fn a_rail_item_shows_its_views_own_page() {
    if super::alone_in(module_path!(), "a_rail_item_shows_its_views_own_page") {
        return;
    }
    let ctx = eravon_ui::egui::Context::default();
    let _ = eravon_ui::skin::dress(&ctx);
    let shell = seller_with_a_draft("rail");
    let (_, walk) = app::window::probe_rail_walk(&ctx, shell, 1180.0, 760.0);
    let mut seen = 0;
    for w in &walk {
        if let (Some(detail), Some(back)) = (&w.detail, &w.from_elsewhere) {
            seen += 1;
            assert_eq!(back, &w.entered, "{}: from another view, its own page", w.item);
            assert_eq!(w.forward.as_ref(), Some(detail), "{}: the page left there is one step forward", w.item);
        }
    }
    assert!(seen > 0, "a view with a detail page was walked: {walk:?}");
}

#[test]
fn a_window_not_shown_still_does_its_own_turn() {
    if super::alone_in(module_path!(), "a_window_not_shown_still_does_its_own_turn") {
        return;
    }
    let ctx = eravon_ui::egui::Context::default();
    let _ = eravon_ui::skin::dress(&ctx);
    let shell = seller_with_a_draft("own-turn");
    assert!(!shell.desk.data.is_empty(), "the desk stands on the home opened");
    let before = shell.desk.sh.links.len();
    let mut w = app::window::UnseenProbe::new(shell);
    app::house::openurl::push("eravon://not-a-link-kind".to_string());
    for _ in 0..3 {
        w.pass(&ctx, 0.01);
    }
    assert_eq!(w.shell().desk.sh.links.len(), before + 1, "the link delivered was taken in passes not drawn");
}

#[test]
fn a_desktop_task_keeps_its_reads_in_the_sealed_room() {
    if super::alone_in(module_path!(), "a_desktop_task_keeps_its_reads_in_the_sealed_room") {
        return;
    }
    let shell = seller_with_a_draft("keeper");
    assert!(shell.unlocked());
    assert!(app::kinds::Kind::Orders.keeps_reads() && app::kinds::Kind::Door.keeps_reads() && !app::kinds::Kind::Sync.keeps_reads());
    let k = app::kinds::Kind::keeper().expect("a keeper on this machine");
    let part = eravon_chain::settled::NOTES;
    k.save(part, b"{\"form\":\"probe\"}").expect("the probe part is kept");
    assert_eq!(k.load(part).as_deref(), Some(&b"{\"form\":\"probe\"}"[..]), "sealed with the master key the desktop holds, and read back");
    let sealed = std::fs::read(app::home::machine_dir().expect("machine").join(eravon_send::checked::DIR).join(eravon_send::checked::logs_file(part))).expect("written");
    assert!(!String::from_utf8_lossy(&sealed).contains("probe"), "sealed, not in the clear");
}

#[test]
fn a_window_left_alone_wakes_for_the_refresh_period() {
    if super::alone_in(module_path!(), "a_window_left_alone_wakes_for_the_refresh_period") {
        return;
    }
    let ctx = eravon_ui::egui::Context::default();
    let _ = eravon_ui::skin::dress(&ctx);
    let shell = seller_with_a_draft("wake");
    let mut w = app::window::UnseenProbe::new(shell);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while w.shell().house_busy() && std::time::Instant::now() < until {
        w.pass(&ctx, 0.01);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    w.shell().desk.clock = Some(1_000);
    w.shell().desk.sh.refresh_at = Some(1_000);
    w.shell().desk.sh.refresh_every = 60;
    w.shell().desk.period_at = Some(1_000);
    let mut woke = w.pass_wakes(&ctx, 0.01);
    for _ in 0..20 {
        if woke >= std::time::Duration::from_secs(1) {
            break;
        }
        woke = w.pass_wakes(&ctx, 0.01);
    }
    assert!(woke <= std::time::Duration::from_secs(60) && woke >= std::time::Duration::from_secs(59), "the next pass at the period: {woke:?}");
    w.shell().desk.clock = Some(1_060);
    let _ = w.pass_wakes(&ctx, 0.01);
    assert_eq!(w.shell().desk.sh.refresh_at, Some(1_060), "the pass that woke started the period's refresh");
    let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while w.shell().house_busy() && std::time::Instant::now() < until {
        w.pass(&ctx, 0.01);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert_eq!(w.shell().desk.period_at, Some(1_060));
    w.shell().desk.sh.refresh_at = Some(1_110);
    w.shell().desk.clock = Some(1_120);
    let _ = w.pass_wakes(&ctx, 0.01);
    assert_eq!((w.shell().desk.period_at, w.shell().desk.sh.refresh_at), (Some(1_120), Some(1_110)), "victim: a seller whose script asks every few seconds: the round that updates products comes at its own time, whatever was read since");
}

#[test]
fn a_drop_no_zone_took_is_said() {
    if super::alone_in(module_path!(), "a_drop_no_zone_took_is_said") {
        return;
    }
    let ctx = eravon_ui::egui::Context::default();
    let _ = eravon_ui::skin::dress(&ctx);
    let (_, toast) = app::window::probe_drop_untaken(&ctx, seller_with_a_draft("drop"), false, &["/x/a.zip".to_string()], 1180.0, 760.0);
    assert!(toast.as_deref() != Some(t(Key::DropNotHere)), "the products list takes a dropped file as a product bundle: {toast:?}");
    let shell = seller_on("drop", "wallet");
    let (shell, toast) = app::window::probe_drop_untaken(&ctx, shell, false, &["/x/a.txt".to_string()], 1180.0, 760.0);
    assert_eq!(toast.as_deref(), Some(t(Key::DropNotHere)), "on a page that takes no files");
    let (_, toast) = app::window::probe_drop_untaken(&ctx, shell, true, &["/x/a.txt".to_string()], 1180.0, 760.0);
    assert_eq!(toast.as_deref(), Some(t(Key::DropCloseSheet)), "over a sheet");
}

#[test]
fn a_dropped_file_list_reads_into_local_paths() {
    use app::platform::drops::paths_of_uri_list;
    let list = b"# a comment\r\nfile:///srv/u/%E5%8E%9F%E4%BB%B6%20one.txt\r\nfile://localhost/srv/two\r\nfile:///tmp/three?x=1\r\n\r\n";
    assert_eq!(paths_of_uri_list(list), vec![PathBuf::from("/srv/u/原件 one.txt"), PathBuf::from("/srv/two"), PathBuf::from("/tmp/three")]);
    let bad = b"file://elsewhere/srv/u/a\nhttps://example.com/b\nfile:///srv/u/c%4\nfile:///srv/u/d%zz\nfile:///srv/u/e%00f\nfile:relative\nfile:///srv/u/kept\n";
    assert_eq!(paths_of_uri_list(bad), vec![PathBuf::from("/srv/u/kept")], "the bad lines left out, the good one kept");
    assert!(paths_of_uri_list(b"").is_empty());
}

#[test]
fn a_drag_hovers_only_over_this_window_and_a_drop_lands_once() {
    use app::platform::drops::{Drops, Watcher};
    let shared = std::sync::Arc::new(std::sync::Mutex::new(Drops::default()));
    let w = Watcher::over(shared.clone());
    let feed = |f: &dyn Fn(&mut Drops)| f(&mut shared.lock().expect("the state"));
    feed(&|d| d.entered(false, true));
    assert!(!w.hovering(), "another surface");
    feed(&|d| d.entered(true, false));
    assert!(!w.hovering(), "not a list of files");
    feed(&|d| d.entered(true, true));
    assert!(w.hovering());
    feed(&|d| d.left());
    assert!(!w.hovering(), "dragged away");
    feed(&|d| d.entered(true, true));
    feed(&|d| d.delivered(b"file:///srv/u/a.txt\r\nfile:///srv/u/b\r\n"));
    assert!(!w.hovering(), "dropped: no longer hovering");
    assert_eq!(w.take(), vec![PathBuf::from("/srv/u/a.txt"), PathBuf::from("/srv/u/b")]);
    assert!(w.take().is_empty(), "once");
}

#[test]
fn a_drop_keeps_where_the_pointer_last_was_until_it_lands() {
    use app::platform::drops::{Drops, Watcher};
    let shared = std::sync::Arc::new(std::sync::Mutex::new(Drops::default()));
    let w = Watcher::over(shared.clone());
    let feed = |f: &dyn Fn(&mut Drops)| f(&mut shared.lock().expect("the state"));
    assert_eq!(w.at(), None, "no drag yet: no place");
    feed(&|d| {
        d.entered(true, true);
        d.moved(10.0, 20.0);
    });
    assert_eq!(w.at(), Some((10.0, 20.0)), "where it came in");
    feed(&|d| d.moved(300.5, 40.25));
    assert_eq!(w.at(), Some((300.5, 40.25)), "where it moved to");
    feed(&|d| d.left());
    feed(&|d| d.delivered(b"file:///srv/u/a.txt\r\n"));
    assert_eq!(w.at(), Some((300.5, 40.25)), "the place it was let go stays for the frame the files land in");
    assert_eq!(w.take(), vec![PathBuf::from("/srv/u/a.txt")]);
}

#[test]
fn the_window_feeds_the_pieces_drag_into_the_frame() {
    let a = PathBuf::from("/x/a");
    let b = PathBuf::from("/x/b");
    assert_eq!(app::window::probe_feed_drops(false, Vec::new(), vec![a.clone()]), (0, vec![a.clone()]), "nothing from the piece: as given");
    assert_eq!(app::window::probe_feed_drops(true, Vec::new(), Vec::new()), (1, Vec::new()));
    assert_eq!(app::window::probe_feed_drops(false, vec![b.clone()], vec![a.clone()]), (0, vec![a, b]));
}

#[test]
fn a_folder_has_the_dialog_too() {
    use app::platform::Pick;
    let ctx = eravon_ui::egui::Context::default();
    let shell = window_shell(&ctx);
    let (shell, r) = app::window::probe_pick_which(&ctx, shell, false, false, 1180.0, 760.0);
    assert!(!r.asked && r.opened == vec![Pick::FileOrFolder], "where nothing is asked first: the dialog at once: {r:?}");
    let (shell, r) = app::window::probe_pick_which(&ctx, shell, true, true, 1180.0, 760.0);
    assert!(r.asked && r.texts.iter().any(|x| x == t(Key::PickWhich)), "{r:?}");
    assert_eq!(r.opened, vec![Pick::Folder], "the folder key: a folder dialog");
    let (_, r) = app::window::probe_pick_which(&ctx, shell, true, false, 1180.0, 760.0);
    assert_eq!(r.opened, vec![Pick::File], "the file key: a file dialog");
}

#[test]
fn a_system_whose_dialog_takes_one_kind_at_a_time_asks_first() {
    assert_eq!(app::platform::ONE_DIALOG_TAKES_BOTH, cfg!(target_os = "macos"), "macOS: one dialog takes a file or a folder; Linux and Windows: one kind at a time");
    assert_eq!(app::platform::asks_file_or_folder(), !app::platform::ONE_DIALOG_TAKES_BOTH);
}

#[test]
fn the_piece_receives_drops_only_where_the_windowing_layer_does_not() {
    use app::platform::{backend_of, drops, Backend};
    use drops::Devices::{Every, NewestOnly};
    let plain = ["wl_compositor", "wl_seat", "wl_data_device_manager", "xdg_wm_base"];
    assert_eq!(drops::devices_of_globals(plain), Every, "no gtk_shell1: every device has the drags");
    assert_eq!(drops::devices_of_globals(plain.into_iter().chain(["gtk_shell1"])), NewestOnly, "gtk_shell1: the newest alone");
    assert!(drops::binds_beside_clipboard(Every));
    assert!(!drops::binds_beside_clipboard(NewestOnly), "beside the clipboard's, one of the two would go without");
    let (x, empty) = (Some(std::ffi::OsStr::new(":0")), Some(std::ffi::OsStr::new("")));
    for display in [x, empty, None] {
        assert_eq!(backend_of(Some(Every), display), Backend::Default, "every device: a Wayland window, whatever X display ({display:?})");
        assert_eq!(backend_of(None, display), Backend::Default, "no compositor read: as the windowing layer picks ({display:?})");
    }
    assert_eq!(backend_of(Some(NewestOnly), x), Backend::X11, "the newest alone with an X display: X11");
    assert_eq!(backend_of(Some(NewestOnly), empty), Backend::Default, "an empty one names none");
    assert_eq!(backend_of(Some(NewestOnly), None), Backend::Default, "no X display: a Wayland window, the piece binding none");
    let mut cell = 0u8;
    let p = (&mut cell as *mut u8).cast::<std::ffi::c_void>();
    assert!(drops::taken_here(drops::Window::Wayland { display: p, surface: p }), "a Wayland window: the piece");
    assert!(!drops::taken_here(drops::Window::Other), "an X11 window (or any other): the windowing layer's own");
    assert!(!drops::taken_here(drops::Window::Wayland { display: std::ptr::null_mut(), surface: p }), "no display given: nothing");
    let w = drops::watch(drops::Window::Other, std::sync::Arc::new(|| ()));
    assert!(w.is_none(), "nothing started for an X11 window");
    drops::Watcher::over(std::sync::Arc::new(std::sync::Mutex::new(drops::Drops::default()))).stop();
    #[cfg(not(target_os = "linux"))]
    assert_eq!(app::platform::window_backend(), Backend::Default, "macOS and Windows: as the windowing layer picks");
}

#[test]
fn the_window_stops_the_piece_once_as_it_closes() {
    use app::platform::drops;
    let n = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let m = n.clone();
    let ctx = eravon_ui::egui::Context::default();
    let shell = window_shell(&ctx);
    let w = drops::Watcher::stopped_by(std::sync::Arc::new(std::sync::Mutex::new(drops::Drops::default())), std::sync::Arc::new(move || {
        m.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }));
    let (_, gone) = app::window::probe_close_with_drops(shell, w);
    assert!(gone, "the window no longer holds the piece");
    assert_eq!(n.load(std::sync::atomic::Ordering::SeqCst), 1);
}

#[test]
fn every_sheet_the_window_draws_is_counted_as_up() {
    let ctx = eravon_ui::egui::Context::default();
    super::vault_open();
    let shell = app::shell::Shell::boot(eravon_ui::skin::dress(&ctx));
    let (_, each) = app::window::probe_each_sheet_is_one(shell);
    assert_eq!(each.len(), 4);
    for (name, up) in each {
        assert!(up, "{name} is a sheet up");
    }
}

#[test]
fn a_link_that_arrives_brings_the_window_forward_and_wakes_it() {
    if super::alone_in(module_path!(), "a_link_that_arrives_brings_the_window_forward_and_wakes_it") {
        return;
    }
    let ctx = eravon_ui::egui::Context::default();
    let _ = eravon_ui::skin::dress(&ctx);
    let mut w = app::window::UnseenProbe::new(seller_with_a_draft("arrive"));
    w.pass(&ctx, 0.01);
    let _ = ctx.run_ui(eravon_ui::egui::RawInput::default(), |_| {});
    app::house::openurl::push("eravon://not-a-link-kind".to_string());
    assert!(ctx.has_requested_repaint(), "the arrival asks for a frame");
    let out = ctx.run_ui(eravon_ui::egui::RawInput::default(), |_| {});
    let cmds = out.viewport_output.get(&eravon_ui::egui::ViewportId::ROOT).map(|v| v.commands.clone()).unwrap_or_default();
    assert!(cmds.contains(&eravon_ui::egui::ViewportCommand::Focus), "{cmds:?}");
    assert!(cmds.contains(&eravon_ui::egui::ViewportCommand::Minimized(false)), "{cmds:?}");
}

fn stored_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let crc = |b: &[u8]| {
        let mut c = 0xFFFF_FFFFu32;
        for x in b {
            c ^= u32::from(*x);
            for _ in 0..8 {
                c = if c & 1 == 1 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
            }
        }
        !c
    };
    let (mut out, mut central) = (Vec::new(), Vec::new());
    for (name, body) in entries {
        let at = out.len() as u32;
        let head = |sig: u32, central: bool| {
            let mut h: Vec<u8> = sig.to_le_bytes().to_vec();
            if central {
                h.extend(0x0314u16.to_le_bytes());
            }
            h.extend(20u16.to_le_bytes());
            h.extend([0u8; 8]);
            h.extend(crc(body).to_le_bytes());
            h.extend((body.len() as u32).to_le_bytes());
            h.extend((body.len() as u32).to_le_bytes());
            h.extend((name.len() as u16).to_le_bytes());
            h.extend(0u16.to_le_bytes());
            if central {
                h.extend([0u8; 6]);
                h.extend((0o100_644u32 << 16).to_le_bytes());
                h.extend(at.to_le_bytes());
            }
            h.extend(name.as_bytes());
            h
        };
        out.extend(head(0x0403_4b50, false));
        out.extend(*body);
        central.extend(head(0x0201_4b50, true));
    }
    let cd = out.len() as u32;
    out.extend(&central);
    out.extend(0x0605_4b50u32.to_le_bytes());
    out.extend([0u8; 4]);
    out.extend((entries.len() as u16).to_le_bytes());
    out.extend((entries.len() as u16).to_le_bytes());
    out.extend((central.len() as u32).to_le_bytes());
    out.extend(cd.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out
}

#[test]
fn a_bundle_preview_lists_its_products_while_a_token_is_missing_and_reads_again_on_coming_back() {
    if super::alone_in(module_path!(), "a_bundle_preview_lists_its_products_while_a_token_is_missing_and_reads_again_on_coming_back") {
        return;
    }
    use app::house::i18n::Lang;
    let shell = seller_on("bundle", "goods");
    let data = shell.desk.data.clone();
    let root = std::path::Path::new(&data).parent().expect("the root").to_path_buf();
    let json = r#"{"candidates":[{"address":"0x00000000000000000000000000000000000000d1","kind":"judge","label":"甲"}],"chains":[1],"drafts":[{"deliveryNote":"","description":"好","ladder":[{"name":"驳回","pct":"0"},{"name":"全额","pct":"100"}],"name":"海报","price":"12.5","t1":"7","t2":"3"},{"deliveryNote":"","description":"好","ladder":[{"name":"驳回","pct":"0"},{"name":"全额","pct":"100"}],"name":"课程","price":"8","t1":"7","t2":"3"}],"files":[],"from":{"name":"圣山市场","url":"https://shop.example"},"token":"MOCK","v":"eravon.goods.bundle/1"}"#;
    let zip = root.join("b.zip");
    std::fs::write(&zip, stored_zip(&[("bundle.json", json.as_bytes())])).expect("the bundle");
    let mut seen: Vec<(usize, usize, bool, Option<String>, app::house::seller::bundle::Leave)> = Vec::new();
    let mut own = |sh: &mut app::shell::Shell, name: &str, _a: &eravon_literals::json::In| -> Option<Result<String, String>> {
        if name != "snap" {
            return None;
        }
        let g = sh.desk.sh.seller.goods.as_ref()?;
        let v = g.bundle.as_ref()?;
        let tokens = v.gaps.iter().any(|x| matches!(x, app::house::seller::bundle::Gap::Token { .. }));
        seen.push((v.products.len(), v.total(), tokens, g.bundle_refused.as_ref().map(|r| r.0.clone()), v.leave()));
        Some(Ok("snap".into()))
    };
    let script = format!(
        r#"{{"steps":[{{"do":"set-way","to":"http://127.0.0.1:9"}},{{"do":"page","to":"goods"}},{{"do":"pe-bundle-import","file":"{}"}},{{"do":"snap"}},{{"do":"page","to":"settings"}},{{"do":"set-token-add","a":"0x00000000000000000000000000000000000000e7","label":"MOCK","d":"18"}},{{"do":"page","to":"goods"}},{{"do":"snap"}}]}}"#,
        zip.display().to_string().replace('\\', "\\\\")
    );
    let r = app::house::drive::Run { data: &data, lang: Lang::Zh, budget_ms: 4000, now: 1_758_412_800, door_tallied: Default::default(), registries: Vec::new(), home: root.join("home").display().to_string(), passcode: Some("Qw7Rt2Lp".to_string()) };
    if let Err(e) = app::house::drive::run_with(script.as_bytes(), &r, &mut own) {
        panic!("the drive run: {e}");
    }
    assert_eq!(seen.len(), 2, "both snapshots: {seen:?}");
    let (products, saved, token_gap, refused, leave) = seen[0].clone();
    assert_eq!((products, saved, token_gap, refused, leave), (2, 0, true, None, app::house::seller::bundle::Leave::Close), "victim: a seller shown no products while the token is missing, then told they are kept as drafts");
    let (products, _, token_gap, refused, _) = seen[1].clone();
    assert_eq!(products, 2);
    assert!(!token_gap, "coming back reads the token just added: {:?}", seen[1]);
    assert_eq!(refused.as_deref(), Some(eravon_cli::deskops::bundle::E_BUNDLE_CANDS_UNREAD), "with the token there the import runs again on its own and goes on to read the judge, which no node here answers");
}

#[test]
fn a_go_key_turns_the_window_to_the_page_and_section_it_names() {
    if super::alone_in(module_path!(), "a_go_key_turns_the_window_to_the_page_and_section_it_names") {
        return;
    }
    use app::house::i18n::Lang;
    use app::house::seller::bundle::{gap_go, Gap};
    let shell = seller_on("gokey", "goods");
    let data = shell.desk.data.clone();
    drop(shell);
    let root = std::path::Path::new(&data).parent().expect("the root").to_path_buf();
    let gaps = [
        (Gap::Token { product: "x".into(), chain: 1 }, Some("Settings.tokens")),
        (Gap::Node(1), Some("Settings.network")),
        (Gap::Cand { candidate: "c".into(), name: "n".into(), detail: String::new() }, None),
        (Gap::Payout, None),
    ];
    for (g, want) in gaps {
        let (page, section) = gap_go(&g).expect("a gap with a page");
        let step = match section {
            Some(s) => format!(r#"{{"do":"page","to":"{page}","section":"{s}"}}"#),
            None => format!(r#"{{"do":"page","to":"{page}"}}"#),
        };
        let script = format!(r#"{{"steps":[{{"do":"win"}},{{"do":"page","to":"goods"}},{step}]}}"#);
        let r = app::house::drive::Run { data: &data, lang: Lang::Zh, budget_ms: 4000, now: 1_758_412_800, door_tallied: Default::default(), registries: Vec::new(), home: root.join("home").display().to_string(), passcode: Some("Qw7Rt2Lp".to_string()) };
        let d = app::house::drive::run(script.as_bytes(), &r).unwrap_or_else(|e| panic!("the drive run: {e}"));
        let win = d.shell.desk.sh.win.as_ref().map(|o| String::from_utf8_lossy(&eravon_literals::json::write(o)).into_owned()).unwrap_or_default();
        let route = win.split("\"route\":\"").nth(1).and_then(|x| x.split('"').next()).unwrap_or_default().to_string();
        match want {
            Some(w) => assert_eq!(route, w, "victim: a seller sent by a go key to the settings home and left to find the section there: {win}"),
            None => assert!(!route.is_empty() && !route.starts_with("Settings") && route != "Goods", "victim: a seller whose go key left the page where it was: {win}"),
        }
    }
}
