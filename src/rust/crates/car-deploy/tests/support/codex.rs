#[path = "sources.rs"]
mod sources;
#[path = "transport.rs"]
mod transport;
use super::*;
use crate::plugin::{Check, Core, Discovery, Engines};
use car_platform::deployment::codex::newest_under;
use car_platform::kernel::{ORIGIN_STORE, PackageRecord};
use std::cell::Cell;

struct Source<'a> {
    tmp: &'a Scratch,
    mode: &'a str,
    verified: Cell<Option<Core>>,
    packages: Cell<u8>,
}
impl Engines for Source<'_> {
    fn local(&self) -> Option<String> {
        if self.mode == "local" {
            newest_under(&self.tmp.path(r"OpenAI\Codex\bin"))
        } else {
            None
        }
    }
    fn packages(&self, family: &str) -> Option<Vec<PackageRecord>> {
        self.packages.set(self.packages.get() + 1);
        assert_eq!(family, "OpenAI.Codex_2p2nqsd0c76g0");
        if self.mode == "unreadable" {
            return None;
        }
        let record = || PackageRecord {
            full_name: "OpenAI.Codex_26.1200.1.0_x64__2p2nqsd0c76g0".into(),
            root: self.tmp.path("pkg").to_str().unwrap().into(),
            origin: if self.mode == "development" {
                1
            } else {
                ORIGIN_STORE
            },
        };
        Some(if self.mode == "two" {
            vec![record(), record()]
        } else {
            vec![record()]
        })
    }
    fn healthy(&self, _: &str) -> bool {
        self.mode != "broken"
    }
    fn present(&self, path: &Path) -> bool {
        self.mode != "absent" && path.is_file()
    }
    fn trusted(&self, core: Core, path: &Path) -> Answer<i32> {
        assert_eq!(path, self.tmp.path(r"pkg\app\resources\codex.exe"));
        self.verified.set(Some(core));
        Ok(i32::from(self.mode == "refused"))
    }
}

#[test]
fn trusted_engine_matches_script_discovery() {
    let tmp = Scratch::new();
    tmp.put(r"pkg\app\resources\codex.exe", "inert");
    let body = &SCRIPT[SCRIPT.find("function Get-CodexCli {").unwrap()..];
    let body = body[..body.find("\n}").unwrap() + 2].replace(
        "& $RuntimeCore 'engine-trusted' $engine 2>$null",
        "Verify $RuntimeCore",
    );
    assert!(!body.contains("& $RuntimeCore"));
    let script=tmp.script(&format!(r#"
{body}
function Get-AppxPackage {{
    $script:count++
    if($case -eq 'unreadable'){{throw 'denied'}}
    $one=[pscustomobject]@{{PackageFamilyName='OpenAI.Codex_2p2nqsd0c76g0';Status=$(if($case -eq 'broken'){{'Bad'}}else{{'Ok'}});
        SignatureKind='Store';IsDevelopmentMode=($case -eq 'development');InstallLocation=(Join-Path $PSScriptRoot 'pkg')}}
    $one
    if ($case -eq 'two') {{$one}}
}}
function Verify($path) {{
    $script:checked=[IO.Path]::GetFileName($path)
    $global:LASTEXITCODE=[int]($case -eq 'refused')
}}
foreach ($case in 'store','unreadable','two','broken','development','refused','claim','after','remove','absent','local') {{
    $script:checked=''
    $script:count=0
    $script:EngineUnproven=$false
    $script:SetupClaim=$case -in 'claim','after'
    $Uninstall=$case -eq 'remove'
    $PayloadCore=Join-Path $PSScriptRoot archive
    $verifier=Join-Path $PSScriptRoot verifier
    $core=Join-Path $PSScriptRoot installed
    foreach($file in $PayloadCore,$verifier,$core){{[IO.File]::WriteAllText($file,'inert')}}
    if($case -eq 'absent'){{[IO.File]::Delete((Join-Path $PSScriptRoot 'pkg\app\resources\codex.exe'))}}
    if($case -eq 'local'){{
        foreach($name in 'a','z','hidden'){{
            $dir=Join-Path $PSScriptRoot ('OpenAI\Codex\bin\'+$name)
            [void][IO.Directory]::CreateDirectory($dir)
            $path=Join-Path $dir 'codex.exe'
            [IO.File]::WriteAllText($path,'inert')
            if($name -eq 'hidden'){{
                [IO.File]::SetAttributes($dir,[IO.FileAttributes]::Hidden)
                [IO.File]::SetLastWriteTimeUtc($path,[datetime]'2030-01-01')
            }}
            if($name -eq 'a'){{[IO.File]::SetLastWriteTimeUtc($path,[datetime]'2020-01-01')}}
        }}
    }}
    $found=if ($case -eq 'after'){{Get-CodexCli -RuntimeCore $core}}else{{Get-CodexCli}}
    $result=if($null -eq $found){{'missing'}}elseif($EngineUnproven){{'deferred'}}else{{$found}}
    "$result|$count|$checked"
}}
"#));
    tmp.put(r"pkg\app\resources\codex.exe", "inert");
    let mut lines = script.lines();
    for mode in [
        "store",
        "unreadable",
        "two",
        "broken",
        "development",
        "refused",
        "claim",
        "after",
        "remove",
        "absent",
        "local",
    ] {
        let source = Source {
            tmp: &tmp,
            mode,
            verified: Cell::default(),
            packages: Cell::default(),
        };
        let check = match mode {
            "claim" => Check::Claimed,
            "after" => Check::Now(Core::Installed),
            "remove" => Check::Now(Core::Verifier),
            _ => Check::Now(Core::Archive),
        };
        let result = match Discovery::find(&source, check) {
            Discovery::Missing => {
                assert_ne!(mode, "unreadable");
                "missing".into()
            }
            Discovery::Unavailable(reason) => {
                assert_eq!(mode, "unreadable");
                assert_eq!(reason, Unreadable::Denied);
                "missing".into()
            }
            Discovery::Deferred => "deferred".into(),
            Discovery::Ready(cli) => cli.image().to_owned(),
        };
        let proof = match source.verified.get() {
            None => "",
            Some(Core::Verifier) => "verifier",
            Some(Core::Installed) => "installed",
            Some(Core::Archive) => "archive",
        };
        assert_eq!(
            format!("{result}|{}|{proof}", source.packages.get()),
            lines.next().unwrap(),
            "{mode}"
        );
    }
    assert!(lines.next().is_none());
}
