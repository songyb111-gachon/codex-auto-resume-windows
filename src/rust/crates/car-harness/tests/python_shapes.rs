//! Review inventory of shipped Rust source. The existing `ratchet.rs` integration
//! test still holds the emulation and unsafe ceilings, including the library total.
//! The machine crate's `reader_direct.rs` holds the general JSON reader answers.
//!
//! From the repository root, print and check all counts with:
//! cargo test -j 3 --offline --locked --manifest-path src/rust/Cargo.toml -p car-harness --test python_shapes -- --nocapture
//! In PowerShell, set `$env:CAR_LOWER_PYTHON_SHAPES = '1'` before that command
//! to accept decreases. Remove the variable afterward. Any increase or changed
//! crate membership refuses the entire rewrite.
//!
//! Count physical source lines once per column, including generated source.
//! These spellings are review leads. A plain get can belong to a Rust collection,
//! and a named call can belong to a wire protocol. Comments, development targets,
//! and test-only items are outside the count. Shipped strings contribute only
//! exception words and literal keys or names used as code operands.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use car_harness::ratchet::{NOT_SHIPPED, baseline_path, find_workspace};

#[rustfmt::skip]
const COLUMNS: [&str; 14] = [
    "Value", "Map", "get", "truthy", "Py<", "Raised", "TypeError",
    "errors", "helpers", "port-names", "keyed-get", "named-call", "named-arm", "binder-arg",
];
type Counts = [usize; COLUMNS.len()];
type Rows = BTreeMap<(String, String), Counts>;

#[rustfmt::skip]
const HELPERS: &[&str] = &[
    "pytext", "pyfmt", "py_str", "py_repr", "py_int", "py_strip", "pytime",
    "pyurl", "pyjson", "pybytes", "float_repr",
];

#[rustfmt::skip]
const ERRORS: &[&str] = &[
    "ArithmeticError", "AssertionError", "AttributeError", "BlockingIOError",
    "BrokenPipeError", "BufferError", "ChildProcessError", "ConnectionAbortedError",
    "ConnectionError", "ConnectionRefusedError", "ConnectionResetError", "DatabaseError",
    "DataError", "EOFError", "EnvironmentError", "FileExistsError",
    "FileNotFoundError", "FloatingPointError", "IOError", "ImportError",
    "IndentationError", "IndexError", "IntegrityError", "InterfaceError",
    "InternalError", "InterruptedError", "IsADirectoryError", "JSONDecodeError",
    "KeyError", "LookupError", "MemoryError", "ModuleNotFoundError",
    "NameError", "NotADirectoryError", "NotImplementedError", "NotSupportedError",
    "OSError", "OperationalError", "OverflowError", "PermissionError",
    "ProcessLookupError", "ProgrammingError", "RecursionError", "ReferenceError",
    "RuntimeError", "SubprocessError", "SyntaxError", "SystemError",
    "TabError", "TimeoutError", "TypeError", "UnboundLocalError",
    "UnicodeDecodeError", "UnicodeEncodeError", "UnicodeError", "UnicodeTranslateError",
    "ValueError", "WindowsError", "ZeroDivisionError",
];

#[derive(Clone, Copy)]
struct Token<'a> {
    text: &'a str,
    line: usize,
    string: Option<&'a str>,
}

fn word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn block_comment(text: &str) -> usize {
    let mut depth = 1;
    let mut end = 2;
    while depth != 0 {
        let next = text[end..].find(['/', '*']).expect("closed comment");
        end += next;
        match &text.as_bytes()[end..] {
            [b'/', b'*', ..] => {
                depth += 1;
                end += 2;
            }
            [b'*', b'/', ..] => {
                depth -= 1;
                end += 2;
            }
            _ => end += 1,
        }
    }
    end
}

fn quoted(text: &str, delimiter: char) -> Option<usize> {
    let mut escaped = false;
    for (index, c) in text.char_indices().skip(1) {
        if c == delimiter && !escaped {
            return Some(index + 1);
        }
        escaped = c == '\\' && !escaped;
    }
    None
}

