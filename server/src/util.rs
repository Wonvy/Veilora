use base64::Engine;
use chrono::{Datelike, Days, Local, NaiveDate, SecondsFormat, Utc};
use serde_json::{Map, Value, json};

/// A problem with a code the page can translate (`err.<code>` in the language files).
#[derive(Debug)]
pub struct AppError {
    pub code: &'static str,
    pub status: u16,
    pub details: Value,
    /// For the log only, never sent to the browser.
    pub cause: String,
}
pub type Res<T = Value> = Result<T, AppError>;
pub type Row = Map<String, Value>;

pub fn fail(code: &'static str) -> AppError {
    AppError { code, status: 400, details: Value::Null, cause: String::new() }
}
/// A problem with one field of a form.
pub fn field(code: &'static str, name: &str) -> AppError {
    fail(code).with(json!({ "field": name }))
}
pub fn not_found() -> AppError {
    fail("not_found").status(404)
}
impl AppError {
    pub fn status(mut self, status: u16) -> Self {
        self.status = status;
        self
    }
    pub fn with(mut self, details: Value) -> Self {
        self.details = details;
        self
    }
    pub fn internal(e: impl std::fmt::Display) -> Self {
        AppError { cause: e.to_string(), ..fail("server_error").status(500) }
    }
}
impl From<rusqlite::Error> for AppError {
    fn from(e: rusqlite::Error) -> Self {
        if e.to_string().starts_with("UNIQUE constraint") { fail("name_taken").status(409) } else { Self::internal(e) }
    }
}
impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        Self::internal(e)
    }
}
impl From<serde_json::Error> for AppError {
    fn from(e: serde_json::Error) -> Self {
        Self::internal(e)
    }
}

/// Short ways to read a database row or a request body.
pub trait Fields {
    fn at(&self, key: &str) -> &Value;
    /// The text, or "" when missing.
    fn s(&self, key: &str) -> &str {
        self.at(key).as_str().unwrap_or("")
    }
    /// The number, or 0 when missing.
    fn i(&self, key: &str) -> i64 {
        self.id(key).unwrap_or(0)
    }
    fn id(&self, key: &str) -> Option<i64> {
        self.at(key).as_i64()
    }
    fn opt(&self, key: &str) -> Option<String> {
        self.at(key).as_str().map(str::to_string)
    }
    fn truthy(&self, key: &str) -> bool {
        match self.at(key) {
            Value::Null => false,
            Value::Bool(b) => *b,
            Value::Number(n) => n.as_f64() != Some(0.0),
            Value::String(s) => !s.is_empty(),
            _ => true,
        }
    }
    fn is_true(&self, key: &str) -> bool {
        self.at(key) == &Value::Bool(true)
    }
    /// The value, or a fallback when it is missing.
    fn or(&self, key: &str, fallback: impl Into<Value>) -> Value {
        match self.at(key) {
            Value::Null => fallback.into(),
            v => v.clone(),
        }
    }
}
impl Fields for Row {
    fn at(&self, key: &str) -> &Value {
        self.get(key).unwrap_or(&Value::Null)
    }
}

/// `a` with the entries of `b` on top.
pub fn merged(a: &Row, b: &Row) -> Row {
    let mut r = a.clone();
    r.extend(b.iter().map(|(k, v)| (k.clone(), v.clone())));
    r
}
pub fn without(mut r: Row, keys: &[&str]) -> Row {
    r.retain(|k, _| !keys.contains(&k.as_str()));
    r
}

pub fn now() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)
}
/// Moment in milliseconds, or 0 for something that is not a time.
pub fn millis(iso: &str) -> i64 {
    chrono::DateTime::parse_from_rfc3339(iso).map_or(0, |d| d.timestamp_millis())
}
/// A stored moment as local time, the way it appears in Excel files.
pub fn local_time(iso: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(iso).map_or(String::new(), |d| d.with_timezone(&Local).format("%Y-%m-%d %H:%M:%S").to_string())
}
/// Local calendar date, YYYY-MM-DD.
pub fn today() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}
/// The same time of day on another local date, for something entered later than it happened.
pub fn on_day(iso: &str, date: &str) -> Option<String> {
    let at = chrono::DateTime::parse_from_rfc3339(iso).ok()?.with_timezone(&Local);
    let moved = day(date)?.and_time(at.time());
    // An hour skipped by summer time does not exist on that day.
    let moved = moved.and_local_timezone(Local).earliest().or_else(|| (moved + chrono::Duration::hours(1)).and_local_timezone(Local).earliest())?;
    Some(moved.with_timezone(&Utc).to_rfc3339_opts(SecondsFormat::Millis, true))
}
pub fn day(date: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(date, "%Y-%m-%d").ok()
}
pub fn add_days(date: &str, days: i64) -> String {
    let d = day(date).unwrap_or_default();
    let n = Days::new(days.unsigned_abs());
    if days < 0 { d.checked_sub_days(n) } else { d.checked_add_days(n) }.unwrap_or(d).format("%Y-%m-%d").to_string()
}

