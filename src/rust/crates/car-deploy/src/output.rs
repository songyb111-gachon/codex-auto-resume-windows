//! English wire text. Indentation and continuation lines belong to the protocol.
use crate::request::Edition;
use std::fmt::{self, Display};
use std::time::Duration;

pub const SETUP_LOG: &str = "CodexAutoResume-Setup.log";
pub const WINDOW_CLOSE: Duration = Duration::from_secs(30);
pub const WINDOW_READ: Duration = Duration::from_secs(300);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Stream {
    Out,
    Error,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Line {
    pub stream: Stream,
    pub text: String,
}

impl Line {
    pub fn wire(&self) -> String {
        format!("{}\r\n", self.text)
    }
    pub fn log(&self) -> Option<String> {
        (!is_count(&self.text)).then(|| format!("{}\n", self.text))
    }
    /// The carrier's window uses signed 32-bit counts and a CRLF log.
    pub fn carrier_log(&self) -> Option<String> {
        (!count_with_limit(&self.text, i32::MAX as u64)).then(|| self.wire())
    }
}

macro_rules! label {
    ($($name:ident),*) => {$(
        #[derive(Clone,Copy,Debug)]
        pub struct $name<'a>(pub &'a str);
        impl Display for $name<'_> {
            fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result { f.write_str(self.0) }
        }
    )*}
}
label!(Location, Name, Detail, Version, Digest);

#[derive(Clone, Copy, Debug)]
pub enum Revision {
    Repair,
    Update,
}
impl Display for Revision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Repair => "repair",
            Self::Update => "update",
        })
    }
}

macro_rules! catalog {
    ($($key:ident => $text:literal,)* ;
        $($variant:ident($($arg:ident : $ty:ty),+) => $fmt:literal,)*) => {
        #[derive(Debug,Clone,Copy)]
        pub enum Message<'a> { $($key,)* $($variant($($ty),+),)* }
        impl Message<'_> {
            pub fn line(self) -> Line {
                use Message::*;
                let stream = match self {
                    WrongMarket | BadPending | PreserveJournal | MissingMoves | BadMove
                    | StateChanged | PreviousStillRunning | CannotRestore | MissingPackage
                    | BadVersion(_) | InterruptedRemoval(_) | IncompleteCopy(_) | Binding(_)
                    | BindingId | Duplicate(_) | MissingValue(_) | Exception(_) | Extra(_)
                    | ExtraId | Ambiguous(..) | AmbiguousId | DuplicateId | MissingId
                    | StopUnconfirmed => Stream::Error,
                    _ => Stream::Out,
                };
                let text = match self {
                    $($key => $text.to_owned(),)*
                    $($variant($($arg),+) => format!($fmt),)*
                };
                Line {stream,text}
            }
        }
    }
}

