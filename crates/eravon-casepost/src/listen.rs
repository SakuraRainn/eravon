use crate::host::{Host, Said};
use crate::outbox::Outbox;
use crate::post::Pulled;

pub fn round(h: &dyn Host, ob: Option<&dyn Outbox>) -> Result<Pulled, Said> {
    crate::post::pull_all(h, ob)
}

pub fn facts_changed(h: &dyn Host, ob: Option<&dyn Outbox>, fan: &dyn crate::host::Fan) -> usize {
    let kept = crate::post::rejudge(h);
    let Some(set) = h.set().filter(|s| s.on) else { return kept };
    for (owner, _) in h.locals() {
        if crate::halt::on() {
            break;
        }
        crate::post::resume(h, &owner, fan);
        if let Some(ob) = ob {
            crate::outbox::tick_all(h, ob, &owner, &set);
        }
    }
    kept
}
