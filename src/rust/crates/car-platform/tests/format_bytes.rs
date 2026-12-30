//! The name Settings > Apps shows for a manifest whose name is of any kind, written down from the code of v0.6.30.
#![cfg(windows)]

use car_platform::addremove::display_name;

#[test]
fn a_manifests_name_of_any_kind_is_shown_as_before() {
    let folder = std::env::temp_dir().join(format!("car-platform-bytes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("plugin.json");
    let mut now = Vec::new();
    for name in [
        "null",
        "true",
        "false",
        "0",
        "-1",
        "123456789012345678901234567890",
        "-0.0",
        "1.0",
        "1e16",
        "1e-5",
        "5e-324",
        "1.7976931348623157e308",
        "NaN",
        "-Infinity",
        r#""""#,
        r#"" \u001c\u3000 ""#,
        r#"" \uac00 \u00e9\u001f""#,
        r#""\ud800 ""#,
        r#""a\r\nb""#,
        "[]",
        "{}",
        r#"[null,true,-0.0,"it's","say \"it's\"","\\\t\n\r\u0000\u00ad\u2028\ud800\udb40\udc01",{"k":[1.5]}]"#,
    ] {
        let body = format!("{{\"interface\":\r\n{{\"displayName\":{name}}}}}");
        std::fs::write(&path, &body).unwrap();
        let plain = display_name(&path).unwrap();
        std::fs::write(&path, format!("\u{feff}{body}")).unwrap();
        assert_eq!(display_name(&path).unwrap(), plain, "{name} after a mark");
        let points: String = plain
            .code_points()
            .map(|point| match char::from_u32(point) {
                Some(c) => c.escape_default().to_string(),
                None => format!("<{point:x}>"),
            })
            .collect();
        now.push(format!("{name} | {points}"));
    }
    for bytes in [
        &b""[..],
        b"\xEF\xBB\xBF",
        b"\xff{}",
        b"[]",
        b"{\"interface\":[]}",
    ] {
        std::fs::write(&path, bytes).unwrap();
        now.push(format!(
            "{} | {}",
            bytes.escape_ascii(),
            display_name(&path).unwrap().as_str().unwrap()
        ));
    }
    std::fs::remove_dir_all(&folder).unwrap();
    let now: Vec<String> = now.iter().map(|line| format!("{line};")).collect();
    let then: Vec<&str> = NAMES.lines().collect();
    assert!(now == then, "names:\n{}\n", now.join("\n"));
}

const NAMES: &str = r##"null | None;
true | True;
false | False;
0 | 0;
-1 | -1;
123456789012345678901234567890 | 123456789012345678901234567890;
-0.0 | -0.0;
1.0 | 1.0;
1e16 | 1e+16;
1e-5 | 1e-05;
5e-324 | 5e-324;
1.7976931348623157e308 | 1.7976931348623157e+308;
NaN | nan;
-Infinity | -inf;
"" | Codex Auto Resume;
" \u001c\u3000 " | Codex Auto Resume;
" \uac00 \u00e9\u001f" | \u{ac00} \u{e9};
"\ud800 " | <d800>;
"a\r\nb" | a\r\nb;
[] | [];
{} | {};
[null,true,-0.0,"it's","say \"it's\"","\\\t\n\r\u0000\u00ad\u2028\ud800\udb40\udc01",{"k":[1.5]}] | [None, True, -0.0, \"it\'s\", \'say \"it\\\'s\"\', \'\\\\\\t\\n\\r\\x00\\xad\\u2028\\ud800\\U000e0001\', {\'k\': [1.5]}];
 | Codex Auto Resume;
\xef\xbb\xbf | Codex Auto Resume;
\xff{} | Codex Auto Resume;
[] | Codex Auto Resume;
{\"interface\":[]} | Codex Auto Resume;"##;
