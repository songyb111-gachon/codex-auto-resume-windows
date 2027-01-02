use super::*;
#[path = "actions.rs"]
mod actions;
use crate::plugin::{
    Cli, MARKET, Source as Origin,
    transport::{Call, Transport},
};
use car_platform::spawn::Spawn;
use std::{collections::VecDeque, time::Duration};

struct ResultRow(i32, String, String);
impl Call for ResultRow {
    fn wait(&mut self, limit: Duration) -> Answer<Option<i32>> {
        Ok(if limit == Duration::from_secs(10) {
            Some(1)
        } else {
            (self.0 >= 0).then_some(self.0)
        })
    }
    fn end(&mut self) {
        assert_eq!(self.0, -1);
    }
    fn streams(&mut self) -> Answer<[Vec<u8>; 2]> {
        Ok([self.1.as_bytes().to_vec(), self.2.as_bytes().to_vec()])
    }
}
#[derive(Default)]
struct Scripted {
    answers: VecDeque<ResultRow>,
    calls: Vec<String>,
}
impl Transport for Scripted {
    type Running = ResultRow;
    fn start(&mut self, request: Spawn) -> Answer<ResultRow> {
        let args = request.argv();
        let first = args.iter().position(|arg| arg == "plugin").unwrap();
        self.calls.push(args[first..].join(" "));
        Ok(self.answers.pop_front().expect("unexpected command"))
    }
}
fn schedule(io: &mut Scripted, code: i32, reply: &str) -> String {
    io.answers
        .push_back(ResultRow(code, reply.into(), String::new()));
    format!("@{{Code={code};Out='{reply}';Err='';TimedOut=({code} -eq -1)}}")
}

const FAKE: &str = r#"
$PluginName='demo'
$MarketplaceName='codex-auto-resume-windows'
$CodexListSeconds=300
function Invoke-Codex($Exe,$Arguments){
    $script:calls+=($Arguments -join ' ')
    if($script:i -ge $answers.Count){throw 'unexpected command'}
    $row=$answers[$script:i]
    $script:i++
    return $row
}
"#;

#[test]
fn ownership_matches_the_script_lists() {
    let tmp = Scratch::new();
    let item =
        r#"{"name":"demo","marketplaceName":"codex-auto-resume-windows","source":{"path":"C:/a"}}"#;
    let mut body = String::from(FAKE);
    let mut expected = Vec::new();
    for (market, code, json) in [
        (false, 0, ""),
        (false, 1, "{}"),
        (false, -1, ""),
        (false, 0, "bad"),
        (false, 0, r#"{"installed":{}}"#),
        (false, 0, r#"{"installed":[null]}"#),
        (false, 0, r#"{"installed":[{"name":" "}]}"#),
        (false, 0, r#"{"installed":[{"name":"demo"}]}"#),
        (
            false,
            0,
            r#"{"installed":[{"name":"demo","marketplaceName":"other"}]}"#,
        ),
        (false, 0, r#"{"installed":[{"name":"other"}]}"#),
        (false, 0, r#"{"installed":[ITEM]}"#),
        (false, 2, r#"{"installed":[ITEM]}"#),
        (false, 0, r#"{"installed":[ITEM,ITEM]}"#),
        (false, 0, r#"{"installed":[ITEM,{}]}"#),
        (false, 0, r#"{"installed":[RELATIVE]}"#),
        (false, 0, r#"{"installed":[UNC]}"#),
        (false, 0, r#"{"INSTALLED":[UPPER]}"#),
        (false, 0, r#"{"installed":[]}"#),
        (false, 0, r#"{"installed":[],"v":0,"V":1}"#),
        (
            false,
            0,
            r#"{"installed":[{"name":"other","meta":[{"v":0,"V":1}]}]}"#,
        ),
        (true, 0, r#"{"marketplaces":[]}"#),
        (true, 0, r#"{"marketplaces":0}"#),
        (true, 0, r#"{"marketplaces":[{}]}"#),
        (true, 0, r#"{"marketplaces":[{"name":"other"}]}"#),
        (
            true,
            0,
            r#"{"marketplaces":[{"name":"MARKET","root":"  "}]}"#,
        ),
        (
            true,
            0,
            r#"{"marketplaces":[{"name":"MARKET","root":"C:/a"},{}]}"#,
        ),
        (
            true,
            0,
            r#"{"marketplaces":[{"name":"MARKET","root":"elsewhere"}]}"#,
        ),
        (true, -1, ""),
        (true, 2, ""),
        (false, 0, r#"{"installed":[ITEM],"INSTALLED":[]}"#),
        (
            false,
            0,
            r#"{"installed":[{"name":"other","Name":"demo"}]}"#,
        ),
        (
            false,
            0,
            r#"{"installed":[{"name":"demo","marketplaceName":"MARKET","source":{"path":"C:/a","Path":"C:/b"}}]}"#,
        ),
        (
            true,
            0,
            r#"{"marketplaces":[{"name":"MARKET","root":"C:/a","Root":"C:/b"}]}"#,
        ),
    ] {
        let json = json
            .replace("ITEM", item)
            .replace("RELATIVE", &item.replace("C:/a", "C:a"))
            .replace("UNC", &item.replace("C:/a", "//pc/share/a"))
            .replace("MARKET", MARKET)
            .replace("UPPER", &item.to_uppercase());
        let mut io = Scripted::default();
        let mut rows = vec![schedule(&mut io, code, &json)];
        if !market && code == 2 {
            rows.push(schedule(&mut io, 0, &json));
        }
        let query = if market {
            "Get-MarketplaceRoot fixture $MarketplaceName"
        } else {
            "Get-InstalledPluginSource fixture $PluginName $MarketplaceName"
        };
        body += &format!(
            r#"
$script:i=0
$script:calls=@()
$answers=@({})
$script:CodexTimedOut=$false
$result={query}
if ($script:CodexTimedOut) {{$result='late'}}
elseif ($null -eq $result) {{$result='unknown'}}
elseif ($result -eq '') {{$result='absent'}}
($script:calls -join ';')+'|'+$result
"#,
            rows.join(",")
        );
        let cli = Cli::fixture();
        let source = if market {
            cli.marketplace(&mut io)
        } else {
            cli.plugin_source(&mut io, "demo")
        }
        .unwrap();
        let got = match source {
            Origin::Late => "late".into(),
            Origin::Unavailable => "unknown".into(),
            Origin::Absent => "absent".into(),
            Origin::Found(path) => path,
        };
        expected.push(format!("{}|{got}", io.calls.join(";")));
    }
    let reply = tmp.script(&body);
    assert_eq!(expected, reply.lines().collect::<Vec<_>>());
}
