use std::collections::HashMap;
use std::io::Cursor;

use chrono::Datelike;
use calamine::{Data, Reader, Xlsx};
use regex_lite::Regex;
use rust_xlsxwriter::{Format, Workbook};
use serde_json::{Value, json};

use crate::auth::User;
use crate::customers::{self, CustomerData, STAGES};
use crate::db::Store;
use crate::fittings::{self, Old, read_time};
use crate::{p, partners};
use crate::util::*;

/// Field, column title in our own files, and the headers recognised in other people's files.
/// Earlier entries of GUESS_ORDER win when a header fits several.
const FIELDS: [(&str, &str, &str); 13] = [
    ("name", "客户姓名", "姓名|客户名|名字|新娘|^客户$|^name|customer"),
    ("phone", "手机号", "手机|电话|联系方式|phone|mobile|tel"),
    ("wechat", "微信号", "微信|wechat"),
    ("partner_name", "伴侣姓名", "伴侣|配偶|新郎|爱人|partner|groom"),
    ("wedding_date", "婚期", "婚期|婚礼|结婚|wedding"),
    ("source", "客户来源", "来源|渠道|source|channel"),
    ("referrer", "介绍人", "介绍人|推荐人|referr"),
    ("partner_shop", "合作店", "合作.*店|门店|partner shop"),
    ("partner_staff_name", "带客门市", "带客|合作.*门市|brought by"),
    ("tags", "标签", "标签|tag"),
    ("owner", "负责人", "负责|销售|顾问|跟单|owner|sales"),
    ("stage", "客户状态", "状态|阶段|stage|status"),
    ("notes", "备注", "备注|说明|note|remark"),
];
const GUESS_ORDER: [&str; 13] = ["partner_staff_name", "partner_shop", "partner_name", "referrer", "owner", "name", "phone", "wechat", "wedding_date", "source", "tags", "stage", "notes"];
const STAGE_NAMES: [&[&str]; 6] = [
    &["新客资", "新客户", "new"], &["跟进中", "following", "contacted"], &["已预约", "预约", "appointed", "appointment booked"],
    &["已到店", "已试纱", "到店", "visited"], &["已成交", "成交", "已定", "won"], &["已流失", "流失", "无效", "lost"],
];
const MAX_ROWS: usize = 5000;

fn number_text(f: f64) -> String {
    if f.fract() == 0.0 && f.abs() < 1e15 { format!("{}", f as i64) } else { f.to_string() }
}
fn cell_text(v: &Data) -> String {
    match v {
        Data::Empty | Data::Error(_) => String::new(),
        Data::String(s) => trim(s).to_string(),
        Data::Int(n) => n.to_string(),
        Data::Float(f) => number_text(*f),
        Data::Bool(b) => b.to_string(),
        // Excel keeps dates as days since 1900; only the day matters here.
        Data::DateTime(d) => if d.is_datetime() { parse_date(&format!("{:05}", d.as_f64().floor())).unwrap_or_default() } else { number_text(d.as_f64()) },
        Data::DateTimeIso(s) => s.chars().take(10).collect(),
        Data::DurationIso(s) => s.clone(),
    }
}

fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let sep = if text.lines().next().is_some_and(|l| l.contains('\t')) { '\t' } else { ',' };
    let (mut rows, mut cell, mut quoted) = (vec![vec![]], String::new(), false);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            match c {
                '"' if chars.peek() == Some(&'"') => {
                    chars.next();
                    cell.push('"');
                }
                '"' => quoted = false,
                c => cell.push(c),
            }
        } else if c == '"' && cell.is_empty() {
            quoted = true;
        } else if c == sep || c == '\n' {
            let last = rows.len() - 1;
            rows[last].push(trim(&std::mem::take(&mut cell)).to_string());
            if c == '\n' {
                rows.push(vec![]);
            }
        } else if c != '\r' {
            cell.push(c);
        }
    }
    let last = rows.len() - 1;
    rows[last].push(trim(&cell).to_string());
    rows
}

