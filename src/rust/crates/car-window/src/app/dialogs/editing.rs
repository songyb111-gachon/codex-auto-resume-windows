//! Text services follow the live dialog. Windows may reenter the owner while
//! tracking its edit menu, so keep only copied entries and the control id.
use super::*;
use car_ui::{
    controls::number::Number,
    edit::Editor,
    menu::field::{self, FieldMenu},
    tree::NodeId,
};
use ui::{Point, ime};

pub(super) struct Editing {
    context: ime::Session<'static>,
    request: Option<(NodeId, Option<Point>)>,
    changed: std::cell::Cell<bool>,
}
impl Editing {
    pub fn new(s: &Session) -> Self {
        Self {
            context: s.input_method().expect("new dialog"),
            request: None,
            changed: Default::default(),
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
                d.tree.change::<Editor>(id, |e| {
                    let got = e.receive();
                    self.changed.set(self.changed.get() | got);
                    got.then_some(Change::Look)
                });
            }
        });
    }
    /// Whether the input method put something in a field since this was asked last: the page has not read it yet.
    pub fn take_changed(&self) -> bool {
        self.changed.take()
    }
    /// What is still being composed is the field's now, as when Windows' own edit loses the keyboard.
    pub fn complete(&self, s: &Session) {
        self.context.complete();
        self.follow(s);
    }
    pub fn before(&mut self, s: &Session, event: &Event) -> bool {
        if matches!(
            event,
            Event::Menu(_)
                | Event::SystemChar(_)
                | Event::Pointer(Pointer::Down { .. })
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
                if d.tree.get::<Editor>(id).is_none() && d.tree.get::<Number>(id).is_none() {
                    return None;
                }
                d.focus(&s.clock(), id, By::Pointer);
                Some((id, *mouse))
            })
            .flatten();
        self.request.is_some()
    }
    pub fn menu(&mut self, s: &Session, surface: &Surface<'_>) {
        let Some((id, point)) = self.request.take() else {
            return;
        };
        let Some(owner) = s.with_window(|w| w.number()) else {
            return;
        };
        let Some(menu) = s
            .with_dialog(|d| FieldMenu::from_tree(&mut d.tree, id, point, d.room, owner))
            .flatten()
        else {
            return;
        };
        if let Some(action) = s
            .with_window(|w| {
                menu.track(
                    w,
                    surface.skin.theme(),
                    surface.locale,
                    s.clock().for_menu(),
                )
                .ok()
                .flatten()
            })
            .flatten()
        {
            s.with_dialog(|d| field::apply(&mut d.tree, id, action, owner));
        }
    }
}