// Long literals stay intact so the wording can be compared directly with the script.
#[rustfmt::skip]
catalog! {
    WrongMarket => "Only the Codex Auto Resume marketplace can be installed or removed.",
    DesktopConflict => "  [x]  -DesktopShortcut and -NoDesktopShortcut ask for opposite things; nothing was changed.",
    Busy => "  [x]  Another Codex Auto Resume installation is already running.",
    WaitForInstall => "       Wait for it to finish, then run this again.",
    Unclaimed => "  [x]  This directory holds files no installation of ours has claimed; nothing was installed.",
    WouldMove => "       Installing here would move those aside and then delete them. Point",
    EmptyLocation => "       CODEX_AUTO_RESUME_PLUGIN_HOME at an empty location, or remove them",
    BrokenInstall => "       yourself first if they really are a broken installation of ours.",
    Unsigned => "       Nothing we build is signed, which some security programs take as a reason to stop it. Read more under",
    SigningLink => "       \"Code signing\" in docs/VERIFY.md: https://github.com/songyb111-gachon/codex-auto-resume-windows/blob/main/docs/VERIFY.md#code-signing",
    OldSkill => "       is still the old one. Close the ChatGPT/Codex app and run this installer again to",
    SkillRetry => "       update it. The watcher and its settings work meanwhile.",
    PluginStale => "  [!]  Could not update the Codex plugin; the watcher and its settings still work.",
    FinishPlugin => "       Close the ChatGPT/Codex app and run this installer again to finish it.",
    StopUnconfirmed => "The watcher could not be confirmed stopped, so nothing was removed.",
    CloseForRemoval => "  Closing the Dashboard so its files can be removed",
    Closed => "  [ok] The Dashboard closed",
    AccountsKept => "  [!]  -DeleteSavedAccounts only goes with a change to the standard edition, so the saved Codex accounts were kept.",
    AccountsDeleted => "  [ok] Deleted the Codex accounts saved for switching",
    DeleteFolder => "       Close what is using them, then delete that folder yourself.",
    ShortcutMade => "  [ok] The shortcut on the Desktop is there",
    ShortcutGone => "  [ok] No shortcut of this installation is on the Desktop",
    ShortcutTaken => "  [!]  Another shortcut with the same name is on the Desktop. It was left as it is, and none was made.",
    ShortcutFailed => "  [!]  The desktop shortcut could not be changed. Everything else went on as usual.",
    SharedFolder => "       Other accounts on this PC may be able to change its files. Install into your profile, or",
    RestrictAccess => "       give the folder an access list that lets only you, SYSTEM and Administrators change it.",
    RemoveEntry => "  Removing the entry in Add or remove programs",
    BadPending => "The unfinished installation record cannot be read. No program files were replaced. Uninstall, which keeps your settings, and install again.",
    TagLeft => "  [!]  A temporary installation tag could not be removed.",
    BadJournal => "  [!]  An interrupted installation left a journal here that cannot be read.",
    PreserveJournal => "Installation stopped before moving or sweeping anything. Preserve the journal and *.old-* folders for repair.",
    MissingMoves => "The interrupted-installation journal has no usable move records. Nothing was moved or swept.",
    BadMove => "The interrupted-installation journal contains an invalid move record. Nothing was moved or swept.",
    AsideSafe => "       It was left exactly where it is and nothing will sweep it up.",
    InstallArchiveAgain => "  [x]  The original files cannot be verified. Install again from a complete archive.",
    RetryInstaller => "       Close the ChatGPT/Codex app and run this installer again.",
    SettingsRestored => "  [ok] Its advanced settings were put back as they were; what this version left of them is kept beside them",
    NewWatcherHeld => "  [x]  The new version's watcher did not stop within a minute, so the previous version was not put back.",
    StopRequested => "       It was asked to stop, and was not stopped any other way. Putting the previous version back under it",
    KeepWhole => "       would have left neither version whole, so this version stays installed.",
    ConversionHeld => "  [x]  A watcher held the state when it was to be converted for the Python version, so that version was not put back.",
    ConversionFailed => "  [x]  The state could not be converted for the Python version that was installed, so that version was not put back.",
    OldReaderRefuses => "       That version would have refused the state this one left, and neither would have recovered anything,",
    KeepNewState => "       so this version stays installed, with the state as it left it.",
    BadOldVersion => "  [!]  The Python version that was installed names no version this installer can read, so the state was not converted for it.",
    RestoreFailed => "  [x]  The previous installation could not be put back:",
    KeptInPlace => "       It is kept under that name until an installation completes, and this version was left in place.",
    LegacyRestored => "  [ok] The Python version that was installed here was put back as it was",
    FilesRestored => "  [ok] The previous program files were restored",
    RegisteredAgain => "  [ok] Its own setup wrote its start at sign-in, its link handler and its entry onto its programs again",
    StartedAgain => "  [ok] Its watcher was started again",
    RestartUnconfirmed => "  [!]  Its watcher, stopped for this update, could not be confirmed running, so nothing may be recovered now.",
    StartAtSignIn => "       Open Start Menu > Codex Auto Resume and use Start watcher, or sign out and back in.",
    RegistrationFailed => "  [!]  Its own setup did not complete: its start at sign-in and its link handler may still name the programs that were removed.",
    OldWatcherStopped => "       Its watcher, stopped for this update, is not running, so nothing is being recovered now.",
    InstallOldAgain => "       Install that version again (the Dashboard's Install another version, or its own installer) to write them back.",
    StateChanged => "the state changed or could not be checked",
    HistoryRestored => "  [ok] The recovery history was put back as it was before \"Install another version...\" was interrupted",
    RuntimeBusy => "  Part of the Python version is still open in a running program, usually the window that started this update; it is removed after that program has closed, at the latest when the watcher next starts",
    RuntimeGone => "  [ok] The Python runtime of the version this replaced was removed",
    Blank => "",
    Title => "Codex Auto Resume",
    WindowsOnly => "  [x]  This tool targets Windows only.",
    Changed => "  [x]  The installation changed while this version was being prepared.",
    MissingRuntime => "  [!]  No installed runtime found here, so nothing can be verified or removed.",
    ForeignRemoval => "  [x]  This directory is not a Codex Auto Resume installation, so nothing was removed.",
    NeverClaimed => "       Refusing to delete anything here: no installation of ours has ever",
    DifferentLocation => "       claimed this directory. If you meant a different location, set",
    SetHome => "       CODEX_AUTO_RESUME_PLUGIN_HOME to it and run this again.",
    CannotConfirmStop => "  [x]  The watcher could not be confirmed stopped, so nothing was removed.",
    InUse => "  [x]  Codex Auto Resume is still in use here, so nothing was removed:",
    CloseHolder => "       Close it, and run this uninstaller again.",
    MissingMarker => "  [!]  The installation folder could not be marked as this program's; if this uninstall stops half way, delete the folder yourself.",
    ResumeRemoval => "  Finishing an uninstall that was interrupted",
    Unregister => "  Removing the watcher, autostart, notification identity and Start Menu entry",
    CannotAskStop => "       So the watcher could not be asked to stop, and nothing was removed: the installed version is as it was.",
    CannotStop => "  [x]  The watcher could not be stopped, so nothing was removed.",
    WaitAndRetry => "       Close the ChatGPT/Codex app, wait a moment, and run this again.",
    StateHeld => "  [x]  Some settings or recovery history could not be removed:",
    CannotRemove => "  [x]  The uninstaller could not start. Run the uninstaller from the archive.",
    CannotRecordRemoval => "  [x]  The uninstall could not be recorded. Run this uninstaller again.",
    AskPlugins => "  Asking Codex which plugins it has (this can take a few minutes)",
    CheckSources => "       When Codex answers again, check both sources. Only if the plugin shown belongs to this installation, run:",
    CheckMarket => "       Only if the marketplace also belongs to this installation, run:",
    PluginUnreadable => "  [x]  Could not tell where the installed Codex plugin came from; leaving it alone.",
    NoPlugin => "  The Codex plugin is not installed; nothing to remove",
    RemovePlugin => "  Removing the Codex plugin",
    Retry => "       Close the ChatGPT/Codex app and run this again.",
    RuntimeKept => "The installed runtime was kept so this uninstall can be retried.",
    RuntimeKeptIndented => "    The installed runtime was kept so this uninstall can be retried.",
    RemoveMarket => "  Removing the marketplace this installation registered",
    NotOwned => "       Leaving it configured because this installation no longer owns it.",
    RemoveFiles => "  Removing program files",
    LinkLeft => "       A folder that is a link is not followed or removed; what it points to is yours to delete.",
    CloseAndRemove => "       Close what is using them and run this uninstaller again.",
    ReleaseFiles => "  Releasing the files this installation is holding open",
    ProgramsHeld => "  [x]  Some program files are still in use and could not be removed:",
    CloseApp => "       Close the ChatGPT/Codex app and run this again. The watcher is",
    AlreadyStopped => "       already stopped and unregistered, so nothing is running now.",
    Purged => "Removed, including settings and recovery history.",
    Removed => "Removed. Settings and pending recoveries were kept.",
    Sealed => "The Codex accounts you saved for switching were kept too, sealed for this Windows user.",
    PurgeLater => "Uninstall again with the settings deleted (-Purge) to remove them.",
    Conversations => "Your Codex conversations were not touched.",
    Problems => "Finished with problems. See the messages above.",
    MissingPayload => "  [x]  This installer is missing its payload folder.",
    NothingChanged => "Nothing was installed or changed.",
    MissingCodex => "  [x]  The ChatGPT/Codex desktop app was not found.",
    RunCodex => "       Install it and run it once, then run this installer again.",
    Found => "  [ok] Found Codex",
    NoPluginSupport => "  [x]  This Codex build has no plugin support. Update Codex and try again.",
    MissingCore => "  [x]  Payload is incomplete: app\\bin\\codex-auto-resume.exe",
    Private => "  [ok] The installation folder, outside your profile, is private to you",
    ReopenedNew => "  [ok] The Dashboard was opened again on the new version",
    Reopened => "  [ok] The Dashboard was opened again",
    OpenFailed => "  [!]  The Dashboard could not be opened again; open it from the Start menu.",
    Restarting => "  Starting the watcher that was stopped for this update again",
    Restarted => "  [ok] The watcher was started again",
    RestartFailed => "  [!]  The watcher that was stopped for this update is not running, so nothing is being recovered now.",
    SignInOff => "  Run at Windows sign-in stays off, as it was before the uninstall that kept these settings; the Dashboard turns it on",
    AskChange => "       An edition is changed only when that is asked for, so nothing was changed.",
    AllowChange => "       Install.cmd asks before it changes it; run by hand, add -AllowEditionChange.",
    Updating => "  Updating program files",
    Installing => "  Installing program files",
    StopWatcher => "  Stopping the running watcher so the new version takes over",
    PreviousRunning => "  [!]  The previous watcher is still finishing and was left running.",
    PreviousStopped => "  [ok] The previous watcher stopped",
    CloseForUpdate => "  Closing the Dashboard so it opens again on the new version",
    LegacyClosed => "  [ok] A Dashboard of an earlier version, which cannot be asked, was closed as a window is closed",
    Unsaved => "  [!]  A Dashboard window with unsaved changes stayed open; it runs the previous version until it is opened again.",
    CloseFailed => "  [!]  A Dashboard window could not be closed; it runs the previous version until it is opened again.",
    PreviousStillRunning => "The previous watcher is still finishing and was left running.",
    CannotRestore => "The previous installation could not be put back:",
    CannotConvert => "  [x]  The state could not be converted for that version, so it is as it was.",
    CannotDisarm => "  [x]  The advanced features left on by an earlier installation could not be turned off, so nothing was installed.",
    BeforeTurnOn => "       They would have run before you turned them on again. Close the Dashboard and run this again.",
    OnlySettings => "       it holds the advanced settings alone, not your other settings or pending recoveries.",
    CopyFiles => "  Copying the program files into place",
    MissingPackage => "Payload is incomplete: app\\src\\codex_auto_resume",
    PartialCopy => "  [x]  The existing installation could not be put back completely:",
    AsideKept => "       It is kept under that name until an installation completes.",
    OldIntact => "  [x]  The existing installation was put back; nothing was changed.",
    FirstFailed => "  [x]  The first installation did not finish.",
    InPlace => "  [ok] The program files are in place",
    Register => "  Registering the Codex plugin",
    Untrusted => "  [!]  The Codex found before the files were copied is not one this installer may start.",
    Repoint => "  Repointing the existing marketplace at this installation",
    LocalFailed => "  [!]  Could not register the local marketplace; the Codex skill may be unavailable.",
    ReleasePlugin => "  Releasing the plugin files this installation is holding open",
    Registered => "  [ok] Codex plugin installed",
    RestartPlugin => "  Restarting the plugin tools on the new version",
    Setup => "  Setting up the watcher",
    RestoreLegacy => "  [x]  Setup did not complete, so the Python version that was installed is put back; read the message above.",
    RestorePrevious => "  [x]  Setup did not complete. Restoring the previous installation.",
    Restored => "Nothing was changed: the version that was installed is installed again.",
    NotRegistered => "The version that was installed is installed again, but its own setup did not complete; read the messages above.",
    KeptNew => "This version stays installed, but its setup did not complete, and its watcher was asked to stop; read the messages above.",
    RepairAgain => "Run this installer again to repair it and start the watcher again.",
    SetupFailed => "  [x]  Setup did not complete. Nothing was removed; read the message above.",
    NotWatching => "       Nothing is being watched yet.",
    RetrySetup => "       Your settings and pending recoveries were kept. Run this installer again to finish it.",
    AlreadyReplaced => "       The files of this version were already in place by then, and it was not set up.",
    StartOrRetry => "       Open Start Menu > Codex Auto Resume and use Start watcher, or run this again.",
    RuntimesRemoved => "  [ok] Removed the Pythons chosen in the advanced edition, which this version does not use",
    RuntimeInUse => "  A Python chosen in the advanced edition is still in use; it is removed by the next update or repair",
    Check => "  Checking the installation",
    DoctorWarning => "  [!]  The health check reported a problem. Recovery is installed but may not be ready.",
    NoLongerStarts => "       This version was installed and set up, and its program does not start any more.",
    Installed => "Installed.",
    Unconfirmed => "The watcher could not be confirmed running, so nothing is being watched yet.",
    StartWatcher => "Open Start Menu > Codex Auto Resume and use Start watcher, or run this again.",
    Finishing => "The previous version of the watcher was asked to stop and is still finishing",
    NotForced => "what it was doing; nothing was ended by force. Once it has stopped, open",
    AfterStop => "Start Menu > Codex Auto Resume and use Start watcher - or sign out and back in.",
    PreviouslyStopped => "It had been stopped, or had ended with a restart, a shutdown or a sign-out, or had never started.",
    StartInDashboard => "Open Start Menu > Codex Auto Resume and use Start watcher, or use Start watcher on the Dashboard.",
    Running => "Installed and running.",
    ToChange => "To change anything: open Codex and ask \"open auto resume settings\",",
    StartMenu => "or use Start Menu > Codex Auto Resume.",
    Interrupted => "  [x]  The update stopped before setup completed. Restoring the previous installation.",
    Repaired => "Repaired. Your settings and pending recoveries were kept.",
    Updated => "Updated. Your settings and pending recoveries were kept.",
    Healthy => "Recommended settings are already on. Nothing else to do.",
    ToAdvanced => "Standard edition -> Advanced edition; settings and pending recoveries are kept; every advanced feature starts off",
    ToStandard => "Advanced edition -> Standard edition; settings and pending recoveries are kept; the advanced features go, and their code with them",
    Second => "Running two watchers could resume the same task twice, so setup stopped. Remove the other installation first, then run setup again.",
    BindingId => "NamedParameterNotFound,install.ps1",
    ExtraId => "PositionalParameterNotFound,install.ps1",
    AmbiguousId => "AmbiguousParameter,install.ps1",
    DuplicateId => "ParameterAlreadyBound,install.ps1",
    MissingId => "MissingArgument,install.ps1",
    SaveChanges => "       A Dashboard window has unsaved Settings changes: save or undo them, then close it.",
    CloseWindow => "       A Dashboard window could not be closed: close it.",
    Bootstrap => "Codex Auto Resume - setting up",
    WindowClosed => "The progress window was still open; it was closed.",
    StillRunning => "The installer was still running when the window stopped waiting for it.",
    NoDigest => "  This version has no pinned digest, and a local file has no published",
    ChecksOnly => "  checksum to fetch. Only the contents checks below apply.",
    Begin => "  Installing",
    NoRemoval => "       Nothing was removed: the installed version is as it was and goes on.",
    NoInstall => "       Nothing was installed or changed.",
    Unchanged => "       Nothing was changed: the version installed here is as it was and goes on.",
    PuttingBack => "       The version that was installed is put back now.",
    ReplacedAlready => "       The installed version had already been replaced, so nothing is being recovered now.",
    CopiedOnly => "       The other files were copied, but nothing was set up and nothing runs.",
    CannotRun => "       The watcher cannot run without it.",
    CannotWatch => "       The watcher cannot run without it, so nothing is being watched.",
    GoneFromPayload => "  [x]  A security program on this PC may have stopped or removed codex-auto-resume.exe: this installer came with it, and it is not there.",
    GoneFromCopy => "  [x]  A security program on this PC may have stopped or removed codex-auto-resume.exe: it was copied into place and is gone.",
    ;
    Binding(name: Name<'a>) => "A parameter cannot be found that matches parameter name '{name}'.",
    Extra(word:Name<'a>) => "A positional parameter cannot be found that accepts argument '{word}'.",
    Ambiguous(word:Name<'a>,options:Name<'a>) => "Parameter cannot be processed because the parameter name '{word}' is ambiguous. Possible matches include: {options}.",
    Holder(name:Name<'a>,pid:u32,path:Location<'a>) => "       {name} (process {pid}) is running {path}",
    FileHeld(path:Location<'a>) => "       {path} is in use.",
    Duplicate(name: Name<'a>) => "Cannot bind parameter because parameter '{name}' is specified more than once. To provide multiple values to parameters that can accept multiple values, use the array syntax. For example, \"-parameter value1,value2,value3\".",
    MissingValue(name: Name<'a>) => "Missing an argument for parameter '{name}'. Specify a parameter of type 'System.String' and try again.",
    Archive(path: Location<'a>) => "  Using the archive you provided: {path}",
    Hash(digest: Digest<'a>) => "  SHA-256 {digest}... - NOT checked against anything.",
    Verified(version: Version<'a>) => "  [ok] Archive contents verified as Codex Auto Resume v{version}",
    Outside(name: Name<'a>) => "  [!]  This may be running inside {name}. A program started from the Codex app, Claude or another app installed as a package can be, and Windows then keeps what it registers inside that app: the entry in Settings > Apps, the start at sign-in, the notifications' name, the link handler and the Start menu entry. If Settings > Apps lacks the entry or it does not start at sign-in, open the Dashboard from the Start menu and choose Repair installation.",
    Exception(reason: Detail<'a>) => "{reason}",
    Failure(reason: Detail<'a>) => "  [x]  {reason}",
    Engine(line: Detail<'a>) => "    {line}",
    OtherHome(path: Location<'a>) => "  {path}",
    Path(path: Location<'a>) => "       {path}",
    Child(name: Name<'a>) => "         {name}",
    Unresolved(action: Name<'a>) => "  [x]  The installation root could not be resolved; nothing was {action}.",
    Link(path: Location<'a>) => "       {path} is a link to another place, and this installer never follows a link.",
    MoveBack(path: Location<'a>) => "       Move that folder back under {path}, then run this again.",
    Blocked(name: Name<'a>,code:i32) => "  [x]  A security program on this PC stopped or removed {name} (Windows error {code}).",
    Policy(name: Name<'a>,code:i32) => "  [x]  A security program on this PC, or a policy set on it, stopped or removed {name} (Windows error {code}).",
    Gone(name: Name<'a>) => "  [x]  A security program on this PC may have stopped or removed {name}: the file was there and is gone.",
    Denied(name: Name<'a>) => "  [x]  A security program on this PC may have stopped or removed {name}: Windows did not allow it to start (access denied).",
    NotStarted(name: Name<'a>) => "  [x]  A security program on this PC may have stopped or removed {name}: Windows could not start it.",
    StartError(name: Name<'a>,code:i32) => "  [x]  A security program on this PC may have stopped or removed {name}: Windows could not start it (error {code}).",
    NoAnswer(name: Name<'a>,code:i32) => "  [x]  A security program on this PC may have stopped or removed {name}: it ended without an answer (exit code {code}).",
    Incomplete(name: Name<'a>,from: Detail<'a>) => "  [x]  A security program on this PC may have stopped or removed {name}: {from}, and it is missing or not a whole file.",
    OldPlugin(from: Name<'a>) => "  [!]  Could not update the Codex plugin, so Codex still has the {from}'s copy of it.",
    Tools(to: Name<'a>) => "       Its tools already run the {to} installed here; only the skill's text",
    NoRoot(path: Location<'a>) => "  [!]  Refusing to delete {path}: the installation root was never verified.",
    OutsideRoot(path: Location<'a>) => "  [!]  Refusing to delete {path}: it is outside the verified installation.",
    AccountsChanged(path: Location<'a>) => "  [!]  The saved accounts changed and were kept here: {path}",
    AccountsLeft(path: Location<'a>) => "  [!]  Some of the saved Codex accounts could not be deleted: {path}",
    UninstallerOutside(path: Location<'a>) => "  [!]  Not keeping an uninstaller: {path} is outside the verified installation.",
    UninstallerLink(path: Location<'a>) => "  [!]  Not keeping an uninstaller: {path} is not an ordinary folder.",
    CannotKeep(reason: Detail<'a>) => "  [!]  Could not keep an uninstaller: {reason}",
    CannotProtect(reason: Detail<'a>) => "  [!]  The installation folder outside your profile could not be made private to you: {reason}",
    EntryFailed(reason: Detail<'a>) => "  [x]  Could not remove the entry in Add or remove programs: {reason}",
    SkipLink(path: Location<'a>) => "  Left {path}: it is a link, not followed.",
    LocksRemoved(path: Location<'a>) => "  Removed the watchers' lock files in {path}.",
    LocksHeld(count:u32,path: Location<'a>) => "  Left {count} lock file(s) in {path}: in use by another installation's watcher.",
    OtherFiles(path: Location<'a>) => "  Left {path}: it holds files that are not lock files.",
    IgnoreAside(path: Location<'a>) => "  [!]  The journal names a path outside this installation; ignoring it: {path}",
    Clearing(name: Name<'a>) => "  Clearing the half-copied {name} folder an interrupted installation left",
    CannotClear(path: Location<'a>) => "  [!]  Could not clear {path}; it was left as it is, with the whole copy aside.",
    Restoring(name: Name<'a>) => "  Putting back the {name} folder an interrupted installation left aside",
    PutBack(path: Location<'a>) => "  [ok] Restored {path}",
    RestoreError(from: Location<'a>,to: Location<'a>,reason: Detail<'a>) => "  [!]  Could not put {from} back as {to}: {reason}",
    BadVersion(version: Version<'a>) => "Not a version this product uses: {version}",
    BackupFailed(path: Location<'a>,reason: Detail<'a>) => "  [!]  Could not keep a copy of {path} to put back: {reason}",
    CannotPutBack(path: Location<'a>,reason: Detail<'a>) => "  [!]  Could not put back {path}: {reason}",
    Converted(version: Version<'a>) => "  [ok] The state was converted for v{version}, which is put back; a copy of it as it was is kept beside it",
    FailedMove(from: Location<'a>,to: Location<'a>) => "       {from} could not be put back at {to}",
    FileBack(path: Location<'a>) => "  [ok] Put back {path}, which an interrupted update had replaced",
    FolderBack(path: Location<'a>) => "  [ok] Put back {path}, which an interrupted update had changed",
    HistoryLeft(path: Location<'a>) => "  [!]  The recovery history stays as \"Install another version...\" left it; its copy is {path}",
    Looked(path: Location<'a>) => "       Looked in {path}",
    TimedOut(minutes:u32) => "  [!]  Codex did not answer within {minutes} minutes, so setup could not check the plugin.",
    ManualPlugin(name: Name<'a>) => "       codex plugin remove {name}@codex-auto-resume-windows",
    ManualMarket(name: Name<'a>) => "       codex plugin marketplace remove {name}",
    PluginFailed(name: Name<'a>) => "  [x]  Codex could not remove the plugin '{name}'.",
    ForeignPlugin(name: Name<'a>) => "  [!]  The installed plugin '{name}' now comes from a different source;",
    PluginSource(path: Location<'a>) => "       leaving it installed. Source: {path}",
    MarketUnreadable(name: Name<'a>) => "  [x]  Codex could not tell whether marketplace '{name}' is configured.",
    NoMarket(name: Name<'a>) => "  Marketplace '{name}' is not configured; nothing to remove",
    MarketFailed(name: Name<'a>) => "  [x]  Codex could not remove the marketplace '{name}'.",
    ForeignMarket(name: Name<'a>) => "  [!]  Marketplace '{name}' now points to a different source.",
    MarketSource(path: Location<'a>) => "       Source: {path}",
    RemoveFailed(path: Location<'a>) => "  [x]  Could not remove {path}. Close what is using it and run the archive uninstaller again.",
    KeptAt(path: Location<'a>) => "They are in {path} - re-installing picks them up again.",
    MovedHome(version:Version<'a>,edition:Edition) => "  [x]  A moved folder or a backup cannot continue the v{version} {edition} installation. Keep this folder and install again from a complete archive without deleting saved accounts.",
    ContinueInstall(version:Version<'a>,edition:Edition) => "  [x]  Continue with the original account and options using the v{version} {edition} installer.",
    Target(edition:Edition) => "edition: {edition}",
    WatcherPayload(path: Location<'a>) => "  [x]  Incomplete watcher payload at app\\{path}",
    OtherEdition(to:Edition,from:Edition) => "  [x]  This archive is the {to} edition, and the {from} edition is installed here.",
    Replacing(from:Edition,to:Edition) => "  [ok] Replacing the {from} edition with the {to} edition, as asked",
    InterruptedRemoval(path: Location<'a>) => "Setup did not complete. Nothing was removed; read the message above. {path}",
    Keeping(name: Name<'a>) => "  Keeping {name} until this installation is complete",
    Payload(path: Location<'a>) => "  [x]  Payload is incomplete: {path}",
    DeleteSettings(path: Location<'a>) => "       If this is said again, delete {path}:",
    IncompleteCopy(path: Location<'a>) => "Incomplete watcher copy at app\\{path}",
    ReplaceError(reason: Detail<'a>) => "  [!]  Could not replace the installation: {reason}",
    ClearFailed(path: Location<'a>) => "  [!]  Could not clear {path}. Close what is using it and run this again.",
    RootFailed(name: Name<'a>,reason: Detail<'a>) => "  [x]  {name} could not be replaced: {reason}",
    MissingAfterSetup(path: Location<'a>) => "  [x]  Watcher file missing or invalid after setup at app\\{path}",
    MissingAfterDoctor(path: Location<'a>) => "  [x]  Watcher file missing or invalid after the health check at app\\{path}",
    DoctorProblem(reason: Detail<'a>) => "Recommended settings are already on. The health check found a problem: {reason}",
    LeftStopped(what:Revision) => "The watcher was not running before this {what}, so it was left stopped; nothing is being watched yet.",
    Unexpected(what:Revision) => "The watcher had ended unexpectedly before this {what} (in this sign-in, not by a stop or a restart), so it was started again and is running.",
    Ended(code:i32) => "The installer ended with code {code}.",
    WindowFailed(reason:Detail<'a>) => "The progress window could not be started: {reason}",
    InstallerFailed(reason:Detail<'a>) => "The installer could not be started: {reason}",
    WindowEnd(code:i32) => "codex-auto-resume-setup: ended {code}",
    Count(step:Step,done:i32,total:i32) => "  progress: {step} {done}/{total}",
    EngineCount(step:Step,done:i32,total:i32) => "    progress: {step} {done}/{total}",
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Files,
    Plugin,
    Setup,
    Doctor,
    RemoveFiles,
}
impl Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Files => "files",
            Self::Plugin => "plugin",
            Self::Setup => "setup",
            Self::Doctor => "doctor",
            Self::RemoveFiles => "remove_files",
        })
    }
}

/// At most 100 events per step, including retries. Fractions below 1% stay silent.
#[derive(Default)]
pub struct Progress([i64; 5]);
impl Progress {
    pub fn count(
        &mut self,
        enabled: bool,
        step: Step,
        done: i32,
        total: i32,
    ) -> Option<Message<'static>> {
        if !enabled || total <= 0 {
            return None;
        }
        let done = done.clamp(0, total);
        let percent = 100 * i64::from(done) / i64::from(total);
        let last = &mut self.0[step as usize];
        if percent <= *last {
            return None;
        }
        *last = percent;
        Some(match step {
            Step::Setup | Step::Doctor => Message::EngineCount(step, done, total),
            _ => Message::Count(step, done, total),
        })
    }
}

pub fn is_count(line: &str) -> bool {
    count_with_limit(line, u64::MAX)
}

fn count_with_limit(line: &str, limit: u64) -> bool {
    let Some((step, count)) = line
        .trim()
        .strip_prefix("progress: ")
        .and_then(|s| s.split_once(' '))
    else {
        return false;
    };
    let Some((done, total)) = count.split_once('/') else {
        return false;
    };
    !step.is_empty()
        && step.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
        && done
            .bytes()
            .chain(total.bytes())
            .all(|b| b.is_ascii_digit())
        && matches!((done.parse::<u64>(),total.parse::<u64>()),(Ok(d),Ok(t))
            if t>0 && d<=t && t<=limit)
}

pub fn refusal(name: Name<'_>, error: i32) -> Message<'_> {
    match error {
        225 | 226 => Message::Blocked(name, error),
        1260 | 4551 => Message::Policy(name, error),
        2 | 3 => Message::Gone(name),
        5 => Message::Denied(name),
        0 => Message::NotStarted(name),
        _ => Message::StartError(name, error),
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Window {
    Install,
    Update,
    Uninstall,
}
impl Window {
    pub fn milestone(self, line: &str) -> Option<(&'static str, u8, &'static str)> {
        self.prefixes()
            .iter()
            .copied()
            .find(|(prefix, _, _)| line.trim().starts_with(prefix))
    }
    pub fn prefixes(self) -> &'static [(&'static str, u8, &'static str)] {
        match self {
            Self::Install => &[
                ("edition: ", 27, "codex"),
                ("[ok] Found Codex", 30, "prepare"),
                ("Installing program files", 33, "prepare"),
                ("Updating program files", 33, "prepare"),
                ("Stopping the running watcher", 40, "watcher"),
                ("Closing the Dashboard", 45, "dashboard"),
                ("Copying the program files into place", 50, "files"),
                ("[ok] Bundled Python", 60, "plugin"),
                ("[ok] The program files are in place", 60, "plugin"),
                ("Registering the Codex plugin", 62, "plugin"),
                ("Setting up the watcher", 78, "setup"),
                ("Checking the installation", 92, "check"),
            ],
            Self::Update => &[
                ("Asking github.com which release is newest", 5, "ask"),
                (
                    "Asking api.github.com for this repository's list of releases",
                    5,
                    "ask",
                ),
                (
                    "Asking api.github.com for this repository's whole list of releases",
                    5,
                    "ask",
                ),
                ("Downloading v", 10, "download"),
                ("SHA-256 ", 25, "verify"),
                ("[ok] SHA-256", 25, "verify"),
                ("[ok] Archive contents verified", 30, "verify"),
                ("Installing", 35, "prepare"),
                ("[ok] Found Codex", 40, "prepare"),
                ("Updating program files", 45, "prepare"),
                ("Installing program files", 45, "prepare"),
                ("Stopping the running watcher", 50, "watcher"),
                ("Closing the Dashboard", 53, "dashboard"),
                ("Copying the program files into place", 57, "files"),
                ("[ok] Bundled Python", 65, "plugin"),
                ("[ok] The program files are in place", 65, "plugin"),
                ("Registering the Codex plugin", 68, "plugin"),
                ("Setting up the watcher", 80, "setup"),
                ("Checking the installation", 92, "check"),
            ],
            Self::Uninstall => &[
                ("Closing the Dashboard", 5, "dashboard"),
                ("Removing the watcher, autostart", 15, "unregister"),
                ("Asking Codex which plugins it has", 30, "codex_wait"),
                ("Removing the Codex plugin", 40, "remove_plugin"),
                ("The Codex plugin is not installed", 40, "remove_plugin"),
                ("Removing the marketplace", 50, "remove_plugin"),
                ("Removing program files", 60, "remove_files"),
                ("Releasing the files", 70, "remove_files"),
                ("Removed", 95, "finishing"),
            ],
        }
    }
}
