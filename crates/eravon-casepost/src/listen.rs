use crate::host::{Host, Said};
use crate::outbox::Outbox;
use crate::post::Pulled;
use std::time::Duration;

pub const EVERY: Duration = Duration::from_secs(20);

pub fn round(h: &dyn Host, ob: Option<&dyn Outbox>) -> Result<Pulled, Said> {
    crate::post::pull_all(h, ob)
}
