#![deny(unsafe_code)]
#![cfg_attr(not(feature = "desktop"), allow(dead_code))]

pub mod action;
pub mod app_name;
pub mod auditx;
pub mod chainpages;
pub mod cli_local;
pub mod cli_port;
pub mod about;
pub mod door;
pub mod ethbridge;
pub mod firstrun;
pub mod landing;
pub mod house;
#[allow(unsafe_code)]
pub mod platform;
pub mod kinds;
pub use eravon_vault::{
    backup, chainx, cryptx, deploy, family, fault, feature, home, identity, key, keybox, keystore, landwire, lang, local, machine,
    names, places, reads, records, register, rekey, roles, settings, trace, when,
};
pub mod lockwire;
pub mod md;
pub use lockwire as lock;
pub mod secret {
    pub use eravon_ui::secret::*;
}
pub mod nav;
pub mod notifier;
pub mod own;
pub mod probe;
pub mod proxycells;
pub mod same_power;
pub use eravon_qr as qr;
pub mod shell;
pub mod steps;
pub mod task;
pub mod update;
pub mod update_phone;
#[cfg(feature = "desktop")]
pub mod window;
