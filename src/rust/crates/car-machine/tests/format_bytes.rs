//! The exact answers of the number, text, BLOB and file formats, written down from the code of v0.6.30: what a stored file,
//! an identifier or a sentence holds must not move when the routines behind it do. `number_text.rs` holds the readers'
//! edges against the reference interpreter; this table holds the writers and the readers together.

use car_machine::blob::{blob, blob_bytes};
use car_machine::chars::{decimal_value, is_alpha, is_digit, is_space, split, strip};
use car_machine::compat::loads;
use car_machine::files;
use car_machine::lax::FaultKind;
use car_machine::scalar::{
    float_hex, float_text, number_from_text, number_of, parse_int, scalar_text,
};

fn hold(title: &str, now: &[String], then: &str) {
    let now: Vec<String> = now.iter().map(|line| format!("{line};")).collect();
    let then: Vec<&str> = then.lines().collect();
    assert!(now == then, "{title}:\n{}\n", now.join("\n"));
}

#[test]
fn a_text_is_read_as_before() {
    let whole = |text: &str, base| {
        parse_int(text, base).map_or("-".to_owned(), |each| {
            let sign = if each.negative { "-" } else { "+" };
            each.magnitude
                .map_or(format!("{sign}big"), |n| format!("{sign}{n}"))
        })
    };
    let real = |text: &str| match number_from_text(text) {
        Ok(x) => float_hex(x),
        Err(why) => why.class().to_owned(),
    };
    let huge = "9".repeat(40);
    let now: Vec<String> = [
        "",
        " ",
        "0",
        "-0",
        "-0.0",
        " 12\r\n",
        "\u{feff}1",
        "1e308",
        "1e309",
        "-1e999",
        "5e-324",
        "1e-400",
        "0.1",
        "1_000.5",
        "1__0",
        "nan",
        "-NaN",
        "Infinity",
        "-inf",
        "0x1F",
        "ff",
        "\u{661}\u{662}.\u{665}",
        "\u{ff17}",
        "\u{1c}3\u{1f}",
        "\u{3000}3\u{a0}",
        "\u{b2}",
        "\u{ac00} \u{e9}",
        "a\r\nb\rc\n",
        "1e",
        ".",
        "+.5",
        &huge,
    ]
    .iter()
    .map(|text| {
        format!(
            "{} | {} | {} | {} | {} | {}",
            text.escape_unicode_short(),
            strip(text).escape_unicode_short(),
            split(text).count(),
            whole(text, 10),
            whole(text, 16),
            real(text)
        )
    })
    .collect();
    hold("texts", &now, TEXTS);
}

trait Shown {
    fn escape_unicode_short(&self) -> String;
}

impl Shown for str {
    fn escape_unicode_short(&self) -> String {
        format!("<{}>", self.escape_default())
    }
}

#[test]
fn a_value_is_written_as_before() {
    let now: Vec<String> = [
        "null",
        "true",
        "false",
        "0",
        "-1",
        "123456789012345678901234567890",
        "0.0",
        "-0.0",
        "1.0",
        "0.1",
        "1e16",
        "1e15",
        "123456789012345680.0",
        "1e-4",
        "1e-5",
        "1.7976931348623157e308",
        "5e-324",
        "NaN",
        "Infinity",
        "-Infinity",
        r#""""#,
        r#"" 7 ""#,
        r#""x""#,
        r#""\u00e9\uac00""#,
        r#""\ud800""#,
        r#""a\r\nb""#,
        "[]",
        "[1]",
        "{}",
        r#"{"a":1}"#,
    ]
    .iter()
    .map(|text| {
        let value = loads(text).unwrap();
        let number = match number_of(&value) {
            Ok(x) => format!("{} {}", float_text(x), float_hex(x)),
            Err(why) => why.class().to_owned(),
        };
        format!(
            "{text} | {} | {number}",
            scalar_text(&value).escape_unicode_short()
        )
    })
    .collect();
    hold("values", &now, VALUES);
    let past = loads(&"9".repeat(400)).unwrap();
    assert_eq!(number_of(&past), Err(FaultKind::NumberOverflow));
}

