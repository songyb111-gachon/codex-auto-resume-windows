//! Where the person is in each text and number of a page, over a rebuild of its tree.
use super::Nodes;
use crate::page::Key;
use car_ui::{
    controls::number::Number,
    edit::{Editor, Selection, TextField},
    tree::{NodeId, Tree},
};

/// Read before the old controls go, given back to the new ones that hold the same words.
pub struct Places(Vec<(Key, Editor)>);

fn at<T>(tree: &mut Tree, id: NodeId, with: impl FnOnce(&mut Editor) -> T) -> Option<T> {
    let mut with = Some(with);
    let mut got = None;
    tree.change::<Editor>(id, |e| {
        got = with.take().map(|with| with(e));
        None
    });
    tree.change::<Number>(id, |n| {
        got = with.take().map(|with| with(n.editor()));
        None
    });
    got
}
impl Places {
    pub fn read(tree: &mut Tree, nodes: &Nodes) -> Self {
        Self(
            nodes
                .named
                .iter()
                .filter_map(|&(key, id)| Some((key, at(tree, id, |e| e.clone())?)))
                .filter(|(_, e)| e.selection() != Selection::default())
                .collect(),
        )
    }
    pub fn give(self, tree: &mut Tree, nodes: &Nodes) {
        for (key, was) in self.0 {
            let Some(id) = nodes.id(key) else { continue };
            at(tree, id, |e| {
                if e.value() == was.value() && e.selection() != was.selection() {
                    e.select(was.selection().anchor, was.selection().caret)
                }
            });
        }
    }
}

#[test]
fn a_rebuild_keeps_the_caret_where_the_words_are_the_same() {
    use car_ui::{
        controls::number::Bounds,
        edit::{Field, Kind},
        layout::Style,
    };
    let page = |words: &str, n: i64| {
        let mut tree = Tree::new(Style::default(), None);
        let mut nodes = Nodes::default();
        let mut e = Editor::new(Field::new(Kind::Multi, "Message"));
        e.load(words);
        let root = tree.root();
        let bounds = Bounds {
            least: 0,
            most: 9999,
            step: 1,
        };
        let text = tree.add(root, Style::default(), Some(Box::new(e))).unwrap();
        let number = Number::new("Count", n, bounds);
        let number = tree.add(root, Style::default(), Some(Box::new(number)));
        nodes.name("words", text);
        nodes.name("count", number.unwrap());
        (tree, nodes)
    };
    for (words, count, expected) in [("hello", 120, [(4, 2), (1, 1)]), ("other", 7, [(0, 0); 2])] {
        let (mut old, before) = page("hello", 120);
        at(&mut old, before.id("words").unwrap(), |e| e.select(4, 2)).unwrap();
        at(&mut old, before.id("count").unwrap(), |e| e.select(1, 1)).unwrap();
        let (mut new, after) = page(words, count);
        Places::read(&mut old, &before).give(&mut new, &after);
        let found = ["words", "count"].map(|key| {
            let s = at(&mut new, after.id(key).unwrap(), |e| e.selection()).unwrap();
            (s.anchor, s.caret)
        });
        assert_eq!(found, expected, "{words}");
    }
}
