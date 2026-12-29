use super::*;
use crate::outcome::{Failure, Outcome, Stage};
use crate::output::{Location, Name};
use crate::request::{Answers, Archive, Asked, Claim, Edition, ObservedHome, Origin, Request};

// Extract just the decisions. No invocation of the payload, no discovery,
// and no sign-in, registry or process query in the PowerShell child.
fn decisions(first: &str, last: &str) -> String {
    let body = &SCRIPT[SCRIPT.find(first).unwrap()..];
    let block = &body[..body.find(last).unwrap()];
    assert!(!block.contains("& $PayloadCore"));
    block.replace("exit ", "return ")
}

#[test]
fn edition_refusal_follows_the_environment_and_precedes_installation() {
    let tmp = Scratch::new();
    tmp.put("core", "stand-in");
    let environment = decisions(
        "$script:SetupClaim = Get-SetupClaim",
        "$ErrorActionPreference = 'Continue'",
    );
    let owner = decisions(
        "$OwnedHome = Resolve-Canonical (@($claim)[1])",
        "$firstHere =",
    );
    let edition = decisions(
        "$EDITION_CHANGE_REFUSED = 14",
        "$candidates = Get-OwnedWatcherProcess",
    );
    let script = tmp.script(&format!(
        r#"
function Fail {{ $script:reason=$args[0] }}
function Ok {{}}
function Write-Host {{}}
function Get-SetupClaim {{ $script:spent=$true }}
function Get-CodexCli {{ if ($case -ne 'desktop') {{ 'stub' }} }}
function Invoke-Codex {{ @{{ Code=[int]($case -eq 'support') }} }}
function Write-StartRefusal {{}}
function Get-MissingWatcherFile {{ if ($case -eq 'watcher') {{ 'file' }} }}
function Write-MissingWatcherFile {{}}
function Write-RootNotResolved {{ $script:reason='ownership' }}
function Test-PathInside {{ $case -ne 'ownership' }}
function Get-Edition {{ 'advanced' }}
function Get-EditionStatement {{}}
function Get-AppVersion {{ '1' }}
function Check {{
    $AppDir=$PSScriptRoot
    $Payload=$PSScriptRoot
    $PayloadCore=Join-Path $Payload $(if ($case -eq 'core') {{'absent'}} else {{'core'}})
    $claim=@('owned',$AppDir)
    $upgrade=$true
    $edition='standard'
    $Core=$PayloadCore
    $AllowEditionChange=$case -eq 'permitted'
    {environment}
    {owner}
    {edition}
    return 0
}}
foreach ($case in 'desktop','support','core','watcher','ownership','edition','permitted'){{
    $script:spent=$false
    $script:reason=''
    $code=Check
    if (-not $script:spent) {{ throw 'claim skipped' }}
    "$code|$script:reason"
}}
"#
    ));
    let home = ObservedHome {
        edition: Some(Edition::Advanced),
        ..Default::default()
    };
    let mut lines = script.lines();
    for (case, failure) in [
        ("desktop", Some(Failure::MissingCodex)),
        ("support", Some(Failure::Unsupported)),
        ("core", Some(Failure::MissingCore(Stage::Existing))),
        (
            "watcher",
            Some(Failure::MissingWatcher(
                Location("file"),
                Name("file"),
                Stage::Existing,
            )),
        ),
        ("ownership", Some(Failure::Unresolved { removal: false })),
        ("edition", None),
        ("permitted", None),
    ] {
        let (code, reason) = lines.next().unwrap().split_once('|').unwrap();
        let args: &[&str] = if case == "permitted" {
            &["-AllowEditionChange"]
        } else {
            &[]
        };
        let parsed = Request::parse(
            Origin::Script {
                expected: None,
                updating: false,
                confirmation: None,
            },
            args,
            Archive {
                edition: Edition::Standard,
                version: "2",
            },
            &home,
            Answers {
                claim: Claim::from_reply(
                    &format!("answers: home, core, token\nhome\ncore\n{TOKEN}"),
                    TOKEN,
                    |_, _| true,
                ),
                ..Default::default()
            },
        );
        let mut checked = false;
        let result = parsed.map_err(Outcome::Refused).and_then(|bound| {
            bound.after_checks(|claim| {
                assert_eq!(claim.take().unwrap().consume(), TOKEN.as_bytes());
                checked = true;
                failure.map_or(Ok(()), Err)
            })
        });
        assert!(checked);
        let actual = match result {
            Err(outcome) => {
                if case != "ownership" {
                    assert!(
                        outcome
                            .last()
                            .iter()
                            .any(|line| line.line().text.contains(reason)),
                        "{case}: {reason} {outcome:?}"
                    );
                }
                outcome.code()
            }
            Ok(Asked::Transaction(_)) => 0,
            Ok(Asked::AnswersOnly) => panic!(),
        };
        assert_eq!(actual, code.parse::<i32>().unwrap(), "{case}");
    }
    assert!(lines.next().is_none());
}
