//! One value at a time put where a reader looks: every kind of cell somebody else could have written there.
use car_machine::json::{Map, Str, Value};

/// The cell taken away, then one of every kind.
pub const CELLS: &[&str] = &[
    "missing",
    "null",
    "true",
    "false",
    "0",
    "7",
    "-3",
    "100000000000000000000000000000000000000000000",
    "0.0",
    "2.5",
    "1e300",
    r#""""#,
    r#""word""#,
    r#""12""#,
    r#""\ud800""#,
    "[]",
    r#"["word",3,null]"#,
    "{}",
    r#"{"word":1}"#,
];

pub fn json(text: &str) -> Value {
    car_machine::compat::loads(text).unwrap()
}

fn put(at: &mut Value, path: &[&str], cell: Option<&Value>) {
    let (first, rest) = path.split_first().unwrap();
    match at {
        Value::Array(items) => put_in(&mut items[first.parse::<usize>().unwrap()], rest, cell),
        Value::Object(map) if rest.is_empty() => match cell {
            Some(cell) => {
                map.insert(Str::from(*first), cell.clone());
            }
            None => {
                map.shift_remove(*first);
            }
        },
        Value::Object(map) => put_in(
            map.entry(Str::from(*first))
                .or_insert_with(|| Value::Object(Map::new())),
            rest,
            cell,
        ),
        _ => panic!("no {path:?}"),
    }
}

fn put_in(at: &mut Value, path: &[&str], cell: Option<&Value>) {
    if path.is_empty() {
        *at = cell.cloned().unwrap_or(Value::Null);
    } else {
        put(at, path, cell);
    }
}

/// `answer` of `whole` with each cell in turn at `path` (its steps parted by `/`), the cells of one answer together.
pub fn each(whole: &str, path: &str, answer: impl Fn(&Value) -> String) -> Vec<String> {
    let steps: Vec<&str> = path.split('/').collect();
    let mut said: Vec<(String, Vec<&str>)> = Vec::new();
    for cell in CELLS {
        let mut given = json(whole);
        let value = (*cell != "missing").then(|| json(cell));
        put(&mut given, &steps, value.as_ref());
        let now = answer(&given);
        match said.iter_mut().find(|(known, _)| *known == now) {
            Some((_, cells)) => cells.push(cell),
            None => said.push((now, vec![cell])),
        }
    }
    said.into_iter()
        .map(|(now, cells)| format!("{path} {} => {now}", cells.join(" ")))
        .collect()
}
