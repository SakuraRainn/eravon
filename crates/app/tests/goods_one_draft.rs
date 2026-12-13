#![cfg(unix)]

use app::action::{apply, Action, Applied};
use app::house::act::Act;
use app::house::action::Action as Step;

const PIN: &str = "Qw7Rt2Lp";
const NOW: &str = "1758412800";

fn step(sh: &mut app::shell::Shell, s: Step, args: &[(&str, &str)]) -> Result<String, String> {
    match apply(sh, Action::House(Act::with(s, args))) {
        Applied::House(said) => said,
        other => Err(format!("{other:?}")),
    }
}

fn still(sh: &mut app::shell::Shell) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while (sh.house_busy() || app::task::Kind::ALL.iter().any(|k| sh.tasks.in_flight(*k))) && std::time::Instant::now() < until {
        let _ = sh.drain_at(0.0);
        sh.house_tick();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let _ = sh.drain_at(0.0);
}

fn rows_named(data: &str, me: &str, name: &str) -> usize {
    eravon_goods::goods::list(data, me, "").expect("the product table reads").iter().filter(|r| r.name == name).count()
}

fn open_new(sh: &mut app::shell::Shell, name: &str) {
    step(sh, Step::Page, &[("to", "goods")]).expect("goods page");
    step(sh, Step::PeNew, &[]).expect("a new product");
    step(sh, Step::PeSet, &[("k", "name"), ("v", name)]).expect("its name");
}

#[test]
fn one_editing_of_a_product_lands_on_one_product_however_saves_and_leaving_interleave() {
    use app::house::i18n::Lang;
    let root = std::env::temp_dir().join(format!("ev-one-draft-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (data, home) = (root.join("data"), root.join("home"));
    std::fs::create_dir_all(&data).expect("data root");
    std::fs::create_dir_all(&home).expect("home");
    eravon_store::writer::machine_at(Some(root.join("machine")));
    let data_s = data.display().to_string();
    let argv: Vec<String> = ["--chain", "1", "--data", &data_s, "--writer", "j", "--now", NOW, "--passcode", PIN, "--phrase", "test test test test test test test test test test test junk"].iter().map(|x| x.to_string()).collect();
    let flags = eravon_cli::shared::Flags::read(&argv).expect("the init's flags");
    let made = eravon_cli::seller::run("vault-init", &flags).expect("vault-init runs");
    let made = String::from_utf8_lossy(&eravon_literals::json::write(&made)).into_owned();
    assert!(made.contains("\"ok\":true"), "vault-init: {made}");
    let script = r#"{"steps":[{"do":"set-way","to":"http://127.0.0.1:9"},{"do":"page","to":"goods"}]}"#;
    let r = app::house::drive::Run { data: &data_s, lang: Lang::Zh, budget_ms: 4000, now: 1_758_412_800, door_tallied: Default::default(), registries: Vec::new(), home: home.display().to_string(), passcode: Some(PIN.to_string()) };
    let mut sh = app::house::drive::run(script.as_bytes(), &r).expect("the drive run").shell;
    let me = sh.desk.addr.clone();

    open_new(&mut sh, "甲");
    step(&mut sh, Step::PeSave, &[]).expect("the save starts");
    step(&mut sh, Step::Page, &[("to", "orders")]).expect("a leave while the save runs");
    assert!(sh.desk.sh.seller.goods.as_ref().and_then(|g| g.edit.as_ref()).is_some_and(|e| e.ask.is_none()), "no second ask while the save runs");
    still(&mut sh);
    let _ = step(&mut sh, Step::PeAsk, &[("a", "save")]);
    still(&mut sh);
    assert_eq!(rows_named(&data_s, &me, "甲"), 1, "victim: a seller who pressed leave again while the save ran and saved again finds two drafts");

    open_new(&mut sh, "乙");
    step(&mut sh, Step::PeSave, &[]).expect("the save starts");
    assert!(step(&mut sh, Step::PeSave, &[]).is_err(), "a second save while one runs is refused");
    assert!(step(&mut sh, Step::PePublish, &[]).is_err(), "and so is a publish");
    still(&mut sh);
    step(&mut sh, Step::PeSet, &[("k", "price"), ("v", "2")]).expect("a change after it landed");
    step(&mut sh, Step::PeSave, &[]).expect("saving again");
    still(&mut sh);
    assert_eq!(rows_named(&data_s, &me, "乙"), 1, "victim: a seller who saved a new product twice finds two");

    open_new(&mut sh, "丙");
    step(&mut sh, Step::PeSave, &[]).expect("the draft is saved");
    still(&mut sh);
    step(&mut sh, Step::PePublish, &[]).expect("the draft is published");
    still(&mut sh);
    assert_eq!(rows_named(&data_s, &me, "丙"), 1, "victim: a seller who published a draft finds the draft left beside it");
    let _ = std::fs::remove_dir_all(&root);
}