/// Reads the first sheet; the first non-empty row is the header.
pub fn read_sheet(data: &[u8]) -> Res {
    let bad = || fail("bad_file");
    let mut rows: Vec<Vec<String>> = if data.starts_with(b"PK") {
        let mut wb: Xlsx<_> = Xlsx::new(Cursor::new(data)).map_err(|_| bad())?;
        let range = wb.worksheet_range_at(0).ok_or_else(bad)?.map_err(|_| bad())?;
        let skipped = range.start().map_or(0, |(_, c)| c as usize).min(60);
        range.rows().map(|r| std::iter::repeat_n(String::new(), skipped).chain(r.iter().map(cell_text)).take(60).collect()).collect()
    } else {
        // D0 CF 11 E0 is the old binary .xls container.
        if data.first() == Some(&0xd0) || data.contains(&0) {
            return Err(bad());
        }
        match std::str::from_utf8(data) {
            Ok(s) => parse_csv(s.trim_start_matches('\u{feff}')),
            Err(_) => parse_csv(&encoding_rs::GB18030.decode(data).0),
        }
    };
    rows.retain(|r| r.iter().any(|c| !c.is_empty()));
    if rows.len() < 2 {
        return Err(fail("empty_file"));
    }
    if rows.len() - 1 > MAX_ROWS {
        return Err(fail("too_many_rows").with(json!({ "max": MAX_ROWS })));
    }
    let headers = rows.remove(0);
    let mut mapping = Row::new();
    let mut used = vec![];
    for f in GUESS_ORDER {
        let words = FIELDS.iter().find(|x| x.0 == f).map_or("", |x| x.2);
        let re = Regex::new(&format!("(?i){words}")).map_err(AppError::internal)?;
        if let Some(i) = (0..headers.len()).find(|i| !used.contains(i) && re.is_match(&headers[*i])) {
            mapping.insert(f.into(), i.into());
            used.push(i);
        }
    }
    Ok(json!({ "headers": headers, "rows": rows, "mapping": mapping }))
}

#[derive(serde::Serialize)]
struct Line {
    row: usize,
    name: String,
    status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
    warnings: Vec<String>,
}

/// Finds sources and labels by name, and adds the ones that do not exist yet.
struct Names<'a> {
    store: &'a Store,
    known: HashMap<String, i64>,
}
impl Names<'_> {
    fn id(&mut self, kind: &str, name: &str) -> Res<i64> {
        let key = format!("{kind}:{}", name.to_lowercase());
        if let Some(id) = self.known.get(&key) {
            return Ok(*id);
        }
        let id = if kind == "source" {
            self.store.insert("INSERT INTO sources (name,sort) VALUES (?,99)", p![text_of(&name.into(), "source", 30, false)?])?
        } else {
            self.store.insert("INSERT INTO labels (kind,name,color) VALUES (?,?,'gray')", p![kind, text_of(&name.into(), kind, 20, false)?])?
        };
        self.known.insert(key, id);
        Ok(id)
    }
}

/// The preview is the real import inside a transaction that is rolled back, so the two can never disagree.
pub fn import_rows(s: &Store, u: &User, body: &Value) -> Res {
    let b = obj(body)?;
    let map = obj(b.at("mapping"))?;
    let strategy = one_of(b.at("duplicates"), &["skip", "merge", "create"], "duplicates")?;
    let rows = b.at("rows").as_array().filter(|r| r.len() <= MAX_ROWS && r.iter().all(Value::is_array)).ok_or_else(|| fail("invalid_input"))?;
    if map.id("name").is_none() {
        return Err(field("required_field", "name"));
    }
    let dry = b.at("dry_run") != false;

    let lines = s.tx_or_not(!dry, || {
        let mut known: HashMap<String, i64> = s.all("SELECT id,name FROM sources", p![])?.iter().map(|x| (format!("source:{}", x.s("name").to_lowercase()), x.i("id"))).collect();
        known.extend(s.all("SELECT id,kind,name FROM labels", p![])?.iter().map(|l| (format!("{}:{}", l.s("kind"), l.s("name").to_lowercase()), l.i("id"))));
        let mut names = Names { store: s, known };
        let referral = s.get("SELECT id FROM sources WHERE is_referral=1 AND active=1 ORDER BY sort LIMIT 1", p![])?.map(|r| r.i("id"));
        let mut lines = vec![];
        let mut later = vec![];
        for (n, cells) in rows.iter().enumerate() {
            let cell = |f: &str| -> String {
                match map.id(f).and_then(|i| cells.get(usize::try_from(i).ok()?)) {
                    None | Some(Value::Null) => String::new(),
                    Some(Value::String(t)) => trim(t).to_string(),
                    Some(v) => v.to_string(),
                }
            };
            let mut line = Line { row: n + 2, name: cell("name"), status: "create", error: None, warnings: vec![] };
            match import_row(s, u, strategy, &cell, &mut names, &mut line) {
                Ok(Some(id)) if !cell("referrer").is_empty() => later.push((id, cell("referrer"), n)),
                Ok(_) => {}
                Err(e) if e.status >= 500 => return Err(e),
                Err(e) => {
                    line.status = "error";
                    line.error = Some(format!("{}:{}", e.code, e.details["field"].as_str().unwrap_or("")));
                }
            }
            lines.push(line);
        }
        // Introducers may appear further down the same file, so they are linked once every row exists.
        for (id, name, n) in later {
            let phone = normalize_phone(&name);
            let hit = if is_number(&phone, 5, 60) {
                s.all("SELECT id FROM customers WHERE phone=? AND deleted_at IS NULL AND id<>?", p![phone, id])?
            } else {
                s.all("SELECT id FROM customers WHERE name=? AND deleted_at IS NULL AND id<>?", p![&name, id])?
            };
            match (&hit[..], referral) {
                ([r], Some(source)) if customers::check_referrer(s, Some(id), r.i("id")).is_ok() => {
                    s.run("UPDATE customers SET referrer_id=?,source_id=? WHERE id=?", p![r.i("id"), source, id])?;
                }
                _ => {
                    lines[n].warnings.push(format!("unknown_referrer:{name}"));
                    s.run("UPDATE customers SET notes=trim(notes||char(10)||?,char(10)) WHERE id=?", p![format!("介绍人：{name}"), id])?;
                }
            }
        }
        if !dry {
            let n = lines.iter().filter(|l| ["create", "merge"].contains(&l.status)).count();
            s.audit(Some(u.id), "import", &n.to_string())?;
        }
        Ok(lines)
    })?;
    let count = |status: &str| lines.iter().filter(|l| l.status == status).count();
    let shown: Vec<&Line> = lines.iter().filter(|l| l.status != "create" || !l.warnings.is_empty()).take(500).collect();
    Ok(json!({ "create": count("create"), "merge": count("merge"), "skip": count("skip"), "error": count("error"), "lines": shown }))
}