fn string_literal(text: &str) -> Option<(usize, &str)> {
    let body = text.strip_prefix(['b', 'c']).unwrap_or(text);
    let prefix = text.len() - body.len();
    if body.starts_with('"') {
        let end = quoted(body, '"').expect("closed string");
        return Some((prefix + end, &body[1..end - 1]));
    }
    let raw = body.strip_prefix('r')?;
    let hashes = raw.bytes().take_while(|&byte| byte == b'#').count();
    let contents = raw[hashes..].strip_prefix('"')?;
    let closing = &raw[..hashes];
    let end = contents
        .match_indices('"')
        .find(|(index, _)| contents[index + 1..].starts_with(closing))
        .expect("closed raw string")
        .0;
    Some((prefix + 3 + 2 * hashes + end, &contents[..end]))
}

fn char_literal(text: &str) -> Option<usize> {
    let body = text.strip_prefix('b').unwrap_or(text);
    let contents = body.strip_prefix('\'')?;
    let first = contents.chars().next()?;
    let end = if first == '\\' {
        quoted(body, '\'')?
    } else if !matches!(first, '\'' | '\n' | '\r') && contents[first.len_utf8()..].starts_with('\'')
    {
        2 + first.len_utf8()
    } else {
        return None; // A lifetime or label.
    };
    Some(text.len() - body.len() + end)
}

fn tokenize(mut text: &str) -> Vec<Token<'_>> {
    let mut tokens = Vec::new();
    let mut line = 0;
    while let Some(c) = text.chars().next() {
        let (end, keep, string) = if c.is_whitespace() {
            (c.len_utf8(), false, None)
        } else if text.starts_with("//") {
            (text.find('\n').unwrap_or(text.len()), false, None)
        } else if text.starts_with("/*") {
            (block_comment(text), false, None)
        } else if let Some((end, string)) = string_literal(text) {
            (end, true, Some(string))
        } else if let Some(end) = char_literal(text) {
            (end, true, None)
        } else if word(c) || text.starts_with("r#") {
            let prefix = if text.starts_with("r#") { 2 } else { 0 };
            let end = text[prefix..]
                .find(|c| !word(c))
                .unwrap_or(text.len() - prefix);
            (prefix + end, true, None)
        } else if text.starts_with("::") || text.starts_with("=>") {
            (2, true, None)
        } else {
            (c.len_utf8(), true, None)
        };
        let (piece, rest) = text.split_at(end);
        if keep {
            tokens.push(Token {
                text: piece
                    .strip_prefix("r#")
                    .filter(|_| string.is_none())
                    .unwrap_or(piece),
                line,
                string,
            });
        }
        line += piece.bytes().filter(|&byte| byte == b'\n').count();
        text = rest;
    }
    tokens
}

