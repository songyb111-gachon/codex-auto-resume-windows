//! Text services follow the live dialog. Windows may reenter the owner while
//! tracking its edit menu, so keep only copied entries and the control id.
use super::*;
use car_ui::{
    edit::{Action, Editor},
    tree::NodeId,
};
use ui::{
    Point,
    clipboard::{Clipboard, System},
    ime, popup,
};

pub(super) struct Editing {
    context: ime::Session<'static>,
    request: Option<(NodeId, Option<Point>)>,
}
impl Editing {
    pub fn new(s: &Session) -> Self {
        Self {
            context: s.input_method().expect("new dialog"),
            request: None,
        }
    }
    pub fn follow(&self, s: &Session) {
        let Some((target, caret, scale)) = s.with_dialog(|d| {
            let e = d.focus.and_then(|id| d.tree.get::<Editor>(id));
            (
                e.map_or(ime::Target::None, Editor::ime_target),
                e.and_then(|e| e.caret().ok().flatten()),
                d.room.scale,
            )
        }) else {
            return;
        };
        self.context.focus(target);
        if let Some(rect) = caret {
            s.with_window(|w| ime::place(w, rect, scale));
        }
        s.with_dialog(|d| {
            let mut ids = vec![];
            d.tree.walk(|n| {
                if d.tree.get::<Editor>(n.id).is_some() {
                    ids.push(n.id)
                }
            });
            for id in ids {
                d.tree
                    .change::<Editor>(id, |e| e.receive().then_some(Change::Look));
            }
        });
    }
    pub fn before(&mut self, s: &Session, event: &Event) -> bool {
        if matches!(
            event,
            Event::Menu(_)
                | Event::Key(ui::window::Key {
                    down: true,
                    code: 9 | 13 | 27,
                    ..
                })
        ) {
            self.context.complete()
        }
        self.follow(s);
        let Event::Menu(mouse) = event else {
            return false;
        };
        self.request = s
            .with_dialog(|d| {
                let id = match mouse {
                    Some(p) => d.tree.at(*p),
                    None => d.focus,
                }?;
                d.tree.get::<Editor>(id)?;
                d.focus(&s.clock(), id, By::Pointer);
                Some((id, *mouse))
            })
            .flatten();
        self.request.is_some()
    }
    pub fn menu(&mut self, s: &Session) {
        let Some((id, point)) = self.request.take() else {
            return;
        };
        let Some(mut clip) = s.with_window(|w| System(w.number())) else {
            return;
        };
        let paste = clip.available();
        let Some((entries, at, scale, rtl)) = s
            .with_dialog(|d| {
                let e = d.tree.get::<Editor>(id)?;
                Some((
                    e.menu(paste),
                    e.menu_at(point).ok()?,
                    d.room.scale,
                    d.room.flow == Flow::RightToLeft,
                ))
            })
            .flatten()
        else {
            return;
        };
        let (items, actions) = commands(&entries);
        let picked = s
            .with_window(|w| {
                let (x, y) = popup::origin(w);
                let here = (
                    x + (at.x * scale).round() as i32,
                    y + (at.y * scale).round() as i32,
                );
                popup::native_menu(w, &items, here, rtl)
            })
            .flatten();
        if let Some(&Some(action)) = picked.and_then(|i| actions.get(i)) {
            s.with_dialog(|d| {
                d.tree
                    .change::<Editor>(id, |e| e.run(action, &mut clip).then_some(Change::Look));
            });
        }
    }
}

fn commands(entries: &[car_ui::edit::Entry]) -> (Vec<popup::Entry>, Vec<Option<Action>>) {
    // TrackPopupMenu returns zero for cancellation.
    let mut actions = vec![None];
    let mut items = vec![];
    for e in entries {
        if e.rule_before {
            items.push(popup::Entry {
                title: String::new(),
                checked: false,
                rule: true,
                command: 0,
                enabled: false,
                children: vec![],
            });
        }
        let mut title = e.label.clone();
        if !e.shortcut.is_empty() {
            title.push('\t');
            title.push_str(&e.shortcut);
        }
        items.push(popup::Entry {
            title,
            checked: false,
            rule: false,
            command: actions.len(),
            enabled: e.enabled,
            children: vec![],
        });
        actions.push(e.enabled.then_some(e.action));
    }
    (items, actions)
}

#[test]
fn separators_and_disabled_edit_commands_cannot_be_selected() {
    use car_ui::edit::Entry;
    let entries = [
        Entry {
            label: "Cut".into(),
            shortcut: "Ctrl+X".into(),
            action: Action::Cut,
            enabled: false,
            rule_before: false,
        },
        Entry {
            label: "All".into(),
            shortcut: String::new(),
            action: Action::All,
            enabled: true,
            rule_before: true,
        },
    ];
    let (menu, actions) = commands(&entries);
    assert_eq!(menu[0].title, "Cut\tCtrl+X");
    assert!(menu[1].rule);
    assert_eq!(actions, [None, None, Some(Action::All)]);
    assert_eq!(menu[2].command, 2);
}