/// Returns the customer whose introducer still has to be linked.
fn import_row(s: &Store, u: &User, strategy: &str, cell: &dyn Fn(&str) -> String, names: &mut Names, line: &mut Line) -> Res<Option<i64>> {
    let get = |f: &str, max: usize| text_of(&cell(f).into(), f, max, f == "name");
    let mut date = |f: &str| {
        let d = parse_date(&cell(f));
        if d.is_none() && !cell(f).is_empty() {
            line.warnings.push(format!("bad_date:{}", cell(f)));
        }
        d
    };
    let wedding_date = date("wedding_date");
    let mut d = CustomerData {
        name: get("name", 60)?, phone: normalize_phone(&cell("phone")), wechat: get("wechat", 60)?, partner_name: get("partner_name", 60)?,
        wedding_date, stage: "new".into(), notes: get("notes", 4000)?, ..Default::default()
    };
    check_phone(&d.phone)?;
    let stage = cell("stage").to_lowercase();
    if let Some(r) = s.get("SELECT code FROM stages WHERE lower(name)=? OR lower(code)=?", p![&stage, &stage])? {
        d.stage = r.s("code").into();
    } else if let Some(i) = STAGE_NAMES.iter().position(|n| n.contains(&stage.as_str())) {
        d.stage = STAGES[i].into();
    } else if !stage.is_empty() {
        line.warnings.push(format!("unknown_stage:{}", cell("stage")));
    }
    let owner = cell("owner");
    if !owner.is_empty() {
        match &s.all("SELECT id FROM users WHERE active=1 AND (name=?1 OR username=?1)", p![&owner])?[..] {
            [o] => d.owner_id = o.id("id"),
            _ => line.warnings.push(format!("unknown_owner:{owner}")),
        }
    }
    if !cell("source").is_empty() {
        d.source_id = Some(names.id("source", &cell("source"))?);
    }
    let (shop, person) = (cell("partner_shop"), cell("partner_staff_name"));
    if !shop.is_empty() || !person.is_empty() {
        // A client introduced by another client was not sent by a shop.
        let hit = if cell("referrer").is_empty() { partners::find(s, &shop, &person)? } else { None };
        let known = hit.is_some_and(|(_, id)| person.is_empty() || id.is_some());
        if let Some((shop, person)) = hit {
            (d.partner_id, d.partner_staff_id) = (Some(shop), person);
            d.source_id = s.get("SELECT id FROM sources WHERE is_partner=1 ORDER BY id=? DESC,active DESC,sort LIMIT 1", p![d.source_id])?.and_then(|r| r.id("id"));
        }
        if !known {
            let both = [shop.as_str(), person.as_str()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ");
            line.warnings.push(format!("unknown_partner:{both}"));
            d.notes = trim(&format!("{}\n合作店：{both}", d.notes)).to_string();
        }
    }
    for t in cell("tags").split([',', '，', '、', ';', '；', '|']).map(trim).filter(|t| !t.is_empty()) {
        let id = names.id("tag", t)?;
        if !d.tag_ids.contains(&id) && d.tag_ids.len() < 30 {
            d.tag_ids.push(id);
        }
    }

    let dup = if d.phone.is_empty() || strategy == "create" { None } else { s.get("SELECT * FROM customers WHERE phone=? AND deleted_at IS NULL ORDER BY id LIMIT 1", p![&d.phone])? };
    let Some(dup) = dup else { return Ok(Some(customers::insert(s, u, &d)?)) };
    if strategy == "skip" {
        line.status = "skip";
        return Ok(None);
    }
    // What is already known wins; the file only fills gaps.
    line.status = "merge";
    let id = dup.i("id");
    let (added, had) = (d.notes.clone(), dup.s("notes"));
    for (key, value) in [("name", &mut d.name), ("wechat", &mut d.wechat), ("partner_name", &mut d.partner_name), ("stage", &mut d.stage), ("notes", &mut d.notes)] {
        if !dup.s(key).is_empty() {
            *value = dup.s(key).into();
        }
    }
    d.wedding_date = dup.opt("wedding_date").or(d.wedding_date);
    d.source_id = dup.id("source_id").or(d.source_id);
    d.owner_id = dup.id("owner_id").or(d.owner_id);
    d.category_id = dup.id("category_id");
    d.referrer_id = dup.id("referrer_id");
    // The shop goes with the source. A person is only added to the shop already known.
    if !s.exists("SELECT 1 FROM sources WHERE id=? AND is_partner=1", p![d.source_id])? {
        (d.partner_id, d.partner_staff_id) = (None, None);
    }
    if dup.id("partner_id").is_some() {
        if dup.id("partner_staff_id").is_some() || d.partner_id != dup.id("partner_id") {
            d.partner_staff_id = dup.id("partner_staff_id");
        }
        d.partner_id = dup.id("partner_id");
    }
    if !added.is_empty() && !had.is_empty() && !had.contains(&added) {
        d.notes = format!("{had}\n{added}");
    }
    let mut tags: Vec<i64> = s.all("SELECT tag_id FROM customer_tags WHERE customer_id=?", p![id])?.iter().map(|t| t.i("tag_id")).collect();
    tags.extend(d.tag_ids.iter().filter(|t| !tags.contains(t)).copied().collect::<Vec<_>>());
    d.tag_ids = tags;
    customers::save(s, id, &d)?;
    Ok(if d.referrer_id.is_some() || d.partner_id.is_some() { None } else { Some(id) })
}

/// Title, key and width of a column.
type Column<'a> = (&'a str, &'a str, f64);
fn sheet(wb: &mut Workbook, name: &str, columns: &[Column], rows: Vec<Row>) -> Res<()> {
    let bold = Format::new().set_bold();
    let ws = wb.add_worksheet();
    (|| {
        ws.set_name(name)?.set_freeze_panes(1, 0)?;
        for (c, (title, key, width)) in columns.iter().enumerate() {
            let c = c as u16;
            ws.set_column_width(c, *width)?.write_with_format(0, c, *title, &bold)?;
            for (r, row) in rows.iter().enumerate() {
                let r = r as u32 + 1;
                match row.at(key) {
                    Value::Number(n) => ws.write(r, c, n.as_f64())?,
                    // Excel refuses longer cells.
                    Value::String(t) if !t.is_empty() => ws.write(r, c, t.chars().take(32000).collect::<String>())?,
                    _ => continue,
                };
            }
        }
        Ok(())
    })().map_err(|e: rust_xlsxwriter::XlsxError| AppError::internal(e))
}

pub fn template() -> Res<Vec<u8>> {
    let row = |v: &[(&str, &str)]| -> Row { v.iter().map(|(k, v)| (k.to_string(), Value::from(*v))).collect() };
    let mut wb = Workbook::new();
    sheet(&mut wb, "客户", &FIELDS.map(|(k, title, _)| (title, k, 16.0)), vec![
        row(&[("name", "张小美"), ("phone", "13800000001"), ("wedding_date", "2027-05-01"), ("source", "小红书"), ("tags", "户外婚礼、需要改衣"), ("stage", "跟进中")]),
        row(&[("name", "李雪"), ("phone", "13800000002"), ("source", "老客介绍"), ("referrer", "13800000001"), ("stage", "新客资")]),
        row(&[("name", "王琳"), ("phone", "13800000003"), ("source", "异业推荐"), ("partner_shop", "某某摄影"), ("partner_staff_name", "小周"), ("stage", "新客资")]),
    ])?;
    wb.save_to_buffer().map_err(AppError::internal)
}

/// The Chinese word for a stored code.
fn word(list: &str, code: &str) -> Value {
    list.split(' ').find_map(|p| p.strip_prefix(code)?.strip_prefix('=')).unwrap_or("").into()
}
const CHANNEL: &str = "phone=电话 wechat=微信 visit=到店 other=其他";
const RELATION: &str = "partner=伴侣 family=家人 friend=朋友 bestie=闺蜜 colleague=同事 other=其他";
const P_TYPE: &str = "gown=婚纱 dress=礼服 suit=西装 veil=头纱 jewelry=首饰 shoes=鞋 gloves=手套 other=其他";
const P_STATE: &str = "active=正常 maintenance=维护中 retired=已下架";
const O_STATE: &str = "booked=已预订 out=已取走 settle=待结清 done=已完成 cancelled=已取消";
const PAY: &str = "pay=收款 refund=退款 deposit_in=收押金 deposit_out=退押金 deposit_keep=押金抵扣";
const METHOD: &str = "cash=现金 wechat=微信 alipay=支付宝 card=银行卡 other=其他";
const FITTING: &str = "booked=已约 done=已到店 won=已成交 tried=C单（试纱未订） left=网邀C单（未试纱） noshow=没到店 cancelled=已取消";
const COMMISSION: &str = "lead=有效客资 deal=成交";
const CHARGE: &str = "late=逾期费 damage=赔偿 cleaning=清洗费 penalty=违约金 other=其他";

fn commission_sheet(wb: &mut Workbook, rows: Vec<Row>) -> Res<()> {
    sheet(wb, "合作店佣金", &[("合作店", "partner_name", 14.0), ("门市", "staff_name", 14.0), ("客户", "customer_name", 14.0), ("手机号", "customer_phone", 14.0), ("类型", "kind", 12.0), ("商品", "goods", 30.0), ("佣金（元）", "amount", 12.0), ("日期", "day", 12.0), ("状态", "status", 16.0)],
        rows.into_iter().map(|mut r| {
            let status = match (r.truthy("revoked_at"), r.truthy("paid_at"), r.truthy("skipped_at")) {
                (true, true, _) => "已撤销，需追回",
                (true, false, _) => "已撤销",
                (false, true, _) => "已结算",
                (false, false, true) => "不计佣金",
                (false, false, false) if r.id("amount").is_none() => "待填金额",
                (false, false, false) => "待结算",
            };
            for (k, v) in [("status", json!(status)), ("kind", json!(word(COMMISSION, r.s("kind")))), ("amount", json!(r.id("amount").map(|n| n as f64 / 100.0)))] {
                r.insert(k.into(), v);
            }
            r
        }).collect())
}
fn fitting_sheet(wb: &mut Workbook, rows: Vec<Row>) -> Res<()> {
    sheet(wb, "试纱", &[("日期", "date", 12.0), ("星期", "weekday", 8.0), ("姓名", "name", 14.0), ("电话", "phone", 16.0), ("婚期", "wedding_date", 12.0), ("渠道", "channel", 12.0), ("试纱时间", "time", 10.0), ("报备人", "reporter", 12.0), ("礼服师", "stylist", 12.0), ("备注", "note", 40.0), ("结果", "result", 18.0)],
        rows.into_iter().map(|mut f| {
            let weekday = day(f.s("date")).map_or("", |d| ["周一", "周二", "周三", "周四", "周五", "周六", "周日"][d.weekday().num_days_from_monday() as usize]);
            let time = fittings::time_word(f.s("time")).to_string();
            let mut set = vec![("weekday", json!(weekday)), ("time", json!(time)), ("result", word(FITTING, f.s("result")))];
            if f.truthy("wedding_tbd") {
                set.push(("wedding_date", json!("未定")));
            }
            if f.at("reporter").is_null() {
                set.push(("reporter", f.at("reporter_name").clone()));
            }
            for (k, v) in set {
                f.insert(k.into(), v);
            }
            f
        }).collect())
}
pub fn fitting_file(rows: Vec<Row>) -> Res<Vec<u8>> {
    let mut wb = Workbook::new();
    fitting_sheet(&mut wb, rows)?;
    wb.save_to_buffer().map_err(AppError::internal)
}

/// A date that may lack its year, or half of it: 12月1日, 12.1, 27.1.17.
fn loose_date(text: &str, year: i32) -> Option<String> {
    let s = trim(text);
    parse_date(s).or_else(|| {
        let n: Vec<&str> = s.split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty()).collect();
        if !s.starts_with(|c: char| c.is_ascii_digit()) || s.chars().any(|c| !(c.is_ascii_digit() || ".-/月日号年 ".contains(c))) {
            return None;
        }
        match n[..] {
            [m, d] if m.len() <= 2 && d.len() <= 2 => parse_date(&format!("{year}-{m}-{d}")),
            [y, m, d] if y.len() == 2 => parse_date(&format!("20{y}-{m}-{d}")),
            _ => None,
        }
    })
}
/// The shop's own table: one sheet for each month, a title above the headers, the day written once for all its rows,
/// and a name in pink for a client who tried on and left, or in blue for one who only had a look.
pub fn read_fittings(data: &[u8]) -> Res<Vec<Old>> {
    let bad = || fail("bad_file");
    if !data.starts_with(b"PK") {
        return Err(bad());
    }
    let mut wb: Xlsx<_> = Xlsx::new(Cursor::new(data)).map_err(|_| bad())?;
    let mut out = vec![];
    for name in wb.sheet_names() {
        let Ok(range) = wb.worksheet_range(&name) else { continue };
        let Some((top, left)) = range.start() else { continue };
        // Without its colors the table is still worth reading.
        let styles = wb.worksheet_style(&name).ok();
        let text = |v: &Data| match v {
            Data::DateTime(d) if d.is_datetime() && d.as_f64() < 1.0 => {
                let m = (d.as_f64() * 1440.0).round() as i64;
                format!("{:02}:{:02}", m / 60, m % 60)
            }
            v => cell_text(v),
        };
        let rows: Vec<Vec<String>> = range.rows().map(|r| r.iter().take(60).map(text).collect()).collect();
        let Some(head) = rows.iter().take(10).position(|r| r.iter().any(|c| c.contains("姓名")) && r.iter().any(|c| c.contains("时间") || c.contains("日期"))) else { continue };
        let title = rows[..head].iter().flatten().chain([&name]).cloned().collect::<Vec<_>>().join(" ");
        let year = Regex::new("20[0-9][0-9]").ok().and_then(|r| r.find(&title).and_then(|m| m.as_str().parse().ok())).unwrap_or_else(|| today()[..4].parse().unwrap_or(2026));
        let find = |words: &[&str]| rows[head].iter().position(|h| words.iter().any(|w| h.contains(w)));
        let time = find(&["试纱时间", "预约时间", "到店时间"]);
        // Which of 时间 and 日期 holds the date and which the day of the week differs from shop to shop.
        let Some(date) = (0..rows[head].len()).find(|i| Some(*i) != time && ["时间", "日期"].iter().any(|w| rows[head][*i].contains(w)) && rows[head + 1..].iter().any(|r| loose_date(&r[*i], year).is_some())) else { continue };
        let cols = [find(&["姓名"]), find(&["电话", "手机"]), find(&["婚期"]), find(&["渠道", "来源"]), time, find(&["报备"]), find(&["礼服师"]), find(&["备注"])];
        let mut at = None;
        for (n, r) in rows.iter().enumerate().skip(head + 1) {
            at = loose_date(&r[date], year).or(at);
            let Some(on) = &at else { continue };
            let [name, phone, wedding, channel, time, reporter, stylist, note] = cols.map(|c| c.map_or("", |c| r[c].as_str()));
            if name.is_empty() && note.is_empty() {
                continue;
            }
            let mut notes = vec![note.to_string()];
            let number = normalize_phone(phone);
            let number = if check_phone(&number).is_ok() { number } else { notes.push(format!("电话：{phone}")); String::new() };
            let wedding_date = loose_date(wedding, year);
            let tbd = wedding.contains("未定");
            if wedding_date.is_none() && !tbd && !wedding.is_empty() {
                notes.push(format!("婚期：{wedding}"));
            }
            let clock = read_time(time).unwrap_or_else(|| { notes.push(format!("时间：{time}")); String::new() });
            let color = cols[0].and_then(|c| styles.as_ref()?.get((top + n as u32, left + c as u32))?.fill.as_ref()?.get_color());
            let result = match color.map(|c| (c.red as i32, c.green as i32, c.blue as i32)) {
                Some((r, g, b)) if r > g + 20 && b >= g && g > 80 => "tried",
                Some((r, g, b)) if b > r + 20 && b >= g => "left",
                // What is over needs no more looking after.
                _ if *on < today() => "done",
                _ => "booked",
            };
            let cut = |s: &str, max: usize| s.chars().take(max).collect::<String>();
            out.push(Old { date: on.clone(), time: clock, name: cut(name, 60), phone: number, wedding: wedding_date, tbd, channel: cut(channel, 30), reporter: cut(reporter, 60), stylist: cut(stylist, 60), note: cut(notes.join(" ").trim(), 500), result });
            if out.len() > MAX_ROWS {
                return Err(fail("too_many_rows").with(json!({ "max": MAX_ROWS })));
            }
        }
    }
    if out.is_empty() { Err(fail("no_fittings")) } else { Ok(out) }
}

