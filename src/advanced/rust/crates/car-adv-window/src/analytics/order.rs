//! The order of the projects and of the conversations in each: as they are answered, the largest use first, or by name.
use super::*;
use car_platform::ui::popup::compare;
use car_ui::{list::order::known, tree::Tree};
use std::cell::RefCell;

pub const ORDER: Key = "analytics.order";
const NAME: &str = "name";

#[derive(Default)]
pub struct Order {
    by_name: bool,
    /// It was chosen since the lines were last made.
    chosen: bool,
    /// Each line as it stands, by the project and the conversation it is of.
    lines: RefCell<Vec<(String, NodeId)>>,
    /// The line at the top of what is seen, and how far under that top it begins.
    read: Option<(String, i32)>,
}
impl Order {
    pub fn pick(&mut self, value: &str) {
        let by_name = value == NAME;
        self.chosen |= self.by_name != by_name;
        self.by_name = by_name;
    }
    /// What has no name of its own stands last.
    pub fn sorted<'a>(&self, m: &'a Map, key: &str, locale: &str) -> Vec<&'a Map> {
        let mut rows: Vec<_> = maps(m, key).collect();
        if self.by_name {
            rows.sort_by(|a, b| {
                known(text(a, "label"), text(b, "label"), false, |a, b| {
                    compare(locale, a, b)
                })
            });
        }
        rows
    }
    pub fn clear(&self) {
        self.lines.borrow_mut().clear()
    }
    pub fn made(&self, project: &str, conversation: &str, id: NodeId) {
        let key = format!("{project}\u{1f}{conversation}");
        self.lines.borrow_mut().push((key, id))
    }
    /// Nothing is followed from the start of the lines, where the choice itself is.
    pub fn read_at(&mut self, tree: &Tree, top: i32) {
        let lines = self.lines.borrow();
        let under = |id: &NodeId| tree.pixels(*id).y - base(tree, *id) - top;
        self.read = lines
            .first()
            .filter(|(_, id)| tree.holds(*id) && under(id) < 0)
            .and_then(|_| {
                let mut lines = lines.iter();
                lines.find(|(_, id)| under(id) + tree.pixels(*id).h > 0)
            })
            .map(|(key, id)| (key.clone(), under(id)));
    }
    /// Where the column is scrolled to for the same line to stand where it stood.
    pub fn place(&mut self, tree: &Tree) -> Option<i32> {
        let chosen = std::mem::take(&mut self.chosen);
        let (key, under) = self.read.as_ref().filter(|_| self.by_name || chosen)?;
        let lines = self.lines.borrow();
        let id = lines.iter().find(|line| line.0 == *key)?.1;
        Some(tree.pixels(id).y - base(tree, id) - under)
    }
}
/// The top of the whole column, wherever it is scrolled to: its last holder but the page's own.
fn base(tree: &Tree, id: NodeId) -> i32 {
    let mut at = id;
    while let Some(up) = tree.holder(at) {
        if tree.page(up).is_some() {
            break;
        }
        at = up;
    }
    tree.pixels(at).y
}
impl Features {
    /// Where there is more than one line to put in order.
    pub(super) fn order_choice(&self, v: &mut View<'_>, p: NodeId, m: &Map) {
        let several = |m, key| maps(m, key).nth(1).is_some();
        if !several(m, "projects")
            && !maps(m, "projects").any(|project| several(project, "conversations"))
        {
            return;
        }
        let title = self.c.w(ORDER);
        let row = crate::options::row(v, p, &title);
        let pick = crate::dropdown::Pick {
            title,
            options: vec![
                (String::new(), v.word("sort.default")),
                (NAME.into(), self.c.w("analytics.by_name")),
            ],
            selected: if self.analytics.order.by_name {
                NAME
            } else {
                ""
            },
            live: true,
            width: None,
        };
        let id = crate::dropdown::add(v.tree, row, v.measure, v.locale, pick).0;
        crate::options::named(v, ORDER, id);
    }
}