fn valid_date(y: i32, m: u32, d: u32) -> Option<String> {
    NaiveDate::from_ymd_opt(y, m, d).filter(|d| (1900..=2200).contains(&d.year())).map(|d| d.format("%Y-%m-%d").to_string())
}
/// Accepts the date spellings found in real spreadsheets.
pub fn parse_date(text: &str) -> Option<String> {
    let s = trim(text);
    if s.chars().all(|c| c.is_ascii_digit()) && s.len() == 8 {
        return valid_date(s[..4].parse().ok()?, s[4..6].parse().ok()?, s[6..].parse().ok()?);
    }
    // Days since 1900 as Excel counts them.
    let whole = s.split('.').next()?;
    if whole.len() == 5 && whole.bytes().all(|b| b.is_ascii_digit()) && s.parse::<f64>().is_ok() {
        let d = NaiveDate::from_ymd_opt(1899, 12, 30)?.checked_add_days(Days::new(whole.parse().ok()?))?;
        return valid_date(d.year(), d.month(), d.day());
    }
    let number = |s: &str, min: usize, max: usize| -> Option<(u32, usize)> {
        let n = s.bytes().take_while(u8::is_ascii_digit).count();
        if n < min || n > max { None } else { Some((s[..n].parse().ok()?, n)) }
    };
    let (y, n) = number(s, 4, 4)?;
    let rest = s[n..].trim_start().strip_prefix(['-', '/', '.', '年'])?.trim_start();
    let (m, n) = number(rest, 1, 2)?;
    let rest = rest[n..].trim_start().strip_prefix(['-', '/', '.', '月'])?.trim_start();
    let (d, n) = number(rest, 1, 2)?;
    let rest = rest[n..].trim_start();
    let had_space = rest.len() < s.len() && s[..s.len() - rest.len()].ends_with(char::is_whitespace);
    let rest = rest.strip_prefix('日').unwrap_or(rest);
    // A time may follow, and is ignored.
    if !(rest.is_empty() || had_space || rest.starts_with(|c: char| c == 'T' || c.is_whitespace())) {
        return None;
    }
    valid_date(y as i32, m, d)
}

pub fn trim(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}
/// Length the way the browser counts it.
pub fn len16(s: &str) -> usize {
    s.encode_utf16().count()
}

