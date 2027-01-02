//! A single file-name change signal. No names or contents
//! are returned. Reopen by path after a signal, before checking identity.
use std::path::Path;
use windows::{
    Win32::{
        Foundation::HANDLE,
        Storage::FileSystem::{
            FILE_NOTIFY_CHANGE_FILE_NAME, FindCloseChangeNotification, FindFirstChangeNotificationW,
        },
    },
    core::HSTRING,
};

pub struct FolderNotice(pub(super) HANDLE);
impl FolderNotice {
    pub fn for_image(image: &Path) -> Option<Self> {
        let parent = image.parent().filter(|p| !p.as_os_str().is_empty())?;
        // A live handle below app prevents setup from renaming app. Keep the same
        // name-change signal on the movable tree itself for installed hosts.
        let installed = parent.ends_with(r"app\bin");
        let folder = if installed { parent.parent()? } else { parent };
        // SAFETY: the folder is terminated and lives through the call.
        // This thread keeps sole ownership of the notification handle.
        let signal = unsafe {
            FindFirstChangeNotificationW(
                &HSTRING::from(folder.as_os_str()),
                installed,
                FILE_NOTIFY_CHANGE_FILE_NAME,
            )
        }
        .ok()?;
        Some(Self(signal))
    }
}
impl Drop for FolderNotice {
    fn drop(&mut self) {
        // SAFETY: all waits borrow self. No wait can outlive the handle.
        let _ = unsafe { FindCloseChangeNotification(self.0) };
    }
}
