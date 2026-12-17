pub mod files;
pub mod judge;
pub mod keys;
pub mod relay;

pub trait Duplex: std::io::Read + std::io::Write + Send {}

impl<T: std::io::Read + std::io::Write + Send> Duplex for T {}

type Wrapper = dyn Fn(std::net::TcpStream) -> Option<Box<dyn Duplex>> + Send + Sync;

#[derive(Clone, Default)]
pub struct Tls(pub Option<std::sync::Arc<Wrapper>>);

impl std::fmt::Debug for Tls {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() { "https" } else { "http" })
    }
}

#[derive(Clone, Debug, Default)]
pub struct Knobs {
    pub auth_wraps: bool,
    pub max_message: Option<usize>,
    pub need_agent: bool,
    pub media_only: bool,
    pub files_max: Option<u64>,
    pub files_keys: Vec<String>,
    pub swap_bytes: bool,
    pub gone: bool,
    pub slow_ms: u64,
    pub refuse_to: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    pub files_ms: std::sync::Arc<std::sync::atomic::AtomicU64>,
    pub tls: Tls,
    pub pace_ms: u64,
    pub get_keys: Vec<String>,
}

pub const ROOT_DER: &[u8] = include_bytes!("../../../eravon-net/tests/fixtures/tls/ca.crt.der");

pub fn root_pem() -> String {
    let b = eravon_casepost::b64::std_encode(ROOT_DER);
    let lines: Vec<&str> = b.as_bytes().chunks(64).map(|c| std::str::from_utf8(c).unwrap_or_default()).collect();
    format!("-----BEGIN CERTIFICATE-----\n{}\n-----END CERTIFICATE-----\n", lines.join("\n"))
}

pub struct Running {
    pub relay: String,
    pub files: String,
}

pub fn start(k: &Knobs) -> std::io::Result<Running> {
    let relay = relay::start(k)?;
    let files = files::start(k)?;
    Ok(Running { relay, files })
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}
