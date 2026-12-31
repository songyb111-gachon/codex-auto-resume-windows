use super::*;
use std::io;

#[test]
fn plain_log_lines_and_valid_fields_need_no_intermediate_copy() {
    let redact = Redactor {
        key: vec![0; 16],
        user: Some("ExampleUser".into()),
    };
    let mut log_bytes = 0;
    let mut field_bytes = 0;
    for n in 0..LOG_LINES {
        let original = format!("line {n:03} checked without a change");
        let line = original.clone();
        let start = line.as_ptr();
        let shown = redact.report_line(line);
        assert_eq!(shown, original);
        if shown.as_ptr() != start {
            log_bytes += shown.len();
        }
        let field = Str::from(original);
        let read = super::redact::plug_text(&field);
        assert_eq!(read.as_bytes(), field.as_bytes());
        if read.as_ptr() != field.as_bytes().as_ptr() {
            field_bytes += read.len();
        }
    }
    eprintln!("extra bytes copied: logs {log_bytes}, fields {field_bytes}");
    assert_eq!((log_bytes, field_bytes), (0, 0));
}

#[test]
fn odd_text_still_uses_lossy_decoding_before_redaction() {
    let mut units = vec![0xd800];
    units.extend(" a@b.c a@b.co".encode_utf16());
    let odd = Str::from_wide(&units);
    let redact = Redactor {
        key: vec![0; 16],
        user: None,
    };
    let expected = redact.report_text(&String::from_utf8_lossy(odd.as_bytes()));
    assert!(expected.contains("<email>"));
    assert!(expected.contains("a@b.c "));
    assert!(expected.contains('\u{fffd}'));
    let fields = Value::Object(Map::from([(odd.clone(), Value::Str(odd))]));
    assert_eq!(
        redact.redacted(&fields),
        Value::Object(Map::from([(Str::new(&expected), Value::from(expected))]))
    );
}

#[test]
fn a_unique_key_keeps_its_storage_and_numbered_collisions_are_skipped() {
    let mut taken = std::collections::HashMap::new();
    let mut out = Map::new();
    let original = "a field name longer than inline storage";
    let key = original.to_owned();
    let start = key.as_ptr();
    let key = super::redact::distinct_key(key, |k| out.contains_key(k), &mut taken);
    assert_eq!(key, original);
    out.insert(Str::new(original), Value::Null);
    out.insert(Str::from(format!("{original} (2)")), Value::Null);
    for i in 3..=4 {
        let next =
            super::redact::distinct_key(original.to_owned(), |k| out.contains_key(k), &mut taken);
        assert_eq!(next, format!("{original} ({i})"));
        out.insert(Str::from(next), Value::Null);
    }
    assert_eq!(start, key.as_ptr());
}

#[derive(Default)]
struct Output {
    bytes: Vec<u8>,
    largest: usize,
}

impl Write for Output {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.largest = self.largest.max(data.len());
        self.bytes.extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn translated_lines_have_bounded_writes() {
    let text = "한글\r\n\nlast\n".repeat(65536) + "end";
    let mut output = Output::default();
    write_crlf(&mut output, &text).unwrap();
    assert_eq!(output.bytes, text.replace('\n', "\r\n").as_bytes());
    eprintln!(
        "{} bytes, largest write {}",
        output.bytes.len(),
        output.largest
    );
    assert!(output.largest <= 8192);
}

#[test]
fn failure_writing_even_the_last_bytes_is_reported() {
    assert!(write_crlf(&mut &mut [0; 3][..], "a\nb").is_err());
}

#[test]
fn tails_are_redacted_and_kept_in_report_order() {
    let root = std::env::temp_dir().join(format!("car-bundle-tails-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let redact = Redactor {
        key: vec![0; 16],
        user: Some("ExampleUser".into()),
    };
    let mut expected = Map::new();
    for (i, name) in LOGS.iter().enumerate() {
        let line = format!("{i} ExampleUser example@example.com\r\n");
        std::fs::write(root.join(name), line.repeat(301)).unwrap();
        put(
            &mut expected,
            name,
            Value::Array(vec![Value::from(format!("{i} <user> <email>")); 300]),
        );
    }
    let logs = Control::logs_from(&root, &redact);
    for name in LOGS {
        std::fs::remove_file(root.join(name)).unwrap();
    }
    std::fs::remove_dir(root).unwrap();
    let encode = |v: &Value| to_string(v, &Options::new()).unwrap();
    assert_eq!(encode(&logs), encode(&Value::Object(expected)));
}
