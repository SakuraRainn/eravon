pub mod addrbook;
pub mod bo;
pub mod case;
pub mod complaint;
pub mod export;
pub mod face;
pub mod figure;
pub mod home;
pub mod order;
pub mod pay;
pub mod queue;
pub mod said;
pub mod settings;
pub mod swap;
pub mod wallet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shade {
    Ok,
    Warn,
    Bad,
    Grey,
    Blue,
}

impl Shade {
    pub fn word(self) -> &'static str {
        match self {
            Shade::Ok => "ok",
            Shade::Warn => "warn",
            Shade::Bad => "bad",
            Shade::Grey => "grey",
            Shade::Blue => "blue",
        }
    }
}
