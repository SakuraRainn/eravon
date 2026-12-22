pub const E_BACK_LONG: &str = "E_BACK_LONG";
pub const E_BACK_CHARS: &str = "E_BACK_CHARS";
pub const E_BACK_SCHEME: &str = "E_BACK_SCHEME";
pub const E_BACK_HOST: &str = "E_BACK_HOST";

pub const BACK_MAX: usize = 2048;

const SYSTEM_SCHEMES: [&str; 10] = ["apple", "x-apple", "com.apple", "microsoft", "com.microsoft", "google", "com.google", "android", "com.android", "org.freedesktop"];

pub fn back_ok(url: &str) -> Result<String, &'static str> {
    if url.len() > BACK_MAX {
        return Err(E_BACK_LONG);
    }
    if url.is_empty() || !url.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(E_BACK_CHARS);
    }
    let (scheme, rest) = url.split_once(':').ok_or(E_BACK_SCHEME)?;
    let scheme = scheme.to_ascii_lowercase();
    if scheme == "https" {
        return https_host(rest);
    }
    let labels: Vec<&str> = scheme.split('.').collect();
    let named = labels.len() >= 2 && labels.iter().all(|l| l.starts_with(|c: char| c.is_ascii_alphabetic()) && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '+'));
    let own = eravon_literals::literals::BUNDLE_ID;
    let system = SYSTEM_SCHEMES.iter().chain(std::iter::once(&own)).any(|p| scheme == *p || scheme.starts_with(&format!("{p}.")));
    if !named || system {
        return Err(E_BACK_SCHEME);
    }
    Ok(scheme)
}


fn https_host(rest: &str) -> Result<String, &'static str> {
    let after = rest.strip_prefix("//").ok_or(E_BACK_HOST)?;
    let authority = after.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.contains('@') {
        return Err(E_BACK_HOST);
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) => (h, Some(p)),
        None => (authority, None),
    };
    if port.is_some_and(|p| p.is_empty() || p.len() > 5 || !p.bytes().all(|b| b.is_ascii_digit()) || p.parse::<u32>().map_or(true, |n| n == 0 || n > 65535)) {
        return Err(E_BACK_HOST);
    }
    let host = host.to_ascii_lowercase();
    let labels: Vec<&str> = host.split('.').collect();
    let label_ok = |l: &&str| !l.is_empty() && l.len() <= 63 && !l.starts_with('-') && !l.ends_with('-') && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    let last_word = labels.last().is_some_and(|l| l.starts_with(|c: char| c.is_ascii_alphabetic()));
    if host.len() > 253 || labels.len() < 2 || !labels.iter().all(label_ok) || !last_word {
        return Err(E_BACK_HOST);
    }
    Ok(host)
}

pub fn with_query(to: &str, q: &[(&str, String)]) -> String {
    let (base, frag) = match to.split_once('#') {
        Some((b, f)) => (b, Some(f)),
        None => (to, None),
    };
    let joined: Vec<String> = q.iter().map(|(k, v)| format!("{k}={v}")).collect();
    let sep = match base.find('?') {
        None => "?",
        Some(_) if base.ends_with('?') || base.ends_with('&') => "",
        Some(_) => "&",
    };
    let mut out = format!("{base}{sep}{}", joined.join("&"));
    if let Some(f) = frag {
        out.push('#');
        out.push_str(f);
    }
    out
}
