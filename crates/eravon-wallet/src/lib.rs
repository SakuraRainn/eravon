#![forbid(unsafe_code)]

pub mod balance;
pub mod cross;
pub mod fault;
pub mod flows;
pub mod gasless;
pub mod send;
pub mod swap;
pub mod tx;
pub mod withdraw;
pub use eravon_standard::worth;

pub mod mark {
    pub const FEATURE: eravon_literals::trace::Feature = eravon_literals::trace::Feature::P7;

    pub fn mark(feature: eravon_literals::trace::Feature) {
        eravon_literals::trace::mark(feature);
    }
}
