//! The edition's partial methods. No second edition is linked by the standard program.
use crate::{hero::Hero, pages::PageSpec, reopen::Request};
use car_surface::wire::{Dashboard, PendingRow};
use car_ui::tree::{NodeId, Tree};

pub enum ListKind {
    Pending,
    History,
}
pub trait ListExt {
    fn build(&self, _tree: &mut Tree, _host: NodeId) {}
    fn buttons(&self, _tree: &mut Tree, _host: NodeId) {}
    fn update(&self, _tree: &mut Tree, _row: Option<&PendingRow>) {}
    fn join(&self, _rows: &mut Vec<PendingRow>) {}
    fn cells(&self, _row: &PendingRow, _cells: &mut Vec<String>) {}
    fn open(&self, _row: &PendingRow) -> bool {
        false
    }
    fn clear(&self) -> bool {
        false
    }
}
pub trait WindowPlug {
    fn pages(&self) -> &[PageSpec] {
        &[]
    }
    fn built(&self, _tree: &mut Tree) {}
    fn snapshot(&self, _data: Option<&Dashboard>) {}
    fn usage_asked(&self) {}
    fn overview_cards(&self, _tree: &mut Tree, _host: NodeId) {}
    /// Supply the edition label even before the first status names it.
    fn hero(&self, _hero: &mut Hero) {}
    fn usage_note(&self, _note: &mut String) {}
    fn list_ext(&self, _list: ListKind) -> Option<&dyn ListExt> {
        None
    }
    fn timeline_line(&self, _row: &PendingRow, _text: &mut String) {}
    fn argument(&self, _arg: &str, _request: &mut Request) -> bool {
        false
    }
    fn reopen_arguments(&self, _request: &Request) -> Vec<String> {
        vec![]
    }
    fn render_state(&self, _name: &str) -> bool {
        false
    }
}
pub struct NoPlug;
impl WindowPlug for NoPlug {}
