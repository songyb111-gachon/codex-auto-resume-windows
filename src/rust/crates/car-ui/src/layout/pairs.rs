//! DashboardPages.OverviewHeights. Use the narrower column for both needs.
use super::{NodeId, Pass, Pixels, shares};

impl Pass<'_> {
    pub(super) fn pair_needs(&mut self, ids: &[NodeId], width: i32, gap: f32) -> Vec<i32> {
        let width = (width - self.near(gap)).max(0) / 2;
        ids.chunks(2)
            .map(|row| {
                row.iter()
                    .map(|&id| self.height(id, width))
                    .max()
                    .unwrap_or(0)
            })
            .collect()
    }
    pub(super) fn place_pairs(&mut self, ids: &[NodeId], inner: Pixels, gap: f32, comfort: f32) {
        let needs = self.pair_needs(ids, inner.w, gap);
        let heights = heights(
            &needs,
            inner.h - self.between(gap, needs.len()),
            self.near(comfort),
        );
        let gap = self.near(gap);
        let room = (inner.w - gap).max(0);
        let mut y = inner.y;
        for (row, h) in ids.chunks(2).zip(heights) {
            self.place(row[0], Pixels::new(inner.x, y, room / 2, h));
            if let Some(&id) = row.get(1) {
                self.place(
                    id,
                    Pixels::new(inner.x + room / 2 + gap, y, room - room / 2, h),
                )
            }
            y += h + gap
        }
    }
}
fn heights(needs: &[i32], free: i32, comfort: i32) -> Vec<i32> {
    let Some(&tall) = needs.iter().max() else {
        return vec![];
    };
    let even = free / needs.len() as i32;
    if even >= tall {
        return vec![even.min(tall + comfort); needs.len()];
    }
    // Shares gives any odd pixel to the last row. Overview gives it to the first.
    let reverse: Vec<_> = needs.iter().rev().copied().collect();
    shares(&reverse, free).into_iter().rev().collect()
}
#[test]
fn pairs_keep_their_content_and_stop_at_comfort() {
    for (free, want) in [
        (120, [100, 70]),
        (189, [100, 89]),
        (201, [100, 100]),
        (500, [124, 124]),
    ] {
        assert_eq!(heights(&[100, 70], free, 24), want)
    }
    assert_eq!(heights(&[100, 60, 60], 241, 24), [100, 71, 70])
}
