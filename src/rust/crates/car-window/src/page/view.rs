//! What a page is given to draw with, and the few things every page does with it.
use super::*;

pub struct View<'a> {
    pub tree: &'a mut Tree,
    pub host: NodeId,
    pub nodes: &'a mut Nodes,
    pub data: &'a Data,
    pub locale: &'a str,
    pub theme: &'a Theme,
    pub clock: &'a Clock,
    pub room: Room,
    pub measure: Measuring<'a>,
    pub plug: &'a dyn WindowPlug,
}
impl View<'_> {
    /// First pass asks the host to track outside the tree borrow. On return,
    /// commit through the same page logic as typing, including policy checks.
    pub fn edit_menu(&mut self, id: NodeId, event: &Event) -> car_ui::edit::Reply {
        use car_ui::{
            edit::{Action, Reply},
            menu::field::{self, FieldMenu},
        };
        let Event::Menu(mouse) = event else {
            return Reply::Pass;
        };
        if let Some((target, action)) = self.nodes.menu_choice.take() {
            if target == id {
                field::apply(self.tree, id, action, self.nodes.owner);
                if !matches!(action, Action::All | Action::Copy)
                    || self.tree.get::<car_ui::edit::Editor>(id).is_some()
                {
                    return Reply::Taken;
                }
            }
        } else if let Some(menu) =
            FieldMenu::from_tree(self.tree, id, *mouse, self.room, self.nodes.owner)
        {
            self.nodes.menu_request = Some((id, menu));
        }
        // A request or selection alone must not schedule a numeric write.
        Reply::Menu
    }
    pub fn button(&mut self, parent: NodeId, key: Key, text: &str, weight: Weight) -> NodeId {
        let id = self
            .tree
            .add(
                parent,
                Style::default(),
                Some(Box::new(Spoken(Button::new(text, weight)))),
            )
            .unwrap();
        self.nodes.name(key, id);
        self.nodes.buttons.push(id);
        self.nodes.stops.push(id);
        id
    }
    /// LogsButton: whose a View logs... is, for a screen reader.
    pub fn describe(&mut self, id: NodeId, of: &str) {
        self.tree.change::<Spoken<Button>>(id, |b| {
            b.0.describe(of);
            None
        })
    }
    /// A button SetBusy names, which waits for the action in flight.
    pub fn enable(&mut self, id: NodeId, enabled: bool) {
        let ability = if !enabled {
            Ability::Off
        } else if self.data.busy.waiting() {
            Ability::Busy
        } else {
            Ability::Ready
        };
        self.able(id, ability)
    }
    /// One it does not name: it works through every action.
    pub fn free(&mut self, id: NodeId, enabled: bool) {
        self.able(
            id,
            if enabled {
                Ability::Ready
            } else {
                Ability::Off
            },
        )
    }
    fn able(&mut self, id: NodeId, ability: Ability) {
        self.tree
            .change::<Spoken<Button>>(id, |b| b.0.set_ability(self.clock, ability));
    }
    pub fn tip(&mut self, id: NodeId, text: String, auto_pop: Duration) {
        if let Some(tip) = self.nodes.tips.get_mut(&id) {
            return tip.reword(text);
        }
        let mut tip = Tip::new(text, auto_pop);
        if self.nodes.hover.is_some_and(|(n, _)| n == id) {
            tip.enter(self.clock, car_ui::tip::DELAY)
        }
        self.nodes.tips.insert(id, tip);
    }
    pub fn word(&self, key: &str) -> String {
        self.data.word(self.locale, key)
    }
}
