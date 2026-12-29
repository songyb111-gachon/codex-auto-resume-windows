//! The comparison harness logs the original request without executing it.
use car_platform::wmi::Answer;

pub const WMI_SCRIPT: &str = "\n$cmd = $env:CODEX_AUTO_RESUME_ARG_HEARTBEAT_CMD\n$startup = New-CimInstance -Namespace root/cimv2 -ClassName Win32_ProcessStartup -ClientOnly -Property @{ ShowWindow = [uint16]0 }\n$r = Invoke-CimMethod -Namespace root/cimv2 -ClassName Win32_Process -MethodName Create -Arguments @{ CommandLine = $cmd; ProcessStartupInformation = $startup }\nif ($null -eq $r -or $r.ReturnValue -ne 0) { exit 3 }\nexit 0\n";

pub fn reply(exit: i64) -> Answer {
    if exit == 0 {
        Answer::Started(1)
    } else {
        Answer::Refused(3)
    }
}