/// Only the commissions being looked at, to hand to the partner shop.
pub fn commission_file(s: &Store, q: &Row) -> Res<Vec<u8>> {
    let mut wb = Workbook::new();
    commission_sheet(&mut wb, partners::commissions(s, q)?)?;
    wb.save_to_buffer().map_err(AppError::internal)
}

/// Clients table as a single sheet, used for both filtered list export and full workbook export.
fn customer_sheet(wb: &mut Workbook, s: &Store, rows: Vec<Row>) -> Res<()> {
    let labels: HashMap<i64, String> = s.all("SELECT id,name FROM labels", p![])?.iter().map(|l| (l.i("id"), l.s("name").to_string())).collect();
    let stages: HashMap<String, String> = s.all("SELECT code,name FROM stages", p![])?.iter().map(|x| (x.s("code").to_string(), x.s("name").to_string())).collect();
    let mut columns: Vec<Column> = FIELDS.iter().map(|(k, title, _)| (*title, *k, if *k == "notes" { 40.0 } else { 16.0 })).collect();
    columns.extend([("介绍客户数", "referral_count", 12.0), ("添加时间", "created_at", 20.0)]);
    let rows = rows.into_iter().map(|mut c| {
        let t = local_time(c.s("created_at"));
        c.insert("created_at".into(), t.into());
        for (to, from) in [("source", "source_name"), ("referrer", "referrer_name"), ("owner", "owner_name")] {
            let v = c.at(from).clone();
            c.insert(to.into(), v);
        }
        let stage = stages.get(c.s("stage")).map(String::as_str).unwrap_or(c.s("stage"));
        let tags: Vec<&str> = c.s("tag_ids").split(',').filter_map(|t| labels.get(&t.parse().ok()?).map(String::as_str)).collect();
        let tags = tags.join("、");
        for (k, v) in [("stage", stage.into()), ("tags", tags.into())] {
            c.insert(k.into(), v);
        }
        c
    }).collect();
    sheet(wb, "客户", &columns, rows)
}

