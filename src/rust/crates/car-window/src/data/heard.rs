//! Which status is news. A redrawn list or a read without a status brings none, and what is known stands.
use car_surface::wire::StatusSnapshot;

#[derive(Default)]
pub(crate) struct Heard {
    /// How many statuses have come to stand as the window's own.
    pub status: u64,
    /// How often an open Settings page has asked, and what it was last told, with which of its questions that answers.
    pub asked: u64,
    pub poll: Option<(u64, StatusSnapshot)>,
}
impl Heard {
    pub fn stated(&mut self) {
        self.status += 1;
        self.poll = None
    }
    pub fn polled(&mut self, status: StatusSnapshot) {
        self.poll = Some((self.asked, status))
    }
}
