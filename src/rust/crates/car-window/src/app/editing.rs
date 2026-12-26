//! What a person writes with an input method, in the main window and in every dialog alike: Windows is told which field is
//! written in and where its caret is, and what is still being composed is the field's before anything can read the words. A
//! composition is drawn in the field itself, in the field's own letters.
use super::*;
use car_ui::{
    edit::Editor,
    tree::{NodeId, Tree},
};
use ui::{Rect, ime, window::Pointer};

/// A window whose fields are written in. Windows calls back while it is told something, so nothing of it is borrowed then.
pub(super) trait Fields {
    /// With its tree, what has the keyboard in it, and its scale.
    fn tree<T>(&self, f: impl FnOnce(&mut Tree, Option<NodeId>, f32) -> T) -> Option<T>;
    fn window<T>(&self, f: impl FnOnce(&Window) -> T) -> Option<T>;
}

pub(super) struct Editing {
    context: ime::Session,
    placed: Cell<Option<(Rect, f32)>>,
}
impl Editing {
    pub fn new(context: ime::Session) -> Self {
        Self {
            context,
            placed: Cell::default(),
        }
    }
    /// The field that has the keyboard is the one written in; none where a password or no field has it.
    pub fn follow(&self, on: &impl Fields) {
        let Some((target, caret)) = on.tree(|tree, focus, scale| {
            let e = focus.and_then(|id| tree.get::<Editor>(id));
            (
                e.map_or(ime::Target::None, Editor::ime_target),
                e.and_then(|e| e.caret().ok().flatten())
                    .map(|at| (at, scale)),
            )
        }) else {
            return;
        };
        self.context.focus(target);
        // The place is the thread's, one for all its windows: said again whenever this one got the keyboard back.
        if on.window(ime::has_keyboard) != Some(true) {
            self.placed.set(None)
        } else if self.placed.replace(caret) != caret
            && let Some((at, scale)) = caret
        {
            on.window(|w| ime::place(w, at, scale));
        }
    }
    /// What is still being composed is the field's now, as when Windows' own edit loses the keyboard.
    pub fn complete(&self) {
        self.context.complete()
    }
}
/// Whether a composition ends before `event` does anything: a press, a menu, a request from another program, and the keys
/// that are the window's own. Those that belong to the input method, Enter and Escape in a composition among them, never
/// come as themselves (Windows sends VK_PROCESSKEY).
pub(super) fn finishes(event: &Event) -> bool {
    match event {
        Event::Menu(_) | Event::SystemChar(_) | Event::Open(_) => true,
        Event::Pointer(Pointer::Down { .. }) => true,
        Event::Key(k) => {
            k.down
                && (matches!(k.code, 9 | 13 | 27)
                    || k.held.control && matches!(k.code, 0x2d | 0x2e | 0x30..=0x5a))
        }
        _ => false,
    }
}
/// The fields of `on` for which something of Windows' waits.
fn waiting(on: &impl Fields) -> Vec<NodeId> {
    on.tree(|tree, _, _| {
        let mut ids = vec![];
        tree.walk(|n| {
            if tree.get::<Editor>(n.id).is_some_and(Editor::waiting) {
                ids.push(n.id)
            }
        });
        ids
    })
    .unwrap_or_default()
}
/// Puts it into them, for a dialog, whose page reads its fields on every pass. Whether there was any.
pub(super) fn receive(on: &impl Fields) -> bool {
    let ids = waiting(on);
    on.tree(|tree, _, _| {
        for &id in &ids {
            tree.change::<Editor>(id, |e| e.receive().then_some(Change::Look));
        }
    });
    !ids.is_empty()
}

/// The main window with the page on it.
struct Shown<'a> {
    state: &'a RefCell<Scene>,
    window: &'a Window,
}
impl Fields for Shown<'_> {
    fn tree<T>(&self, f: impl FnOnce(&mut Tree, Option<NodeId>, f32) -> T) -> Option<T> {
        let s = &mut *self.state.borrow_mut();
        let scale = s.shell.room.scale;
        Some(f(&mut s.shell.tree, s.router.focus, scale))
    }
    fn window<T>(&self, f: impl FnOnce(&Window) -> T) -> Option<T> {
        Some(f(self.window))
    }
}
impl Editing {
    /// What the input method did since is given to the page of its field as a key is, so that the page keeps the words. With
    /// `finish` what is still being composed goes with it. Whether anything changed.
    pub fn write(
        &self,
        state: &RefCell<Scene>,
        window: &Window,
        surface: &mut Surface<'_>,
        data: &Data,
        finish: bool,
    ) -> bool {
        let on = Shown { state, window };
        if finish {
            self.complete()
        }
        self.follow(&on);
        let ids = waiting(&on);
        for &id in &ids {
            let mut s = state.borrow_mut();
            if let Some(key) = s.shell.nodes.key(id) {
                surface.route(&mut s, data, &Event::Woken, Some(key));
            }
        }
        !ids.is_empty()
    }
    /// Before a page is built, where one is (`built`): the one that goes has its words whole, and one that is only made anew
    /// goes on composing in the new field ([`crate::page::Places`]).
    pub fn leave(
        &self,
        built: bool,
        state: &RefCell<Scene>,
        window: &Window,
        surface: &mut Surface<'_>,
        data: &Data,
    ) {
        if built && surface.book.current() != Some(data.page.as_str()) {
            self.write(state, window, surface, data, true);
        }
    }
}