pub fn obj(v: &Value) -> Res<&Row> {
    v.as_object().ok_or_else(|| fail("invalid_input"))
}
pub fn text(b: &Row, name: &str, max: usize) -> Res<String> {
    text_of(b.at(name), name, max, false)
}
pub fn required(b: &Row, name: &str, max: usize) -> Res<String> {
    text_of(b.at(name), name, max, true)
}
pub fn text_of(v: &Value, name: &str, max: usize, required: bool) -> Res<String> {
    let s = match v {
        Value::Null => "",
        Value::String(s) => trim(s),
        _ => return Err(field("invalid_field", name)),
    };
    if required && s.is_empty() {
        return Err(field("required_field", name));
    }
    if len16(s) > max {
        return Err(fail("too_long").with(json!({ "field": name, "max": max })));
    }
    Ok(s.to_string())
}
pub fn date_of(b: &Row, name: &str) -> Res<Option<String>> {
    let s = text(b, name, 40)?;
    if s.is_empty() {
        return Ok(None);
    }
    parse_date(&s).map(Some).ok_or_else(|| field("invalid_field", name))
}
/// A year (2026) or a month (2026-05) to narrow a list to; "" when not asked for.
pub fn period(b: &Row, name: &str) -> Res<String> {
    let s = text(b, name, 7)?;
    let known = match s.len() {
        0 => true,
        4 => day(&format!("{s}-01-01")).is_some(),
        7 => day(&format!("{s}-01")).is_some(),
        _ => false,
    };
    if known { Ok(s) } else { Err(fail("invalid_input")) }
}
/// A whole number that arrived as a number, not as text.
pub fn int(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_f64().filter(|f| f.fract() == 0.0).map(|f| f as i64)).filter(|n| n.abs() <= (1 << 53) - 1)
}
pub fn id_of(b: &Row, name: &str) -> Res<Option<i64>> {
    id_value(b.at(name), name)
}
pub fn id_value(v: &Value, name: &str) -> Res<Option<i64>> {
    let n = match v {
        Value::Null => return Ok(None),
        Value::String(s) if s.is_empty() => return Ok(None),
        Value::String(s) => trim(s).parse().ok(),
        v => int(v),
    };
    n.filter(|n| *n > 0).map(Some).ok_or_else(|| field("invalid_field", name))
}
pub fn one_of(v: &Value, list: &[&'static str], name: &str) -> Res<&'static str> {
    let s = v.as_str().unwrap_or("");
    list.iter().find(|x| **x == s).copied().ok_or_else(|| field("invalid_field", name))
}
/// Amounts travel and are stored as whole cents.
pub fn cents(v: &Value, name: &str) -> Res<i64> {
    int(v).filter(|n| (0..=10_000_000_000).contains(n)).ok_or_else(|| field("invalid_field", name))
}
/// A missing amount counts as nothing.
pub fn cents_or_0(b: &Row, name: &str) -> Res<i64> {
    cents(&b.or(name, 0), name)
}
pub fn count(v: &Value, name: &str, min: i64, max: i64) -> Res<i64> {
    int(v).filter(|n| (min..=max).contains(n)).ok_or_else(|| field("invalid_field", name))
}
pub fn page(q: &Row) -> i64 {
    q.s("page").parse::<f64>().map_or(1, |n| (n as i64).clamp(1, 1_000_000))
}

pub fn normalize_phone(v: &str) -> String {
    let s: String = v.chars().filter(|c| !(c.is_whitespace() || "-()（）".contains(*c))).collect();
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    for prefix in ["+86", "0086"] {
        if let Some(rest) = s.strip_prefix(prefix).filter(|r| r.len() == 11 && r.starts_with('1') && digits(r)) {
            return rest.to_string();
        }
    }
    s
}
/// Digits, perhaps after a +, at least `min` and at most `max` of them.
pub fn is_number(s: &str, min: usize, max: usize) -> bool {
    let d = s.strip_prefix('+').unwrap_or(s);
    (min..=max).contains(&d.len()) && d.bytes().all(|b| b.is_ascii_digit())
}
pub fn check_phone(p: &str) -> Res<()> {
    if p.is_empty() || is_number(p, 5, 20) { Ok(()) } else { Err(field("invalid_field", "phone")) }
}
pub fn mask_phone(p: &str) -> String {
    let c: Vec<char> = p.chars().collect();
    match c.len() {
        0 => String::new(),
        n if n >= 7 => format!("{}****{}", c[..3].iter().collect::<String>(), c[n - 4..].iter().collect::<String>()),
        _ => "****".into(),
    }
}
/// For LIKE ... ESCAPE '\': what people type is never a wildcard.
pub fn like(text: &str) -> String {
    let mut s = String::from("%");
    for c in text.chars() {
        if "\\%_".contains(c) {
            s.push('\\');
        }
        s.push(c);
    }
    s + "%"
}

pub fn image_type(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(&[0x89, 0x50, 0x4e, 0x47, 13, 10, 26, 10]) {
        Some("image/png")
    } else if b.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("image/jpeg")
    } else if b.len() > 12 && b.starts_with(b"RIFF") && &b[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}
pub fn from_base64(v: &Value) -> Vec<u8> {
    base64::engine::general_purpose::STANDARD.decode(v.as_str().unwrap_or("")).unwrap_or_default()
}
pub fn random<const N: usize>() -> [u8; N] {
    let mut b = [0; N];
    getrandom::fill(&mut b).expect("the system provides random numbers");
    b
}
pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Windows would otherwise flash a console window for every helper program.
pub fn quiet(cmd: &mut std::process::Command) -> &mut std::process::Command {
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(cmd, 0x0800_0000);
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        for (s, want) in [
            ("2027年5月1日", "2027-05-01"), ("2027/5/1", "2027-05-01"), ("46508", "2027-05-01"), ("46508.5", "2027-05-01"), ("20270501", "2027-05-01"),
            ("2027 - 5 - 1 14:30", "2027-05-01"), ("2027-05-01T08:00:00Z", "2027-05-01"), ("2027.05.01", "2027-05-01"),
        ] {
            assert_eq!(parse_date(s).as_deref(), Some(want), "{s}");
        }
        for s in ["2027-02-30", "五月", "", "2027-5", "2027-5-123", "1827-05-01", "27-5-1", "2027-5-1x"] {
            assert_eq!(parse_date(s), None, "{s}");
        }
        assert_eq!(add_days("2027-03-01", -1), "2027-02-28");
        assert_eq!(add_days("2027-12-31", 1), "2028-01-01");
    }

    #[test]
    fn phones() {
        assert_eq!(normalize_phone("+86 138-0000-1234"), "13800001234");
        assert_eq!(normalize_phone("0086（138）00001234"), "13800001234");
        assert_eq!(normalize_phone("+852 1234 5678"), "+85212345678");
        assert_eq!(mask_phone("13800001234"), "138****1234");
        assert_eq!(mask_phone("12345"), "****");
        assert_eq!(mask_phone(""), "");
    }
}
