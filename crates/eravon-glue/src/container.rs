use crate::onefile::{self, Caps, Shape};
use std::io::Read;
use std::path::Path;

pub use crate::onefile::Bad;

pub const MAGIC: &str = match std::str::from_utf8(eravon_recordkit::v2::tokens::ONE_FILE_MAGIC) {
    Ok(m) => m,
    Err(_) => panic!("the one-file head of kit law §4.1a is ASCII"),
};
pub const EXT: &str = "zkgrant";
pub const EXT_KIT: &str = "zkit";
pub const EXT_HAND: &str = "zkhand";
pub const MAX_TOTAL: u64 = 64 << 20;
pub const MAX_ITEMS: usize = 4096;

pub const SHAPE: Shape = Shape { magic: MAGIC, first: Some(crate::names::MANIFEST), name_ok: eravon_recordkit::kitdir::is_kit_path };

pub fn encode(pairs: &[(String, Vec<u8>)]) -> Vec<u8> {
    crate::seam_v2();
    onefile::lay(SHAPE, pairs)
}

pub fn is_container(head: &[u8]) -> bool {
    head.starts_with(MAGIC.as_bytes())
}

pub fn is_container_at(path: &Path) -> bool {
    let mut head = [0u8; 32];
    let Ok(mut f) = std::fs::File::open(path) else { return false };
    let n = f.read(&mut head).unwrap_or(0);
    is_container(&head[..n])
}

pub fn manifest_at(path: &Path) -> Option<Vec<u8>> {
    let f = std::fs::File::open(path).ok()?;
    match onefile::first(&mut std::io::BufReader::new(f), SHAPE, MAX_TOTAL) {
        Ok(Some((name, bytes))) if name == crate::names::MANIFEST => Some(bytes),
        _ => None,
    }
}

pub fn decode_from(r: &mut impl Read) -> Result<Vec<(String, Vec<u8>)>, Bad> {
    crate::seam_v2();
    onefile::decode_from(r, SHAPE, Caps { total: Some(MAX_TOTAL), items: Some(MAX_ITEMS) })
}

pub fn decode(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>, Bad> {
    decode_from(&mut &bytes[..])
}

pub fn pack_dir(dir: &Path, out: &Path) -> Result<(), PackTrouble> {
    crate::seam_v2();
    let mut names: Vec<String> = Vec::new();
    tree(dir, "", &mut names)?;
    names.sort_by(|a, b| (a != crate::names::MANIFEST, a.as_bytes()).cmp(&(b != crate::names::MANIFEST, b.as_bytes())));
    let landed = crate::landing::land_stream(crate::landing::Readers::Anyone, out, |f| {
        let mut w = onefile::Writer::start(std::io::BufWriter::new(f), SHAPE)?;
        for name in &names {
            let path = dir.join(name);
            let mut src = std::fs::File::open(&path).map_err(|e| Bad::Io(format!("open {}: {e}", path.display())))?;
            let len = src.metadata().map_err(|e| Bad::Io(format!("read metadata {}: {e}", path.display())))?.len();
            w.put(name, len, &mut src)?;
        }
        let mut buf = w.finish();
        std::io::Write::flush(&mut buf).map_err(|e| Bad::Io(e.to_string()))?;
        Ok(())
    });
    landed.map_err(|s| match s {
        crate::landing::Streamed::Fill(b) => PackTrouble::File(b),
        crate::landing::Streamed::Land(t) => PackTrouble::Land(t),
    })
}

#[derive(Debug)]
pub enum PackTrouble {
    File(Bad),
    Land(crate::landing::Trouble),
}

impl From<Bad> for PackTrouble {
    fn from(b: Bad) -> PackTrouble {
        PackTrouble::File(b)
    }
}

impl From<crate::landing::Trouble> for PackTrouble {
    fn from(t: crate::landing::Trouble) -> PackTrouble {
        PackTrouble::Land(t)
    }
}

impl PackTrouble {
    pub fn code(&self) -> &'static str {
        match self {
            PackTrouble::File(b) => b.code(),
            PackTrouble::Land(t) => t.code(),
        }
    }

    pub fn subject(&self) -> String {
        match self {
            PackTrouble::File(b) => b.subject(),
            PackTrouble::Land(t) => t.subject().to_string(),
        }
    }
}

fn tree(dir: &Path, prefix: &str, out: &mut Vec<String>) -> Result<(), Bad> {
    let read = |e: std::io::Error| Bad::Io(format!("read directory {}: {e}", dir.display()));
    for item in std::fs::read_dir(dir).map_err(read)? {
        let e = item.map_err(read)?;
        let Some(name) = e.file_name().to_str().map(str::to_string) else {
            return Err(Bad::Path(e.path().display().to_string()));
        };
        let rel = if prefix.is_empty() { name } else { format!("{prefix}/{name}") };
        let meta = std::fs::symlink_metadata(e.path()).map_err(|x| Bad::Io(format!("read metadata {}: {x}", e.path().display())))?;
        if meta.is_dir() {
            tree(&e.path(), &rel, out)?;
        } else if meta.is_file() {
            out.push(rel);
        } else {
            return Err(Bad::Path(rel));
        }
    }
    Ok(())
}

pub fn unpack_to(file: &Path, dir: &Path) -> Result<usize, Bad> {
    crate::seam_v2();
    let f = std::fs::File::open(file).map_err(|e| Bad::Io(format!("open {}: {e}", file.display())))?;
    if dir.exists() {
        return Err(Bad::Io(format!("create directory {}: already there", dir.display())));
    }
    let land = |t: crate::landing::Trouble| Bad::Io(t.said().unwrap_or(t.subject()).to_string());
    crate::landing::mkdir(dir).map_err(land)?;
    let read = onefile::each(&mut std::io::BufReader::new(f), SHAPE, Caps::default(), |name, _, body| {
        let at = dir.join(name);
        if let Some(p) = at.parent() {
            crate::landing::mkdir(p).map_err(land)?;
        }
        crate::landing::put_from(&at, body).map_err(land)
    });
    if read.is_err() {
        let _ = std::fs::remove_dir_all(dir);
    }
    read
}
