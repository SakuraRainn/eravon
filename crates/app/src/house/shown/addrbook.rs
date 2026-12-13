use eravon_literals::json::Out;

pub fn shown(sh: &crate::shell::Shell) -> Vec<(&'static str, Out)> {
    let d = &sh.desk;
    let Some(b) = d.sh.addrbook.as_ref() else { return vec![("state", Out::S("loading".into()))] };
    vec![("book", b.rows(&d.book_q, d.book_bad.as_ref())), ("state", Out::S("ready".into()))]
}
