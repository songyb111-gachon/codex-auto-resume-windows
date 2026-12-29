//! Dashboard refreshes commonly change only status. Keep one bounded, byte-exact
//! group of the following members per connection. Other layouts use the whole
//! envelope reader. Both pieces must be complete JSON values at their original depth.
use super::*;
use json::{Map, Str};

enum Saved {
    // The general bridge API returns a complete owned wire reply.
    Whole(String, Map),
    // The live window owns the parsed rows. Only that window can offer them back.
    Page(std::sync::Weak<str>),
}

enum Target<'a> {
    Whole,
    Page(Option<&'a Arc<str>>),
}

#[derive(Default)]
pub(super) struct Reader {
    tail: Option<Saved>,
    #[cfg(test)]
    bytes: usize,
}

impl Reader {
    fn parse(&mut self, text: &str, depth: u8) -> Option<Value> {
        #[cfg(test)]
        {
            self.bytes += text.len();
        }
        json::from_slice_bounded(text.as_bytes(), depth).ok()
    }

    fn compact(&mut self, line: &str, id: u32, target: Target<'_>) -> Option<Update> {
        if !(1024..=256 * 1024).contains(&line.len()) {
            return None;
        }
        let body = line
            .strip_prefix(&format!(r#"{{"id":{id},"reply":{{"ok":true,"status":"#))?
            .strip_suffix('}')?;
        let at = body.find(r#","pending":"#)?;
        let status = self.parse(&body[..at], 62)?;
        let tail = &body[at + 1..];
        let mut reply = Map::new();
        reply.insert("ok".into(), true.into());
        if matches!(target, Target::Page(_)) && !matches!(status, Value::Object(_)) {
            return None;
        }
        reply.insert("status".into(), status);
        let key = match (&self.tail, &target) {
            (Some(Saved::Page(saved)), Target::Page(Some(key)))
                if saved.ptr_eq(&Arc::downgrade(key)) && key.as_ref() == tail =>
            {
                Some(Arc::clone(key))
            }
            (Some(Saved::Whole(saved, fields)), Target::Whole) if saved == tail => {
                reply.extend(fields.clone());
                None
            }
            _ => {
                let rest = self.parse(&format!("{{{tail}"), 63)?.into_object().ok()?;
                if rest.contains_key(&Str::new("status")) || rest.contains_key(&Str::new("ok")) {
                    return None;
                }
                match target {
                    Target::Page(_) => {
                        let key: Arc<str> = tail.into();
                        self.tail = Some(Saved::Page(Arc::downgrade(&key)));
                        reply.extend(rest);
                        Some(key)
                    }
                    Target::Whole => {
                        self.tail = Some(Saved::Whole(tail.to_owned(), rest.clone()));
                        reply.extend(rest);
                        None
                    }
                }
            }
        };
        Some(Update {
            answer: Ok(Reply::Ok(reply)),
            tail: key,
        })
    }

    pub(super) fn page(&mut self, line: &str, id: u32, previous: Option<&Arc<str>>) -> Update {
        self.compact(line, id, Target::Page(previous))
            .unwrap_or_else(|| Update {
                answer: envelope(line, id),
                tail: None,
            })
    }

    pub(super) fn read(&mut self, line: &str, id: u32) -> Answer {
        if let Some(reply) = self.compact(line, id, Target::Whole) {
            return reply.answer;
        }
        #[cfg(test)]
        {
            self.bytes += line.len();
        }
        envelope(line, id)
    }
}

impl crate::data::Data {
    pub fn request(
        &self,
        client: &Client,
        read: crate::data::Read,
        call: Call,
        post: impl FnOnce(Update) + Send + 'static,
    ) -> Result<(), Error> {
        if read == crate::data::Read::Dashboard {
            client.page(call, self.tail.clone(), Box::new(post))
        } else {
            client.ask(call, move |answer| post(Update { answer, tail: None }))
        }
    }
}

#[test]
fn a_status_tick_decodes_less_than_a_quarter_of_the_dashboard() {
    use super::tests::{ask, pipe};
    let row = r#"{"name":"a \"quoted\" {name}, [with] \\ and 한국어 \n","at":1.5,"due":null,"on":true,"gates":{"usage":["PASS","ok"],"none":[]}}"#;
    let rows = std::iter::repeat_n(row, 30).collect::<Vec<_>>().join(",");
    let mut p = pipe();
    for id in 1..=4 {
        let a = ask(&mut p, id, Call::read("dashboard"));
        let line = format!(
            r#"{{"id":{id},"reply":{{"ok":true,"status":{{"watcher":{{"last_tick_at":{id}}},"text":"}}]\\"}},"pending":[{rows}],"history":[{rows}],"week":{{}},"none":null}}}}"#
        );
        let before = p.refresh.bytes;
        p.hear(id, Ok(line.clone()));
        let got = a.try_recv().unwrap().unwrap().into_value();
        assert_eq!(got, envelope(&line, id as u32).unwrap().into_value());
        let used = p.refresh.bytes - before;
        if id > 1 {
            assert!(
                used * 4 < line.len(),
                "decoded {used} of {} bytes",
                line.len()
            );
        }
    }
}

#[test]
fn only_exact_complete_members_can_be_reused() {
    let mut reader = Reader::default();
    let padding = "x".repeat(1200);
    let good = format!(
        r#"{{"id":7,"reply":{{"ok":true,"status":{{"n":2}},"pending":["{padding}"],"history":[]}}}}"#
    );
    let compare = |reader: &mut Reader, text: &str| {
        assert_eq!(
            reader.read(text, 7).map(Reply::into_value),
            envelope(text, 7).map(Reply::into_value)
        );
    };
    for other in [
        good.replace('x', "y"),
        good.replace("2", "3"),
        good.replace("7", "8"),
        good.replace("[]", "[1,]"),
        good.replace("[]", "[null]"),
        good.replace("[]", "{}"),
        good.replace(r#""history":[]"#, r#""status":null"#),
        good.replace(r#""n":2"#, r#""n":2,"pending":[1]"#),
        good.replace("[]", &format!("{}0{}", "[".repeat(63), "]".repeat(63))),
        good.replace("2", &format!("{}0{}", "[".repeat(62), "]".repeat(62))),
        good.replace("true", "false"),
        good.replace(":", ": "),
        format!("{good}x"),
    ] {
        compare(&mut reader, &good);
        compare(&mut reader, &other);
    }
    for (cut, _) in good.char_indices().step_by(17) {
        compare(&mut reader, &good[..cut]);
    }
}

#[cfg(test)]
mod checks;
