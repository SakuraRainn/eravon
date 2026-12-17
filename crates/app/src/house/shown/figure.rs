use crate::lang::Key;

pub fn pct(bps: u64) -> String {
    let (i, f) = (bps / 100, bps % 100);
    if f == 0 { format!("{i}%") } else if f % 10 == 0 { format!("{i}.{}%", f / 10) } else { format!("{i}.{f:02}%") }
}

pub fn thousands(n: u64) -> String {
    let d = n.to_string();
    let mut out = String::new();
    for (i, c) in d.chars().enumerate() {
        if i > 0 && (d.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub fn day_or(t: u64) -> String {
    if t == 0 { "—".to_string() } else { short_at(t) }
}

pub fn short_at(t: u64) -> String {
    eravon_orders::when::short(t)
}

pub fn date_of(secs: Option<u64>) -> String {
    secs.map(eravon_orders::when::day).unwrap_or_default()
}

pub fn short(a: &str) -> String {
    let n = a.chars().count();
    if n > 12 {
        let head: String = a.chars().take(6).collect();
        let tail: String = a.chars().skip(n - 4).collect();
        format!("{head}…{tail}")
    } else {
        a.to_string()
    }
}

pub fn span_text(secs: u64) -> String {
    eravon_cands::quote::lasts(crate::lang::lang(), secs)
}

pub fn file_size_say(path: &str) -> String {
    std::fs::metadata(path).map(|m| size_say(m.len())).unwrap_or_default()
}

pub fn size_say(n: u64) -> String {
    size_said(crate::house::i18n::current(), n)
}

pub fn size_said(lang: crate::house::i18n::Lang, n: u64) -> String {
    let f = |k: Key, x: &str| crate::house::i18n::filln_in(lang, k, &[x]);
    let one = |x: u64, unit: u64| {
        let tenths = (x * 10 + unit / 2) / unit;
        if tenths % 10 == 0 { (tenths / 10).to_string() } else { format!("{}.{}", tenths / 10, tenths % 10) }
    };
    if n < 1000 {
        f(Key::SizeBytes, &n.to_string())
    } else if (n + 500) / 1000 < 1000 {
        f(Key::SizeKb, &((n + 500) / 1000).to_string())
    } else if n < 999_950_000 {
        f(Key::SizeMb, &one(n, 1_000_000))
    } else {
        f(Key::SizeGb, &one(n, 1_000_000_000))
    }
}

pub fn qr(text: &str) -> Option<eravon_qr::Code> {
    eravon_qr::encode(text.as_bytes())
}

pub fn whole_number(v: &str) -> bool {
    !v.is_empty() && v.bytes().all(|c| c.is_ascii_digit())
}

pub fn money_or(chain: u64, lang: crate::lang::Lang, raw: &str, decimals: Option<u64>, token: &str) -> String {
    if whole_number(raw) { crate::house::coin::amount(chain, lang, raw, decimals, token, crate::house::coin::Form::Full) } else { raw.to_string() }
}

pub fn money_short_or(chain: u64, lang: crate::lang::Lang, raw: &str, decimals: Option<u64>, token: &str) -> String {
    if whole_number(raw) { crate::house::coin::pair(chain, lang, raw, decimals, token).0 } else { raw.to_string() }
}

pub fn by_seller(lang: crate::house::i18n::Lang, shown: &str) -> String {
    crate::house::i18n::filln_in(lang, Key::FeeBySeller, &[shown])
}

pub fn range_said(lang: crate::house::i18n::Lang, from: &str, to: &str) -> String {
    use crate::house::i18n::{filln_in, get};
    let ymd = |d: &str| -> Option<(u32, u32, u32)> {
        let mut it = d.trim().splitn(3, '-').map(|x| x.parse::<u32>().ok());
        let (y, m, day) = (it.next()??, it.next()??, it.next()??);
        ((1..=12).contains(&m) && (1..=31).contains(&day)).then_some((y, m, day))
    };
    let months = get(lang, Key::MonthsShort).0;
    let day = |d: &str, year: bool| match ymd(d) {
        Some((y, m, n)) => {
            let month = months.split(' ').nth(m as usize - 1).unwrap_or_default().to_string();
            if year { filln_in(lang, Key::DayOfYear, &[&month, &n.to_string(), &y.to_string()]) } else { filln_in(lang, Key::DayOfMonth, &[&month, &n.to_string()]) }
        }
        None => d.trim().to_string(),
    };
    let (from, to) = (from.trim(), to.trim());
    match (from.is_empty(), to.is_empty()) {
        (true, true) => get(lang, Key::DateRangeNone).0,
        (false, true) => filln_in(lang, Key::DateRangeFrom, &[&day(from, false)]),
        (true, false) => filln_in(lang, Key::DateRangeTo, &[&day(to, false)]),
        (false, false) => {
            let years = ymd(from).map(|x| x.0) != ymd(to).map(|x| x.0);
            filln_in(lang, Key::DateRangeSpan, &[&day(from, years), &day(to, years)])
        }
    }
}

#[cfg(test)]
mod range_tests {
    use crate::house::i18n::Lang;

    #[test]
    fn a_date_range_is_said_in_the_chosen_language_for_both_ends_one_end_and_one_day() {
        let r = super::range_said;
        assert_eq!(r(Lang::Zh, "2026-11-26", "2026-11-30"), "11月26日 – 11月30日", "victim: a phone buyer reading the filter in a shape that is not the app's");
        assert_eq!(r(Lang::En, "2026-11-26", "2026-11-30"), "Nov 26 – Nov 30");
        assert_eq!(r(Lang::Zh, "2026-11-29", ""), "11月29日起", "only a start: from that day on, the date against the Chinese word with no space");
        assert_eq!(r(Lang::En, "2026-11-29", ""), "From Nov 29");
        assert_eq!(r(Lang::Zh, "2026-11-29", "2026-11-29"), "11月29日 – 11月29日", "one day");
        assert_eq!(r(Lang::Zh, "2025-12-30", "2026-01-02"), "2025年12月30日 – 2026年1月2日", "across a year the years are said");
        assert_eq!(r(Lang::En, "", "2026-01-02"), "Until Jan 2", "only an end");
        assert_eq!(r(Lang::Zh, "", ""), "开始日期 – 结束日期", "nothing picked: the picker's head says what to pick");
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_share_in_basis_points_reads_as_a_percent_with_no_trailing_zero() {
        assert_eq!(super::pct(10_000), "100%");
        assert_eq!(super::pct(5_000), "50%");
        assert_eq!(super::pct(1_250), "12.5%");
        assert_eq!(super::pct(1_234), "12.34%");
        assert_eq!(super::pct(5), "0.05%");
        assert_eq!(super::thousands(1_234_567), "1,234,567");
        assert_eq!(super::thousands(999), "999");
        assert_eq!(super::day_or(0), "—");
        assert_eq!(super::short("0x00000000000000000000000000000000000000c1"), "0x0000…00c1");
        assert_eq!(super::short("short"), "short");
    }
}