fn starts(tokens: &[Token<'_>], words: &[&str]) -> bool {
    tokens.len() >= words.len()
        && tokens
            .iter()
            .zip(words)
            .all(|(token, word)| token.text == *word)
}

fn open(token: &str) -> bool {
    matches!(token, "(" | "[" | "{")
}

fn group_end(tokens: &[Token<'_>]) -> usize {
    debug_assert!(open(tokens[0].text));
    let mut depth = 0;
    for (index, token) in tokens.iter().enumerate() {
        match token.text {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => {
                depth -= 1;
                if depth == 0 {
                    return index + 1;
                }
            }
            _ => {}
        }
    }
    panic!("unclosed group on line {}", tokens[0].line + 1);
}

fn item_end(tokens: &[Token<'_>]) -> usize {
    let mut end = 0;
    while let Some(token) = tokens.get(end) {
        match token.text {
            ";" => return end + 1,
            "{" => return end + group_end(&tokens[end..]),
            "(" | "[" => end += group_end(&tokens[end..]),
            _ => end += 1,
        }
    }
    end
}

// True when the predicate requires the test configuration. A mixed `any`
// with a production feature can still ship, so keep that item.
fn requires_test(predicate: &[Token<'_>]) -> bool {
    if starts(predicate, &["test"]) {
        return predicate.len() == 1;
    }
    if !starts(predicate, &["all", "("]) && !starts(predicate, &["any", "("]) {
        return false;
    }
    let all = predicate[0].text == "all";
    let mut args = &predicate[2..group_end(&predicate[1..])];
    let mut required = !all && !args.is_empty();
    while !args.is_empty() {
        let end = top_level_comma(args).unwrap_or(args.len());
        let argument = requires_test(&args[..end]);
        required = if all {
            required || argument
        } else {
            required && argument
        };
        args = args.get(end + 1..).unwrap_or_default();
    }
    required
}

fn test_attribute(tokens: &[Token<'_>]) -> bool {
    starts(tokens, &["[", "test", "]"])
        || (starts(tokens, &["[", "cfg", "("])
            && requires_test(&tokens[3..2 + group_end(&tokens[2..]) - 1]))
}

fn module_candidates(file: &Path, name: &str, override_path: Option<&str>) -> Vec<PathBuf> {
    let parent = file.parent().expect("source folder");
    if let Some(override_path) = override_path {
        // A sibling referenced outside src is already outside the inventory.
        return vec![parent.join(override_path)];
    }
    let stem = file
        .file_stem()
        .and_then(|s| s.to_str())
        .expect("source name");
    let folder = if matches!(stem, "lib" | "main" | "mod") {
        parent.to_path_buf()
    } else {
        parent.join(stem)
    };
    vec![
        folder.join(format!("{name}.rs")),
        folder.join(name).join("mod.rs"),
    ]
}

fn shipped_tokens<'a>(
    tokens: &[Token<'a>],
    file: &Path,
    test_modules: &mut Vec<PathBuf>,
) -> Vec<Token<'a>> {
    let mut shipped = Vec::new();
    let mut blocks = Vec::new();
    let mut rest = tokens;
    while let Some(token) = rest.first() {
        if starts(rest, &["#", "!", "["]) && test_attribute(&rest[2..]) {
            let Some(start) = blocks.pop() else {
                return Vec::new(); // The whole source file is test-only.
            };
            let start_of_block = &tokens[start..];
            let end = start + group_end(start_of_block);
            // The inner attribute precedes the contents of its block. Retain
            // its braces so enclosing expressions still have balanced groups.
            shipped.push(tokens[end - 1]);
            rest = &tokens[end..];
            continue;
        }
        if !starts(rest, &["#", "["]) {
            match token.text {
                "{" => blocks.push(tokens.len() - rest.len()),
                "}" => {
                    blocks.pop();
                }
                _ => {}
            }
            shipped.push(*token);
            rest = &rest[1..];
            continue;
        }
        let mut attributes = rest;
        let mut test_only = false;
        let mut override_path = None;
        while starts(attributes, &["#", "["]) {
            let attribute = &attributes[1..];
            test_only |= test_attribute(attribute);
            if starts(attribute, &["[", "path", "="]) {
                override_path = attribute[3].string;
            }
            attributes = &attribute[group_end(attribute)..];
        }
        if test_only {
            let end = item_end(attributes);
            let item = &attributes[..end];
            if let [.., module, name, semicolon] = item
                && module.text == "mod"
                && semicolon.text == ";"
            {
                test_modules.extend(module_candidates(file, name.text, override_path));
            }
            rest = &attributes[end..];
        } else {
            shipped.extend_from_slice(&rest[..rest.len() - attributes.len()]);
            rest = attributes;
        }
    }
    shipped
}

fn top_level_comma(tokens: &[Token<'_>]) -> Option<usize> {
    let mut index = 0;
    while let Some(token) = tokens.get(index) {
        match token.text {
            "," => return Some(index),
            ")" | "}" | "]" => return None,
            text if open(text) => index += group_end(&tokens[index..]),
            _ => index += 1,
        }
    }
    None
}

fn string_argument(tokens: &[Token<'_>], position: usize) -> bool {
    let mut argument = &tokens[1..];
    for _ in 0..position {
        let Some(comma) = top_level_comma(argument) else {
            return false;
        };
        argument = &argument[comma + 1..];
    }
    if starts(argument, &["&"]) {
        argument = &argument[1..];
    }
    argument.first().is_some_and(|token| token.string.is_some())
}

fn mark(lines: &mut [Counts], tokens: &[Token<'_>], slot: usize) {
    lines[tokens[0].line][slot] = 1;
}

fn count(tokens: &[Token<'_>], line_count: usize) -> Counts {
    let mut lines = vec![[0; COLUMNS.len()]; line_count];
    for (index, token) in tokens.iter().enumerate() {
        let text = token.text;
        let previous = index.checked_sub(1).map(|i| tokens[i].text);
        let next = &tokens[index + 1..];
        let call = starts(next, &["("]);
        let method = previous == Some(".");
        let get = method && call && text == "get";
        let helper = HELPERS.contains(&text);
        let port_name = text.starts_with("py_")
            || text.starts_with("python_")
            || matches!(text, "Gil" | "outside_the_gil" | "NOT_PORTED" | "core_stub")
            || (text == "py" && starts(next, &["::"]));
        let keyed_get = method
            && call
            && matches!(text, "get" | "get_mut" | "get_key_value" | "contains_key")
            && string_argument(next, 0);
        let named_call = call
            && match text {
                "call" => {
                    (method && string_argument(next, 0)) || (!method && string_argument(next, 1))
                }
                "state" | "option" | "option_or" => string_argument(next, usize::from(!method)),
                _ => false,
            };
        let binder =
            method && call && matches!(text, "need" | "opt" | "or") && string_argument(next, 1);
        let flags = [
            text == "Value",
            text == "Map",
            get,
            text == "truthy" && call,
            text == "Py" && starts(next, &["<"]),
            text == "Raised",
            text == "TypeError",
            ERRORS.contains(&text),
            helper,
            port_name,
            keyed_get,
            named_call,
            false,
            binder,
        ];
        for (slot, matched) in flags.into_iter().enumerate() {
            if matched {
                mark(&mut lines, &tokens[index..], slot);
            }
        }
        if let Some(string) = token.string {
            for (offset, line) in string.split('\n').enumerate() {
                for name in line.split(|c| !word(c)) {
                    if ERRORS.contains(&name) {
                        lines[token.line + offset][7] = 1;
                    }
                    if name == "TypeError" {
                        lines[token.line + offset][6] = 1;
                    }
                }
            }
        }
        if text == "match" && (starts(next, &["method", "{"]) || starts(next, &["name", "{"])) {
            let arms = &next[2..group_end(&next[1..])];
            let mut arm = 0;
            while let Some(candidate) = arms.get(arm) {
                if candidate.string.is_some() && starts(&arms[arm + 1..], &["=>"]) {
                    mark(&mut lines, &arms[arm..], 12);
                }
                arm += if open(candidate.text) {
                    group_end(&arms[arm..])
                } else {
                    1
                };
            }
        }
    }
    let mut result = [0; COLUMNS.len()];
    for line in lines {
        for (sum, value) in result.iter_mut().zip(line) {
            *sum += value;
        }
    }
    result
}

fn source_files(folder: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).expect("read source folder") {
        let entry = entry.expect("source entry");
        let kind = entry.file_type().expect("source file type");
        let path = entry.path();
        if kind.is_dir() && entry.file_name() != "tests" && entry.file_name() != "examples" {
            source_files(&path, files);
        } else if kind.is_file() && path.extension().is_some_and(|ext| ext == "rs") {
            files.push(path);
        }
    }
}

fn scan_crate(source: &Path) -> Counts {
    let mut files = Vec::new();
    source_files(source, &mut files);
    let mut counts = Vec::new();
    let mut test_modules = Vec::new();
    for file in files {
        let text =
            fs::read_to_string(&file).unwrap_or_else(|why| panic!("{}: {why}", file.display()));
        let tokens = tokenize(&text);
        let kept = shipped_tokens(&tokens, &file, &mut test_modules);
        counts.push((file, count(&kept, text.lines().count())));
    }
    let excluded: BTreeSet<_> = test_modules
        .into_iter()
        .filter_map(|file| file.canonicalize().ok())
        .collect();
    let mut result = [0; COLUMNS.len()];
    for (file, counts) in counts {
        if !excluded.is_empty() && excluded.contains(&file.canonicalize().expect("source path")) {
            continue;
        }
        for (sum, value) in result.iter_mut().zip(counts) {
            *sum += value;
        }
    }
    result
}

fn scan(standard: &Path) -> (BTreeSet<String>, Rows) {
    let mut workspaces = vec![("standard".to_owned(), standard.to_path_buf())];
    for sibling in
        fs::read_dir(standard.parent().expect("workspace parent")).expect("workspace siblings")
    {
        let sibling = sibling.expect("workspace entry");
        let candidate = sibling.path().join("rust");
        if candidate.join("Cargo.toml").is_file() && candidate.join("crates").is_dir() {
            workspaces.push((
                sibling
                    .file_name()
                    .into_string()
                    .expect("edition folder name"),
                candidate,
            ));
        }
    }
    let mut rows = Rows::new();
    let mut editions = BTreeSet::new();
    for (edition, workspace) in workspaces {
        editions.insert(edition.clone());
        for entry in fs::read_dir(workspace.join("crates")).expect("workspace crates") {
            let entry = entry.expect("crate folder");
            let name = entry.file_name().into_string().expect("crate name");
            if entry.path().join("Cargo.toml").is_file() && !NOT_SHIPPED.contains(&name.as_str()) {
                rows.insert(
                    (edition.clone(), name),
                    scan_crate(&entry.path().join("src")),
                );
            }
        }
    }
    (editions, rows)
}

fn row(edition: &str, name: &str, counts: Counts) -> String {
    let cells: Vec<_> = counts.iter().map(usize::to_string).collect();
    format!("{edition}\t{name}\t{}", cells.join("\t"))
}

fn recorded(line: &str) -> ((String, String), Counts) {
    let mut fields = line.split('\t');
    let edition = fields.next().expect("edition");
    let name = fields.next().expect("crate");
    let counts: Vec<_> = fields
        .map(|cell| cell.parse().expect("integer count"))
        .collect();
    (
        (edition.to_owned(), name.to_owned()),
        counts.try_into().expect("one count per column"),
    )
}

#[test]
fn only_shipped_spelling_and_operands_count() {
    let cases = [
        (
            "identifiers and repeated gets count once per line",
            "fn f(x: Value, y: Map) -> Py<Value> { x.get(\"key\"); y.get(i); truthy(x) }",
            [1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0],
        ),
        (
            "comments and code examples inside strings do not count",
            r##"/* outer /* Raised */ Value */ let x = r#"Py<Value>; .get("inner")"#; // Map"##,
            [0; COLUMNS.len()],
        ),
        (
            "error literals and identifiers count even on the same line",
            "let x = Raised::new(\"TypeError: bad type\"); let y = KeyError; let ignored = TypeErrorCode;",
            [0, 0, 0, 0, 0, 1, 1, 1, 0, 0, 0, 0, 0, 0],
        ),
        (
            "conditional test code is excluded, optional shipped code is included",
            "#[cfg(all(windows, test))]\n#[allow(dead_code)]\nfn check() -> Py<Value> { err(\"TypeError\") }\n\
             #[cfg(any(test, feature = \"probe\"))]\nfn kept() { py::py_strip(\"text\"); }",
            [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0],
        ),
        (
            "an inner test attribute excludes only its own module",
            "mod checks { #![cfg(test)] fn test() -> Value { todo!() } }\nfn live() -> Map { todo!() }",
            [0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        ),
        (
            "literal dispatch through a multiline call and binder arm",
            "call(\n    runtime,\n    \"read\",\n    args,\n);\n\
             match method {\n    \"read\" => c.need(Some(0), \"key\"),\n}",
            [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1],
        ),
    ];
    let source = Path::new("src/lib.rs");
    for (name, text, expected) in cases {
        let kept = shipped_tokens(&tokenize(text), source, &mut Vec::new());
        assert_eq!(count(&kept, text.lines().count()), expected, "{name}");
    }

    let text = "#[path = \"legacy_cases.rs\"]\n#[cfg(test)]\nmod cases;\n";
    let mut modules = Vec::new();
    let kept = shipped_tokens(&tokenize(text), source, &mut modules);
    assert!(kept.is_empty());
    assert_eq!(modules, [PathBuf::from("src").join("legacy_cases.rs")]);
}

#[test]
fn bounded_json_keeps_scalar_kinds_and_refuses_the_first_nested_value() {
    use car_machine::json::{ReadError, Value, from_slice_bounded};

    let text = br#"{"z":0,"a":0.0,"n":null}"#;
    let Value::Object(ref values) = from_slice_bounded(text, 1).expect("one flat object") else {
        panic!("expected an object");
    };
    let keys: Vec<_> = values.keys().map(|key| key.as_str().unwrap()).collect();
    assert_eq!(keys, ["z", "a", "n"]);
    assert!(matches!(values.get("z"), Some(Value::Int(n)) if n.as_i64() == Some(0)));
    assert!(matches!(values.get("a"), Some(Value::Float(n)) if n.to_bits() == 0));
    assert!(matches!(values.get("n"), Some(Value::Null)));
    assert!(values.get("missing").is_none());

    let text = br#"{"z":0,"a":[],"n":invalid}"#;
    let Err(ReadError::Syntax(error)) = from_slice_bounded(text, 1) else {
        panic!("expected a syntax refusal at the nested array");
    };
    // today: the diagnostic column follows the opening bracket.
    assert_eq!(
        error.to_string(),
        "nesting limit exceeded at line 1 column 13"
    );
}

#[test]
fn shipped_python_shapes_match_the_inventory() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let standard = find_workspace(manifest).expect("standard workspace");
    let path = baseline_path(manifest).with_file_name("python_shapes.tsv");
    let baseline = fs::read_to_string(&path).expect("checked-in inventory");
    let header = format!("workspace\tcrate\t{}", COLUMNS.join("\t"));
    let (editions, actual) = scan(&standard);
    println!("{header}");
    for ((edition, name), counts) in &actual {
        println!("{}", row(edition, name, *counts));
    }

    let mut lower = String::new();
    let mut saw_header = false;
    let mut seen = BTreeSet::new();
    let mut blockers = Vec::new();
    let mut decreases = Vec::new();
    for line in baseline.lines() {
        let mut replacement = line.to_owned();
        if line == header {
            saw_header = true;
        } else if !line.is_empty() && !line.starts_with('#') {
            assert!(saw_header, "inventory header must precede the rows");
            let (key, old) = recorded(line);
            assert!(seen.insert(key.clone()), "duplicate inventory row {key:?}");
            let (edition, name) = &key;
            if let Some(&now) = actual.get(&key) {
                for ((column, previous), current) in COLUMNS.iter().zip(old).zip(now) {
                    let difference = format!("{edition}/{name} {column}: {previous} -> {current}");
                    match current.cmp(&previous) {
                        std::cmp::Ordering::Greater => blockers.push(difference),
                        std::cmp::Ordering::Less => decreases.push(difference),
                        std::cmp::Ordering::Equal => {}
                    }
                }
                replacement = row(edition, name, now);
            } else if editions.contains(edition) {
                blockers.push(format!("{edition}/{name}: recorded crate is missing"));
            }
        }
        lower.push_str(&replacement);
        lower.push('\n');
    }
    assert!(saw_header, "missing inventory header");
    for (edition, name) in actual.keys().filter(|key| !seen.contains(*key)) {
        blockers.push(format!("{edition}/{name}: crate has no recorded row"));
    }
    for edition in seen
        .iter()
        .map(|(edition, _)| edition)
        .collect::<BTreeSet<_>>()
    {
        if !editions.contains(edition) {
            println!("{edition}: workspace absent from this checkout");
        }
    }
    assert!(
        blockers.is_empty(),
        "inventory cannot be updated:\n{}",
        blockers.join("\n")
    );
    if !decreases.is_empty() && std::env::var("CAR_LOWER_PYTHON_SHAPES").as_deref() == Ok("1") {
        fs::write(path, lower).expect("lower inventory counts");
    } else {
        assert!(
            decreases.is_empty(),
            "lower the recorded counts:\n{}",
            decreases.join("\n")
        );
    }
}
