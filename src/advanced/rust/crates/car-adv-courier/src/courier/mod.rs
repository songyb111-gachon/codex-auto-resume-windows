//! `courier/`: the notification courier and the remote reach, the one module family that
//! talks to a network. `main` is `courier/__main__.py`; `courier/pythonorg.py` is retired.

pub mod address;
pub mod api;
pub mod channels;
pub mod feed;
pub mod http;
pub mod idna;
pub mod keep;
pub mod launch;
pub mod mailbox;
pub mod main;
mod nameprep_gen;
pub mod outbox;
pub mod page;
pub mod remote;
pub mod resident;
pub mod scoped;
pub mod telegram;
