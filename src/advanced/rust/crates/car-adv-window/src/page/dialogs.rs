//! What the page's own dialogs are told, each by its key.
use super::*;

impl Features {
    pub(super) fn told(&mut self, key: Key, s: &Session, e: Option<&Event>) {
        if let Some(editor) = &mut self.editor {
            editor.route(key, s, e)
        }
        if key == "examples"
            && let Some(e) = e
        {
            self.examples.route(s, e)
        }
        if key == "reset.find"
            && let Some(f) = &mut self.draft.find
        {
            f.route(s, e)
        }
        if key == "custom"
            && let Some(c) = self.custom.as_mut()
        {
            c.route(s, e)
        }
    }
    /// A screen reader's request that is more than the dialog can do by itself.
    pub(super) fn asked(&mut self, key: Key, s: &Session, r: &DialogAction) -> bool {
        let find = match key {
            "reset.find" => self.draft.find.as_mut(),
            "compose.find" => self.editor.as_mut().and_then(|e| e.find.as_mut()),
            _ => None,
        };
        find.is_some_and(|f| f.access(s, r))
    }
}
