//! Figures for the dashboard. Everything is counted with the filters of the lists, so opening a list
//! from a chart shows exactly what was counted.
use serde_json::{Value, json};

use crate::auth::User;
use crate::db::{Sql, Store};
use crate::util::*;
use crate::{customers, orders, p};

const ADDED: &str = "strftime('%Y-%m',c.created_at,'localtime')";
const ORDERED: &str = "strftime('%Y-%m',o.created_at,'localtime')";

fn only(pairs: &[(&str, &str)]) -> Row {
    pairs.iter().map(|(k, v)| (k.to_string(), Value::from(*v))).collect()
}

pub fn board(s: &Store, u: &User, q: &Row) -> Res {
    let today = today();
    let asked = text(q, "year", 4)?;
    let year = if asked.is_empty() { today[..4].to_string() } else { asked };
    let last = year.parse::<i64>().ok().filter(|y| (1900..=2200).contains(y)).ok_or_else(|| fail("invalid_input"))? - 1;
    let last = last.to_string();
    // A year still running is compared with the same days of the year before.
    let until = if year == today[..4] { format!("{last}{}", &today[4..]) } else { format!("{last}-12-31") };

    let clients = |filter: &[(&str, &str)], columns: &str, rest: &str, more: Vec<Sql>| -> Res<Vec<Row>> {
        let (w, mut p) = customers::filter(u, customers::own(u), &only(filter))?;
        p.extend(more);
        s.all(&format!("SELECT {columns} FROM customers c LEFT JOIN sources s ON s.id=c.source_id LEFT JOIN users cu ON cu.id=c.created_by WHERE {w} {rest}"), p)
    };
    let sales = |filter: &[(&str, &str)], columns: &str, rest: &str, more: Vec<Sql>| -> Res<Vec<Row>> {
        let (w, mut p) = orders::filter(u, &only(filter))?;
        p.extend(more);
        s.all(&format!("SELECT {columns} FROM orders o JOIN customers c ON c.id=o.customer_id WHERE {w} {rest}"), p)
    };
    let first = |rows: Vec<Row>| rows.into_iter().next().unwrap_or_default();
    const SUMS: &str = "COUNT(*) AS n,COALESCE(SUM(o.due),0) AS due,COALESCE(SUM(o.paid),0) AS paid";

    let (mut months, mut money) = (vec![], vec![]);
    for y in [last.as_str(), year.as_str()] {
        months.extend(clients(&[("month", y)], &format!("{ADDED} AS month,COUNT(*) AS n"), "GROUP BY 1 ORDER BY 1", p![])?);
        money.extend(sales(&[("month", y), ("show", "live")], &format!("{ORDERED} AS month,{SUMS}"), "GROUP BY 1 ORDER BY 1", p![])?);
    }
    let this = [("month", year.as_str())];
    let staff = if u.own_only() { vec![] } else {
        clients(&this, "c.created_by AS id,cu.name,COUNT(*) AS n,SUM(c.stage='won') AS won", "AND c.created_by IS NOT NULL GROUP BY c.created_by ORDER BY n DESC,c.created_by", p![])?
    };
    Ok(json!({
        "today": today, "year": year,
        "total": first(clients(&[], "COUNT(*) AS n", "", p![])?).i("n"),
        "years": clients(&[], &format!("substr({ADDED},1,4) AS year,COUNT(*) AS n"), "GROUP BY 1 ORDER BY 1", p![])?,
        "order_years": sales(&[("show", "live")], &format!("DISTINCT substr({ORDERED},1,4) AS year"), "ORDER BY 1", p![])?,
        "before": {
            "clients": first(clients(&[("month", &last)], "COUNT(*) AS n", "AND date(c.created_at,'localtime')<=?", p![&until])?).i("n"),
            "due": first(sales(&[("month", &last), ("show", "live")], SUMS, "AND date(o.created_at,'localtime')<=?", p![&until])?).i("due"),
        },
        "months": months, "orders": money,
        "stages": clients(&this, "c.stage,COUNT(*) AS n", "GROUP BY 1", p![])?,
        "sources": clients(&this, "c.source_id AS id,s.code,s.name,COUNT(*) AS n,SUM(c.stage='won') AS won", "GROUP BY c.source_id ORDER BY n DESC,s.sort,s.id", p![])?,
        "staff": staff,
        "weddings": clients(&[], "substr(c.wedding_date,1,7) AS month,COUNT(*) AS n", "AND c.wedding_date>=? AND c.wedding_date<? GROUP BY 1 ORDER BY 1",
            p![format!("{}-01", &today[..7]), format!("{}{}-01", today[..4].parse::<i64>().unwrap_or(0) + 1, &today[4..7])])?,
    }))
}
