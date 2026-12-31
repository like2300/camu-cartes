use chrono::{Local, NaiveDate};
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

pub fn random<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).expect("générateur aléatoire du système");
    b
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn unhex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 || !s.is_ascii() {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

pub fn uid() -> String {
    hex(&random::<10>())
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

pub fn today() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

pub fn parse_date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.get(..10)?, "%Y-%m-%d").ok()
}

/// Date valide fournie par l'interface, sinon aujourd'hui.
pub fn date_or_today(s: Option<&str>) -> String {
    s.and_then(parse_date).map(|d| d.to_string()).unwrap_or_else(today)
}

/// Texte comparable : majuscules, sans accents, séparateurs réduits à un espace.
pub fn nrm(s: &str) -> String {
    let flat: String = s
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(|c| c.to_uppercase())
        .map(|c| if c == '-' || c == '_' || c.is_whitespace() { ' ' } else { c })
        .collect();
    flat.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Nombre avec espaces de milliers : 12 345.
pub fn nn(n: i64) -> String {
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('\u{a0}');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

pub fn fd(s: Option<&str>) -> String {
    s.and_then(parse_date).map(|d| d.format("%d/%m/%Y").to_string()).unwrap_or_else(|| "--".into())
}

pub fn fd_long(s: Option<&str>) -> String {
    const M: [&str; 12] = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
    use chrono::Datelike;
    s.and_then(parse_date)
        .map(|d| format!("{:02} {} {}", d.day(), M[d.month0() as usize], d.year()))
        .unwrap_or_else(|| "--".into())
}

pub fn pct(a: usize, b: usize) -> i64 {
    if b == 0 { 0 } else { (a as f64 / b as f64 * 100.0).round() as i64 }
}

/// Accorde les « (s) » et « (x) » avec le dernier nombre lu : « 2 carte(s) » devient « 2 cartes ».
pub fn agree(t: &str) -> String {
    let c: Vec<char> = t.chars().collect();
    let (mut out, mut n, mut i, mut open) = (String::with_capacity(t.len()), 0u64, 0, false);
    while i < c.len() {
        if let Some(d) = c[i].to_digit(10) {
            n = if open { n.saturating_mul(10).saturating_add(d as u64) } else { d as u64 };
            open = true;
        } else if c[i] == '(' && c.get(i + 2) == Some(&')') && matches!(c[i + 1], 's' | 'x') && i > 0 && c[i - 1].is_alphabetic() {
            if n > 1 {
                out.push(c[i + 1]);
            }
            i += 3;
            open = false;
            continue;
        } else if !matches!(c[i], '\u{a0}' | '\u{202f}') {
            open = false;
        }
        out.push(c[i]);
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn accords() {
        let a = super::agree;
        assert_eq!(a("1 carte(s) produite(s) le 31/12/2026"), "1 carte produite le 31/12/2026");
        assert_eq!(a("8 carte(s) transmise(s)"), "8 cartes transmises");
        assert_eq!(a("1\u{202f}000 assuré(s), 0 doublon(s), 3 nouveau(x)"), "1\u{202f}000 assurés, 0 doublon, 3 nouveaux");
    }
}
