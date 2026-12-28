//! The frozen Python comparisons ask for the old script and command line. Reconstruct them
//! only for the recorder, from the exact request passed to the native sink.
use car_platform::pwsh;
use car_platform::spawn::{Spawn, Starter, Stream};
use car_surface::seam::ToastSink;
use std::time::Duration;

/// `_SCRIPT`: the constant the toast's values travel beside.
pub const SCRIPT: &str = "
$ErrorActionPreference = 'Stop'
[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType=WindowsRuntime] | Out-Null
[Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom, ContentType=WindowsRuntime] | Out-Null
$doc = New-Object Windows.Data.Xml.Dom.XmlDocument
$doc.LoadXml($env:CODEX_AUTO_RESUME_ARG_XML)
$toast = New-Object Windows.UI.Notifications.ToastNotification $doc
if ($env:CODEX_AUTO_RESUME_ARG_SILENT -eq '1') { $toast.SuppressPopup = $true }
[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($env:CODEX_AUTO_RESUME_ARG_AUMID).Show($toast)
";

pub fn values<'a>(xml: &'a str, id: &'a str, quiet: bool) -> Vec<(&'static str, &'a str)> {
    let mut values = vec![("XML", xml), ("AUMID", id)];
    if quiet {
        values.push(("SILENT", "1"));
    }
    values
}

fn command(xml: &str, id: &str, quiet: bool) -> Option<Spawn> {
    let shell = pwsh::executable()?;
    let args: Vec<_> = values(xml, id, quiet)
        .into_iter()
        .map(|(k, v)| (k, Some(v)))
        .collect();
    Some(
        Spawn::new(pwsh::script_argv(&shell.to_string_lossy(), SCRIPT))
            .with_env(pwsh::environment(&args).ok()?)
            .with_streams(Stream::Null, Stream::Null, Stream::Null),
    )
}

/// PowerShell present (the real `pwsh::executable`) or not.
pub(super) struct Shell<'a> {
    pub(super) inner: &'a super::surface::Recorder,
    pub(super) available: bool,
}

impl ToastSink for Shell<'_> {
    fn available(&self) -> bool {
        self.available && car_platform::pwsh::executable().is_some()
    }

    fn show(&self, xml: &str, id: &str, quiet: bool, timeout: Duration) -> bool {
        command(xml, id, quiet)
            .is_some_and(|spawn| matches!(self.inner.run(&spawn, timeout), Ok(0)))
    }
}
