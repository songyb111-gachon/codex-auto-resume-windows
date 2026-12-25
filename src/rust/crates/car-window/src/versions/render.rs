//! No Installed runner, even on a malformed job.
use super::*;
use car_ui::render_job::Json;

struct Recording(std::cell::Cell<Option<Output>>);
impl Runner for Recording {
    fn accounts(&self) -> bool {
        false
    }
    fn begin(&self, _: Request) -> Receiver<Event> {
        let (tx, rx) = std::sync::mpsc::channel();
        if let Some(answer) = self.0.take() {
            let _ = tx.send(Event::End(answer));
        }
        rx
    }
}

pub(crate) fn recorded(locale: &str, j: &Json) -> Option<Versions> {
    let listing = j["listing"].as_str().unwrap_or_default();
    let chosen = j["selected"].as_u64().and_then(|n| usize::try_from(n).ok());
    let mut v = Versions::new(locale, Box::new(Recording(Default::default())));
    if j["waiting"] == true {
        v.request = None;
        return Some(v);
    }
    if let Some(phase) = j["phase"].as_str() {
        v.request = None;
        v.catalog = Some(parse::listing(listing, 0).ok()?);
        v.chosen = chosen;
        v.selected()?;
        v.accounts = j["accounts"] == true;
        v.observe = j["observe_only"] == true;
        let lines = j["lines"].as_str().unwrap_or_default();
        for line in lines.lines() {
            v.run.line(line)
        }
        v.phase = match phase {
            "confirm" => Phase::Confirm,
            "progress" => Phase::Installing,
            "finished" => {
                let code = i32::try_from(j["code"].as_i64()?).ok()?;
                v.ended(Output {
                    end: End::Done(code),
                    printed: lines.into(),
                    errors: String::new(),
                });
                Phase::Finished
            }
            _ => return None,
        };
    } else {
        v.runner = Box::new(Recording(
            Some(Output {
                end: End::Done(
                    j["code"]
                        .as_i64()
                        .and_then(|n| i32::try_from(n).ok())
                        .unwrap_or(0),
                ),
                printed: listing.into(),
                errors: String::new(),
            })
            .into(),
        ));
        v.preselect = chosen;
    }
    Some(v)
}
