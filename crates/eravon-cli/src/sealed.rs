use eravon_seal::keybox::{self, Vault};
use eravon_seal::{Code, Trouble};

pub use crate::home::{open_session as open, store_refused as refused, this_machines};

pub(crate) struct Unlocked {
    pub(crate) account: String,
}

pub(crate) const UNFOUND: &str = "\u{0}machine unfound\u{0}";

pub(crate) fn unfound(e: &eravon_os::machine::Unread) -> String {
    let (token, detail) = unread_word(e);
    format!("{UNFOUND}{token}\u{0}{detail}")
}

fn unlock(now: u64, open: &mut dyn FnMut(u64, Option<&str>)) {
    let pass = std::env::var_os(eravon_seal::credential::PASS_ENV).map(|v| v.into_string().unwrap_or_else(|_| String::from("\u{0}")));
    open(now, pass.as_deref());
    drop(pass);
}

pub fn by_credential<T>(now: u64, open: impl FnOnce(u64, Option<&str>) -> Result<T, Trouble>) -> Result<T, Trouble> {
    let mut open = Some(open);
    let mut got = None;
    unlock(now, &mut |now, pass| {
        if let Some(o) = open.take() {
            got = Some(o(now, pass));
        }
    });
    got.unwrap_or_else(|| Err(Trouble::new(Code::CredentialPassMissing, String::new())))
}

pub(crate) fn unlocked(now: u64, home: &std::path::Path) -> Result<Unlocked, Trouble> {
    let machine = crate::desk::machine_of(home).map_err(|e| Trouble::new(Code::CredentialMissing, unfound(&e)))?;
    let account = eravon_seal::credential::find(&machine)?;
    let mk = by_credential(now, |now, pass| eravon_seal::credential::open(&machine, &account, now, pass))?;
    let mk: [u8; 32] = mk.bytes().try_into().map_err(|_| Trouble::new(Code::CredentialShape, account.clone()))?;
    keybox::hold_master(&mk);
    let vault = Vault::new(machine.clone(), eravon_seal::places::keybox_file_for(&account), eravon_seal::places::keybox_lock_file_for(&account));
    if !keybox::master_is_this(&vault)? {
        eravon_seal::credential::remove(&machine, &account)?;
        return Err(Trouble::new(Code::CredentialShape, format!("{} master", eravon_seal::credential::path(&machine, &account).display())));
    }
    eravon_chain::action::keep_in(std::sync::Arc::new(eravon_send::checked::Logs(eravon_send::checked::Sealed(machine.clone()))));
    Ok(Unlocked { account })
}

pub fn word(c: Code) -> String {
    let mut out = String::new();
    for (i, ch) in format!("{c:?}").chars().enumerate() {
        if ch.is_ascii_uppercase() && i > 0 {
            out.push('_');
        }
        out.push(ch.to_ascii_uppercase());
    }
    out
}

pub(crate) fn unread_word(e: &eravon_os::machine::Unread) -> (&'static str, String) {
    use eravon_os::machine::Unread;
    match e {
        Unread::NoHome => ("NO_HOME", eravon_os::HOME_VAR.to_string()),
        Unread::NotAbsolute(p) => ("NOT_ABSOLUTE", p.display().to_string()),
        Unread::PointerShape(p) => ("POINTER_SHAPE", p.display().to_string()),
        Unread::Pointer(p, err) => ("POINTER_UNREAD", format!("{}: {err}", p.display())),
    }
}
