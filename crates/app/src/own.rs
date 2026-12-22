use std::path::Path;

pub fn home_follows(from: &Path, to: &Path) -> Result<(), crate::fault::Fault> {
    let _ = (from, to);
    Ok(())
}

pub use eravon_vault::chains::{index_by_hand, index_follows, index_prefilled};

pub type OwnStep = crate::nav::SeatStep;

pub const WALK: [crate::steps::Step; 6] = [
    crate::steps::Step::Pin,
    crate::steps::Step::Key,
    crate::steps::Step::Own(OwnStep::Network),
    crate::steps::Step::Own(OwnStep::Role),
    crate::steps::Step::Own(OwnStep::Tail),
    crate::steps::Step::Backup,
];

pub type OwnProgress = crate::nav::SeatDone;

pub const UPDATE_PAGE: &str = "https://api.github.com";

pub const UPDATE_REPO: &str = "kaptonia/eravon";

pub const UPDATE_PUBLISHER: &str = "0x3be672658efa08b9820bbebaf7c4f0e77433f878";

pub const UPDATE_DEPLOY: &str = "mainnet";

pub const UPDATE_REGISTRY: &str = registry_of(UPDATE_DEPLOY);

const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

const fn registry_of(name: &str) -> &'static str {
    let mut i = 0;
    while !same(crate::deploy::KNOWN[i].name, name) {
        i += 1;
    }
    crate::deploy::KNOWN[i].registry
}

pub fn update_host_taken() {
    if let Some(base) = eravon_literals::constants::update_host() {
        crate::update::set_source(Some(crate::update::Source { base, ..crate::update::source() }));
    }
}

pub const UPDATE_PACKAGES: [crate::update::Package; 7] = [
    update_row(crate::update::Form::Dmg, "macos", "aarch64", "ERAVON-{v}-macos-arm64.dmg"),
    update_row(crate::update::Form::Pkg, "macos", "aarch64", "ERAVON-{v}-macos-arm64.pkg"),
    update_row(crate::update::Form::Deb, "linux", "x86_64", "eravon-app_{v}_amd64.deb"),
    update_row(crate::update::Form::AppImage, "linux", "x86_64", "ERAVON-{v}-x86_64.AppImage"),
    update_row(crate::update::Form::Zip, "windows", "x86_64", "ERAVON-{v}-windows-x86_64.zip"),
    update_row(crate::update::Form::Msi, "windows", "x86_64", "ERAVON-{v}-windows-x86_64.msi"),
    update_row(crate::update::Form::Source, "", "", "eravon-{v}-src.tar.gz"),
];

const fn update_row(form: crate::update::Form, os: &'static str, arch: &'static str, name: &'static str) -> crate::update::Package {
    crate::update::Package { form, os, arch, name }
}

pub fn machine_unread(e: eravon_os::machine::Unread) -> crate::fault::Fault {
    use crate::fault::{Fault, Known};
    use eravon_os::machine::Unread;
    match e {
        Unread::NoHome => Fault::known(Known::NoHomeDir, crate::lang::both_of(|| crate::lang::t(crate::lang::Key::Tail161).to_string())),
        Unread::PointerShape(p) => Fault::known(Known::MachineShape, p.display().to_string()),
        Unread::NotAbsolute(p) => Fault::known(Known::MachineShape, format!("{}={}", eravon_os::DATA_VAR, p.display())),
        Unread::Pointer(p, e) => crate::fault::classify(&e, &p.display().to_string()),
    }
}