#[test]
fn a_character_has_the_class_it_had() {
    // Every code point, as four counts and a checksum over the places.
    let mut sums = [(0u32, 0u64); 4];
    for c in (0..=0x10FFFF).filter_map(char::from_u32) {
        for (sum, held) in sums.iter_mut().zip([
            is_space(c),
            is_digit(c),
            is_alpha(c.encode_utf8(&mut [0; 4])),
            decimal_value(c).is_some_and(|value| value % 2 == 1),
        ]) {
            if held {
                sum.0 += 1;
                sum.1 = sum.1.wrapping_mul(31).wrapping_add(u64::from(u32::from(c)));
            }
        }
    }
    hold("classes", &[format!("{sums:?}")], CLASSES);
    assert!(!is_alpha(""));
}

#[test]
fn a_blob_is_carried_as_before() {
    let cell = blob(&[0, 0x0a, 0xff]);
    let wire = car_machine::json::to_string(&cell, &car_machine::json::Options::new()).unwrap();
    assert_eq!(wire, r#"{"\u0000bytes": "000aff"}"#);
    assert_eq!(blob_bytes(&cell), Some(vec![0, 0x0a, 0xff]));
    assert_eq!(blob_bytes(&blob(&[])), Some(vec![]));
}

/// The class word a refusal of Windows is reported with, for every code one can have.
#[cfg(windows)]
#[test]
fn a_refused_file_call_has_the_word_it_had() {
    let mut now: Vec<String> = Vec::new();
    for code in 0..=1300 {
        let word = files::FileFault::of(&std::io::Error::from_raw_os_error(code)).class();
        if word != "OSError" {
            now.push(format!("{code} {word}"));
        }
    }
    for kind in [
        std::io::ErrorKind::NotFound,
        std::io::ErrorKind::PermissionDenied,
        std::io::ErrorKind::AlreadyExists,
        std::io::ErrorKind::BrokenPipe,
        std::io::ErrorKind::InvalidData,
    ] {
        now.push(format!(
            "{kind:?} {}",
            files::FileFault::of(&kind.into()).class()
        ));
    }
    hold("refusals", &now, REFUSALS);
}

#[test]
fn a_file_keeps_its_bytes() {
    let folder = std::env::temp_dir().join(format!("car-machine-bytes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("held");
    for bytes in [
        &b""[..],
        b"\xEF\xBB\xBF",
        b"\xEF\xBB\xBF{}\r\n",
        b"a\nb\r\nc\rd",
        "\u{ac00}\u{e9}\u{1f600}\n".as_bytes(),
        b"\xED\xA0\x80\xFF\x00",
    ] {
        files::write(&path, bytes).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert_eq!(files::read(&path).unwrap(), bytes);
    }
    files::mark(&folder).unwrap();
    assert_eq!(
        std::fs::read(folder.join(files::OWNER_MARKER)).unwrap(),
        b"Created by codex-auto-resume. Deleting this file makes `uninstall` skip this directory.\r\n"
    );
    std::fs::remove_dir_all(&folder).unwrap();
}

const TEXTS: &str = r##"<> | <> | 0 | - | - | ValueError;
< > | <> | 0 | - | - | ValueError;
<0> | <0> | 1 | +0 | +0 | 0x0.0p+0;
<-0> | <-0> | 1 | -0 | -0 | -0x0.0p+0;
<-0.0> | <-0.0> | 1 | - | - | -0x0.0p+0;
< 12\r\n> | <12> | 1 | +12 | +18 | 0x1.8000000000000p+3;
<\u{feff}1> | <\u{feff}1> | 1 | - | - | ValueError;
<1e308> | <1e308> | 1 | - | +123656 | 0x1.1ccf385ebc8a0p+1023;
<1e309> | <1e309> | 1 | - | +123657 | inf;
<-1e999> | <-1e999> | 1 | - | -125337 | -inf;
<5e-324> | <5e-324> | 1 | - | - | 0x0.0000000000001p-1022;
<1e-400> | <1e-400> | 1 | - | - | 0x0.0p+0;
<0.1> | <0.1> | 1 | - | - | 0x1.999999999999ap-4;
<1_000.5> | <1_000.5> | 1 | - | - | 0x1.f440000000000p+9;
<1__0> | <1__0> | 1 | - | - | ValueError;
<nan> | <nan> | 1 | - | - | nan;
<-NaN> | <-NaN> | 1 | - | - | nan;
<Infinity> | <Infinity> | 1 | - | - | inf;
<-inf> | <-inf> | 1 | - | - | -inf;
<0x1F> | <0x1F> | 1 | - | +31 | ValueError;
<ff> | <ff> | 1 | - | +255 | ValueError;
<\u{661}\u{662}.\u{665}> | <\u{661}\u{662}.\u{665}> | 1 | - | - | 0x1.9000000000000p+3;
<\u{ff17}> | <\u{ff17}> | 1 | +7 | +7 | 0x1.c000000000000p+2;
<\u{1c}3\u{1f}> | <3> | 1 | - | - | ValueError;
<\u{3000}3\u{a0}> | <3> | 1 | +3 | +3 | 0x1.8000000000000p+1;
<\u{b2}> | <\u{b2}> | 1 | - | - | ValueError;
<\u{ac00} \u{e9}> | <\u{ac00} \u{e9}> | 2 | - | - | ValueError;
<a\r\nb\rc\n> | <a\r\nb\rc> | 3 | - | - | ValueError;
<1e> | <1e> | 1 | - | +30 | ValueError;
<.> | <.> | 1 | - | - | ValueError;
<+.5> | <+.5> | 1 | - | - | 0x1.0000000000000p-1;
<9999999999999999999999999999999999999999> | <9999999999999999999999999999999999999999> | 1 | +big | +big | 0x1.d6329f1c35ca5p+132;"##;
const VALUES: &str = r##"null | <None> | TypeError;
true | <True> | 1.0 0x1.0000000000000p+0;
false | <False> | 0.0 0x0.0p+0;
0 | <0> | 0.0 0x0.0p+0;
-1 | <-1> | -1.0 -0x1.0000000000000p+0;
123456789012345678901234567890 | <123456789012345678901234567890> | 1.2345678901234568e+29 0x1.8ee90ff6c373ep+96;
0.0 | <0.0> | 0.0 0x0.0p+0;
-0.0 | <-0.0> | -0.0 -0x0.0p+0;
1.0 | <1.0> | 1.0 0x1.0000000000000p+0;
0.1 | <0.1> | 0.1 0x1.999999999999ap-4;
1e16 | <1e+16> | 1e+16 0x1.1c37937e08000p+53;
1e15 | <1000000000000000.0> | 1000000000000000.0 0x1.c6bf526340000p+49;
123456789012345680.0 | <1.2345678901234568e+17> | 1.2345678901234568e+17 0x1.b69b4ba630f35p+56;
1e-4 | <0.0001> | 0.0001 0x1.a36e2eb1c432dp-14;
1e-5 | <1e-05> | 1e-05 0x1.4f8b588e368f1p-17;
1.7976931348623157e308 | <1.7976931348623157e+308> | 1.7976931348623157e+308 0x1.fffffffffffffp+1023;
5e-324 | <5e-324> | 5e-324 0x0.0000000000001p-1022;
NaN | <nan> | nan nan;
Infinity | <inf> | inf inf;
-Infinity | <-inf> | -inf -inf;
"" | <> | ValueError;
" 7 " | < 7 > | 7.0 0x1.c000000000000p+2;
"x" | <x> | ValueError;
"\u00e9\uac00" | <\u{e9}\u{ac00}> | ValueError;
"\ud800" | <\u{fffd}\u{fffd}\u{fffd}> | ValueError;
"a\r\nb" | <a\r\nb> | ValueError;
[] | <> | TypeError;
[1] | <> | TypeError;
{} | <> | TypeError;
{"a":1} | <> | TypeError;"##;
const CLASSES: &str = r##"[(29, 4481974937377263580), (760, 17444658978351357660), (141028, 1144608545954243050), (380, 12920618269756363507)];"##;
const REFUSALS: &str = r##"2 FileNotFoundError;
3 FileNotFoundError;
5 PermissionError;
15 FileNotFoundError;
16 PermissionError;
18 FileNotFoundError;
19 PermissionError;
20 PermissionError;
21 PermissionError;
22 PermissionError;
23 PermissionError;
24 PermissionError;
25 PermissionError;
26 PermissionError;
27 PermissionError;
28 PermissionError;
29 PermissionError;
30 PermissionError;
31 PermissionError;
32 PermissionError;
33 PermissionError;
34 PermissionError;
36 PermissionError;
53 FileNotFoundError;
65 PermissionError;
67 FileNotFoundError;
80 FileExistsError;
82 PermissionError;
83 PermissionError;
108 PermissionError;
109 BrokenPipeError;
132 PermissionError;
158 PermissionError;
161 FileNotFoundError;
167 PermissionError;
183 FileExistsError;
206 FileNotFoundError;
232 BrokenPipeError;
267 NotADirectoryError;
NotFound FileNotFoundError;
PermissionDenied PermissionError;
AlreadyExists FileExistsError;
BrokenPipe OSError;
InvalidData OSError;"##;
