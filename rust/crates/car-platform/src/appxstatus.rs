//! Whether Windows' package manager calls a package of this user fine: `Package.Status().VerifyIsOK()`, the
//! `$_.Status -eq 'Ok'` of build/rust_install/install.ps1's Get-CodexCli (v0.6.28-beta.2). A package that is modified,
//! tampered with, offline, being serviced, waiting for a remediation or a licence is not. Read only: nothing is opened,
//! started or changed.

use windows::Management::Deployment::PackageManager;
use windows::core::HSTRING;

/// The package of this user with this full name (`Name_Version_Arch_ResourceId_PublisherId`) is there and its status
/// is OK. False where Windows does not know it, will not say, or says anything else.
pub fn package_status_ok(full_name: &str) -> bool {
    if full_name.is_empty() {
        return false;
    }
    let Ok(manager) = PackageManager::new() else {
        return false;
    };
    // FindPackageForUser: an empty user means the user this process runs as - no other user's packages, and no
    // administrator needed.
    manager
        .FindPackageByUserSecurityIdPackageFullName(&HSTRING::new(), &HSTRING::from(full_name))
        .and_then(|package| package.Status())
        .and_then(|status| status.VerifyIsOK())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A name no package of this PC has, and none at all: never fine (no package of this PC is asked by name).
    #[test]
    fn a_package_windows_does_not_know_is_not_fine() {
        assert!(!package_status_ok(""));
        assert!(!package_status_ok("Nobody.Here_1.0.0.0_x64__0000000000000"));
    }
}