/// Only the clients currently shown in the list.
pub fn customer_file(s: &Store, rows: Vec<Row>) -> Res<Vec<u8>> {
    let mut wb = Workbook::new();
    customer_sheet(&mut wb, s, rows)?;
    wb.save_to_buffer().map_err(AppError::internal)
}

pub fn workbook(s: &Store, with_fittings: bool) -> Res<Vec<u8>> {
    let mut wb = Workbook::new();
    // Replaces codes by words, cents by yuan and stored moments by local time.
    let tidy = |mut r: Row, words: &[(&str, &str)], money: &[&str]| -> Row {
        for (k, list) in words {
            let v = word(list, r.s(k));
            r.insert(k.to_string(), v);
        }
        for k in money {
            let v = r.i(k) as f64 / 100.0;
            r.insert(k.to_string(), json!(v));
        }
        let t = local_time(r.s("created_at"));
        r.insert("created_at".into(), t.into());
        r
    };

    customer_sheet(&mut wb, s, customers::export_rows(s)?)?;

    let rows = s.all("SELECT c.name AS customer,c.phone,f.channel,f.content,f.next_at,u.name AS user,f.created_at FROM follow_ups f
      JOIN customers c ON c.id=f.customer_id LEFT JOIN users u ON u.id=f.user_id WHERE c.deleted_at IS NULL ORDER BY f.id", p![])?;
    // Follow-ups are no longer written down; what older versions recorded stays available here.
    if !rows.is_empty() {
        sheet(&mut wb, "跟进记录", &[("客户姓名", "customer", 16.0), ("手机号", "phone", 16.0), ("方式", "channel", 10.0), ("内容", "content", 60.0), ("下次跟进", "next_at", 14.0), ("跟进人", "user", 14.0), ("时间", "created_at", 20.0)],
            rows.into_iter().map(|f| tidy(f, &[("channel", CHANNEL)], &[])).collect())?;
    }

    let rows = s.all("SELECT a.name AS a,b.name AS b,r.type,r.note FROM relations r JOIN customers a ON a.id=r.a_id JOIN customers b ON b.id=r.b_id
      WHERE a.deleted_at IS NULL AND b.deleted_at IS NULL ORDER BY r.id", p![])?;
    sheet(&mut wb, "客户关系", &[("客户", "a", 16.0), ("关系", "type", 10.0), ("客户", "b", 16.0), ("备注", "note", 40.0)], rows.into_iter().map(|r| tidy(r, &[("type", RELATION)], &[])).collect())?;

    let rows = s.all("SELECT * FROM products ORDER BY id", p![])?;
    sheet(&mut wb, "商品", &[("编号", "code", 14.0), ("名称", "name", 20.0), ("类型", "type", 10.0), ("尺码", "size", 8.0), ("颜色", "color", 10.0), ("库存", "qty", 8.0), ("租金", "rent_price", 10.0),
        ("售价", "sale_price", 10.0), ("押金", "deposit", 10.0), ("进价", "cost", 10.0), ("状态", "state", 10.0), ("备注", "notes", 30.0)],
        rows.into_iter().map(|p| {
            let sold = p.s("kind") == "single" && p.i("qty") == 0;
            let mut p = tidy(p, &[("type", P_TYPE), ("state", P_STATE)], &["rent_price", "sale_price", "deposit", "cost"]);
            if sold {
                p.insert("state".into(), "已售出".into());
            }
            p
        }).collect())?;

    let rows = s.all("SELECT o.*,c.name AS customer,c.phone,(SELECT group_concat(CASE i.mode WHEN 'rent' THEN '租 ' ELSE '购 ' END||p.name||' ×'||i.qty,'、') FROM order_items i
      JOIN products p ON p.id=i.product_id WHERE i.order_id=o.id) AS goods FROM orders o JOIN customers c ON c.id=o.customer_id ORDER BY o.id", p![])?;
    sheet(&mut wb, "订单", &[("订单号", "no", 16.0), ("客户", "customer", 14.0), ("手机号", "phone", 16.0), ("商品", "goods", 40.0), ("状态", "status", 10.0), ("取纱日期", "pickup_date", 12.0), ("归还日期", "return_date", 12.0),
        ("应收", "due", 10.0), ("已收", "paid", 10.0), ("在押押金", "held", 10.0), ("备注", "notes", 30.0), ("下单时间", "created_at", 20.0)],
        rows.into_iter().map(|o| tidy(o, &[("status", O_STATE)], &["due", "paid", "held"])).collect())?;

    let money: [Column; 9] = [("订单号", "no", 16.0), ("客户", "customer", 14.0), ("类型", "type", 12.0), ("金额", "amount", 12.0), ("方式", "method", 10.0), ("备注", "note", 30.0), ("经手人", "user", 14.0), ("时间", "created_at", 20.0), ("已作废", "voided", 8.0)];
    for (name, table, types) in [("收退款", "payments", PAY), ("附加费用", "charges", CHARGE)] {
        let rows = s.all(&format!("SELECT x.*,o.no,c.name AS customer,u.name AS user,CASE WHEN x.voided_at IS NULL THEN '' ELSE '是' END AS voided FROM {table} x JOIN orders o ON o.id=x.order_id JOIN customers c ON c.id=o.customer_id
          LEFT JOIN users u ON u.id=x.user_id ORDER BY x.id"), p![])?;
        let columns: Vec<Column> = money.into_iter().filter(|c| table == "payments" || c.1 != "method").collect();
        sheet(&mut wb, name, &columns, rows.into_iter().map(|x| tidy(x, &[("type", types), ("method", METHOD)], &["amount"])).collect())?;
    }

    let rows = s.all("SELECT r.*,a.name AS referrer,b.name AS customer,o.no FROM rewards r JOIN customers a ON a.id=r.referrer_id JOIN customers b ON b.id=r.customer_id JOIN orders o ON o.id=r.order_id ORDER BY r.id", p![])?;
    sheet(&mut wb, "介绍奖励", &[("介绍人", "referrer", 14.0), ("新客户", "customer", 14.0), ("订单号", "no", 16.0), ("奖励", "amount", 12.0), ("单位", "unit", 8.0), ("状态", "status", 16.0), ("时间", "created_at", 20.0)],
        rows.into_iter().map(|r| {
            let points = r.s("mode") == "points";
            let status = match (r.truthy("revoked_at"), r.truthy("paid_at")) {
                (true, true) => "已撤销，需追回",
                (true, false) => "已撤销",
                (false, true) => "已发放",
                (false, false) => "待发放",
            };
            let mut r = tidy(r, &[], if points { &[] } else { &["amount"] });
            r.insert("unit".into(), if points { "积分" } else { "元" }.into());
            r.insert("status".into(), status.into());
            r
        }).collect())?;
    if with_fittings {
        fitting_sheet(&mut wb, fittings::all_rows(s, "")?)?;
    }
    commission_sheet(&mut wb, partners::commissions(s, &Row::from_iter([("show".to_string(), json!("all"))]))?)?;
    wb.save_to_buffer().map_err(AppError::internal)
}
