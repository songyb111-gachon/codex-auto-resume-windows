//! SettingsPage.cs FollowEdits: Save has the page's accent only while there is something to save.
use super::*;
use crate::page::{Page, View};
use car_ui::{
    chrome::Spoken,
    controls::button::{Button, Weight},
};
use std::cell::Cell;

thread_local! {
    static EDITED: Cell<bool> = const { Cell::new(false) };
}
struct Edited;
impl Page for Edited {
    fn build(&mut self, _: &mut View<'_>) {}
    fn dirty(&self) -> bool {
        EDITED.get()
    }
}

#[test]
fn save_is_made_at_rest_and_follows_the_unsaved_edits() {
    with_settings_scene(|surface, s, d| {
        surface.book.page(crate::pages::PageSpec {
            name: "edited",
            tab: "",
            create: || Box::new(Edited),
        });
        let theme = surface.skin.theme().clone();
        let look = |s: &super::super::Scene, which: usize| {
            let id = s.shell.footer.unwrap()[which];
            let button = s.shell.tree.get::<Spoken<Button>>(id).unwrap();
            button.0.paints(&theme)
        };
        let of = |weight| Button::new("", weight).paints(&theme);
        assert_ne!(of(Weight::Plain), of(Weight::Primary));
        assert_eq!(look(s, 1), of(Weight::Plain), "made at rest");
        for edited in [true, false, true] {
            EDITED.set(edited);
            surface.contents(s, d);
            let weight = if edited {
                Weight::Primary
            } else {
                Weight::Plain
            };
            assert_eq!(look(s, 1), of(weight), "{edited}");
            assert_eq!(look(s, 0), of(Weight::Plain), "Restore never has it");
        }
        // Built anew in the middle of an edit, it is what it was.
        let hero = s.hero.clone();
        surface.rebuild(s, d, hero);
        assert_eq!(look(s, 1), of(Weight::Primary));
    })
}
