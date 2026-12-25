//! Each builder gets the empty host below the tab strip. It owns its subtree.
use car_ui::tree::{NodeId, Tree};

pub type Build = fn(&mut Tree, NodeId, &crate::data::Data);
#[derive(Clone, Copy)]
pub struct PageSpec {
    pub name: &'static str,
    pub tab: &'static str,
    pub build: Build,
}

#[path = "diagnostics.rs"]
pub mod diagnostics;
#[path = "history.rs"]
pub mod history;
#[path = "overview.rs"]
pub mod overview;
#[path = "pending.rs"]
pub mod pending;
#[path = "settings/mod.rs"]
pub mod settings;
#[path = "statistics.rs"]
pub mod statistics;

pub const STANDARD: [PageSpec; 6] = [
    PageSpec {
        name: "overview",
        tab: "nav.overview",
        build: overview::build,
    },
    PageSpec {
        name: "pending",
        tab: "nav.pending",
        build: pending::build,
    },
    PageSpec {
        name: "history",
        tab: "nav.history",
        build: history::build,
    },
    PageSpec {
        name: "statistics",
        tab: "nav.statistics",
        build: statistics::build,
    },
    PageSpec {
        name: "diagnostics",
        tab: "nav.diagnostics",
        build: diagnostics::build,
    },
    PageSpec {
        name: "settings",
        tab: "nav.settings",
        build: settings::build,
    },
];

#[test]
fn order_is_the_released_page_order() {
    assert_eq!(STANDARD.map(|s| s.name), crate::reopen::PAGES);
}
