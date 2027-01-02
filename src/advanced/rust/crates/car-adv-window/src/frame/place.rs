//! Where the column of cards is scrolled to once it has been made again.
use super::{Features, Id, View};

impl Features {
    pub(super) fn column_top(&mut self, v: &View<'_>, scroll: Id) -> i32 {
        if let Some(y) = self.courier_top(v, scroll) {
            y
        } else if self.scroll_top {
            0
        } else if let Some(y) = self.analytics.order.place(v.tree) {
            y
        } else {
            (self.last_y * v.room.scale).round_ties_even() as i32
        }
    }
    /// AdvancedCourier.cs LandOnCourier: where the column is scrolled to for the courier's card, as it stands now. With push
    /// notices off there is no card, and the column stays at its top, where Turn on is.
    fn courier_top(&mut self, v: &View<'_>, scroll: Id) -> Option<i32> {
        if self.landing != crate::page::Landing::Now {
            return None;
        }
        self.landing = Default::default();
        let card = v.nodes.id("courier.card")?;
        let stack = std::iter::successors(Some(card), |id| v.tree.holder(*id))
            .find(|id| v.tree.holder(*id) == Some(scroll))?;
        Some(v.tree.pixels(card).y - v.tree.pixels(stack).y)
    }
}
