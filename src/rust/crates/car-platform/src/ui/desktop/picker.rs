//! Windows-owned prompts. Run on a dedicated STA so the owner's pump stays live.
use std::path::PathBuf;
use windows::{
    Win32::{
        Foundation::HWND,
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree},
        UI::{
            Shell::{
                Common::COMDLG_FILTERSPEC, FOS_FORCEFILESYSTEM, FOS_OVERWRITEPROMPT,
                FOS_PICKFOLDERS, FileOpenDialog, FileSaveDialog, IFileDialog, SIGDN_FILESYSPATH,
            },
            WindowsAndMessaging::{IDOK, IDYES, MB_OK, MB_YESNO, MessageBoxW},
        },
    },
    core::HSTRING,
};
pub enum Native {
    File {
        title: String,
        save_as: Option<String>,
        folder: bool,
    },
    Message {
        title: String,
        text: String,
        question: bool,
    },
}
#[derive(Debug)]
pub enum Picked {
    File(PathBuf),
    Yes,
    No,
    Cancelled,
}
impl Native {
    pub fn ask(self, owner: isize) -> Picked {
        self.run(HWND(owner as *mut _)).unwrap_or(Picked::Cancelled)
    }
    fn run(self, owner: HWND) -> windows::core::Result<Picked> {
        let _sta = crate::ui::Apartment::enter().map_err(|_| windows::core::Error::empty())?;
        // SAFETY: all COM values are apartment-local. Shell strings stay alive through each call.
        // GetDisplayName allocates with the task allocator and is freed before leaving the apartment.
        unsafe {
            match self {
                Native::Message {
                    title,
                    text,
                    question,
                } => {
                    let r = MessageBoxW(
                        Some(owner),
                        &HSTRING::from(text),
                        &HSTRING::from(title),
                        if question { MB_YESNO } else { MB_OK },
                    );
                    Ok(if r == IDYES || r == IDOK {
                        Picked::Yes
                    } else if r.0 == 0 {
                        Picked::Cancelled
                    } else {
                        Picked::No
                    })
                }
                Native::File {
                    title,
                    save_as,
                    folder,
                } => {
                    let dialog = configure(title, save_as, folder)?;
                    dialog.Show(Some(owner))?;
                    let raw = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
                    let text = raw.to_string();
                    CoTaskMemFree(Some(raw.0.cast()));
                    Ok(Picked::File(PathBuf::from(text?)))
                }
            }
        }
    }
}

fn configure(
    title: String,
    save_as: Option<String>,
    folder: bool,
) -> windows::core::Result<IFileDialog> {
    // SAFETY: the caller entered the apartment, and the shell copies the
    // strings and filter before their backing storage goes away.
    unsafe {
        let class = if save_as.is_some() {
            FileSaveDialog
        } else {
            FileOpenDialog
        };
        let dialog: IFileDialog = CoCreateInstance(&class, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetTitle(&HSTRING::from(title))?;
        let mut opts = dialog.GetOptions()? | FOS_FORCEFILESYSTEM;
        if folder {
            opts |= FOS_PICKFOLDERS
        }
        // DashboardMaintenance.ExportDiagnostics rejects existing paths
        // itself. Never offer to replace a file on its behalf.
        if save_as.as_ref().is_some_and(|name| name.ends_with(".json")) && !folder {
            opts &= !FOS_OVERWRITEPROMPT;
            dialog.SetFileTypes(&[COMDLG_FILTERSPEC {
                pszName: windows::core::w!("JSON (*.json)"),
                pszSpec: windows::core::w!("*.json"),
            }])?;
            dialog.SetFileTypeIndex(1)?;
            dialog.SetDefaultExtension(windows::core::w!("json"))?;
        }
        dialog.SetOptions(opts)?;
        if let Some(name) = save_as {
            dialog.SetFileName(&HSTRING::from(name))?
        }
        Ok(dialog)
    }
}
impl Native {
    /// Read the configured shell object's flags and filter index before Show.
    #[doc(hidden)]
    pub fn file_options(self) -> Option<(bool, bool, bool, u32)> {
        let Self::File {
            title,
            save_as,
            folder,
        } = self
        else {
            return None;
        };
        let _sta = crate::ui::Apartment::enter().ok()?;
        let dialog = configure(title, save_as, folder).ok()?;
        // SAFETY: the interface is alive in its creating apartment.
        unsafe {
            let flags = dialog.GetOptions().ok()?;
            Some((
                flags.contains(FOS_FORCEFILESYSTEM),
                flags.contains(FOS_OVERWRITEPROMPT),
                flags.contains(FOS_PICKFOLDERS),
                dialog.GetFileTypeIndex().ok()?,
            ))
        }
    }
}
