use std::path::Path;

fn sources() -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/src/main/kotlin/com/kaptonia/eravon/app");
    let mut out: Vec<(String, String)> = std::fs::read_dir(&dir)
        .expect("the phone's sources")
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "kt"))
        .map(|e| (e.file_name().to_string_lossy().to_string(), std::fs::read_to_string(e.path()).expect("a source")))
        .collect();
    out.sort();
    out
}

#[test]
fn every_dialog_and_sheet_of_the_phone_puts_its_leaving_key_through_the_one_foot() {
    let all = sources();
    assert!(all.iter().any(|(n, _)| n == "Foot.kt") && all.len() > 20, "the walk found the phone's sources");
    for (name, text) in &all {
        if name != "Foot.kt" {
            assert!(!text.contains("AlertDialog("), "victim: one whose cancel stands beside the confirming key again: {name} draws a dialog past Ask");
        }
        for (i, line) in text.lines().enumerate() {
            let main = line.split("SheetKeys(").nth(1).unwrap_or_default();
            assert!(!["w(\"CfBack\")", "w(\"ToastClose\")", "w(\"ModeBack\")"].iter().any(|k| main.starts_with(k)), "{name}:{} gives a leaving key the confirming key's place", i + 1);
        }
    }
}
