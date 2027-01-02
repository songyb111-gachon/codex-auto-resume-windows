//! Add switches only after the recovery list (including its edition rows) is sorted.
use super::*;
use crate::display::{conversation, number};
use car_surface::wire::PendingRow;
use car_ui::list::Row;

pub(super) fn append(v: &View<'_>, rows: &mut Vec<table::Record>) {
    let Some(off) = &v.data.off_conversations else {
        return;
    };
    let w = Words {
        locale: v.locale,
        data: v.data,
    };
    let mut seen: std::collections::HashSet<String> = rows
        .iter()
        .filter_map(|(r, _)| text(r.record().to_row(), "thread_id").map(str::to_owned))
        .collect();
    let start = rows.len();
    for row in off {
        let mut m = row.record().to_row().clone();
        let Some(id) = text(&m, "thread_id").filter(|s| !s.is_empty()) else {
            continue;
        };
        if !seen.insert(id.to_owned()) {
            continue;
        }
        let key = format!("off:{id}");
        let mut name = conversation(&m);
        if let Some(home) = text(&m, "home").filter(|s| !s.is_empty()) {
            name.push_str(" · ");
            name.push_str(home);
        }
        let kind = table::category(&w, &m);
        let mut line = Row::new(
            key.clone(),
            vec![
                name,
                w.s("overlay.thread_disabled"),
                kind,
                String::new(),
                "—".into(),
                String::new(),
            ],
        );
        line.chip = Some(Token::Paused);
        line.switch = Some(false);
        m.insert("row_key".into(), key.into());
        m.insert("off_only".into(), true.into());
        m.insert("thread_enabled".into(), false.into());
        if let Some(row) = PendingRow::read(m.into()) {
            rows.push((row, line));
        }
    }
    let at = |r: &table::Record| number(r.0.record().to_row(), "completed_at");
    rows[start..].sort_by(|a, b| {
        at(b)
            .total_cmp(&at(a))
            .then_with(|| car_platform::ui::popup::compare(v.locale, &a.1.cells[0], &b.1.cells[0]))
    });
}
