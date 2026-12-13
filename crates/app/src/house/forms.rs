use crate::action::Applied;
use crate::shell::Shell;

pub fn label_kept(label: &str) -> String {
    label.to_string()
}


pub fn picks_kept(fresh: crate::identity::Fresh) -> crate::identity::Fresh {
    fresh
}


pub fn fresh_kept(_shell: &mut Shell) -> Option<Applied> {
    None
}












