//! Install-time standard streams. Two exclusive handles marked for
//! deletion on last close. A descendant inheriting a handle cannot keep
//! the installation waiting for a pipe EOF.
use super::*;
use std::fs::File;
use std::io::{self, Read, Seek};
use std::os::windows::{
    fs::OpenOptionsExt,
    io::{AsRawHandle, OwnedHandle},
};
use std::sync::Arc;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::FILE_FLAG_DELETE_ON_CLOSE;
use windows::Win32::System::Console::{STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE};

fn temporary() -> io::Result<File> {
    let name = format!("car-{}.tmp", crate::ipc_pipe::uuid4());
    File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .share_mode(0)
        .custom_flags(FILE_FLAG_DELETE_ON_CLOSE.0)
        .open(std::env::temp_dir().join(name))
}

pub struct Captured {
    pub child: Child,
    files: Arc<[File; 2]>,
}
impl Captured {
    pub fn streams(&self, limit: u32) -> io::Result<[Vec<u8>; 2]> {
        self.read_pair(limit, true, true)
    }
    /// Both handles already drained into separate files. A diagnostic
    /// prefix is enough, but a listing must never be parsed from a prefix.
    pub fn output(&self, limit: u32, listing: bool) -> io::Result<[Vec<u8>; 2]> {
        self.read_pair(limit, listing, false)
    }
    fn read_pair(&self, limit: u32, stdout: bool, stderr: bool) -> io::Result<[Vec<u8>; 2]> {
        let read = |mut file: &File, required: bool| -> io::Result<Vec<u8>> {
            file.rewind()?;
            let mut bytes = Vec::new();
            file.take(u64::from(limit) + 1).read_to_end(&mut bytes)?;
            if required && bytes.len() > limit as usize {
                return Err(io::ErrorKind::InvalidData.into());
            }
            bytes.truncate(limit as usize);
            Ok(bytes)
        };
        Ok([read(&self.files[0], stdout)?, read(&self.files[1], stderr)?])
    }
}

impl Spawn {
    /// Use the caller's normal trusted start. No inherited stream of the
    /// parent and no global stdout, stderr or environment changes.
    pub fn capture(
        mut self,
        start: impl FnOnce(&Self) -> Result<Child, SpawnError>,
    ) -> Result<Captured, SpawnError> {
        if self.every_handle || [self.stdout, self.stderr] != [Stream::Null; 2] {
            return Err(SpawnError::Os(io::ErrorKind::InvalidInput.into()));
        }
        let files = Arc::new([
            temporary().map_err(SpawnError::Os)?,
            temporary().map_err(SpawnError::Os)?,
        ]);
        self.capture = Some(files.clone());
        let child = start(&self)?;
        Ok(Captured { child, files })
    }
}
pub(super) struct Ends {
    pub theirs: Vec<Option<OwnedHandle>>,
    pub ours: [Option<OwnedHandle>; 3],
}

pub(super) fn prepare(spawn: &Spawn) -> Result<Ends, SpawnError> {
    // The three streams: the child's end of each (kept here until the start, then closed) and ours of a pipe.
    let streams_asked = [spawn.stdin, spawn.stdout, spawn.stderr];
    let nul = if streams_asked.contains(&Stream::Null) {
        Some(open_nul().map_err(SpawnError::Os)?)
    } else {
        None
    };
    let mut theirs: Vec<Option<OwnedHandle>> = Vec::with_capacity(3);
    let mut ours: [Option<OwnedHandle>; 3] = [None, None, None];
    for (slot, (stream, which)) in streams_asked
        .into_iter()
        .zip([STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE])
        .enumerate()
    {
        let input = slot == 0;
        if !input && let Some(files) = &spawn.capture {
            let copied = inheritable_copy(HANDLE(files[slot - 1].as_raw_handle()));
            theirs.push(Some(copied.map_err(SpawnError::Os)?));
            continue;
        }
        let made = match stream {
            // `nul` is open wherever a stream asks for it.
            Stream::Null => nul
                .as_ref()
                .map(|nul| inheritable_copy(HANDLE(nul.as_raw_handle())))
                .transpose(),
            Stream::Inherit => stream_inherited(which, input).map(Some),
            Stream::Own => stream_own(which),
            Stream::Piped => stream_pipe(!input).map(|(mine, child)| {
                ours[slot] = Some(mine);
                Some(child)
            }),
        };
        theirs.push(made.map_err(SpawnError::Os)?);
    }
    // Only the child's duplicates remain after this point.
    drop(nul);
    Ok(Ends { theirs, ours })
}

pub(crate) fn pipe(
    capacity: u32,
) -> std::io::Result<(
    std::os::windows::io::OwnedHandle,
    std::os::windows::io::OwnedHandle,
)> {
    use std::os::windows::io::{FromRawHandle, OwnedHandle};
    use windows::Win32::Foundation::HANDLE;
    let (mut read, mut write) = (HANDLE::default(), HANDLE::default());
    // SAFETY: both outputs are valid and each successful handle is owned once.
    unsafe {
        windows::Win32::System::Pipes::CreatePipe(&mut read, &mut write, None, capacity)
            .map_err(|error| os_refusal(&error))?;
        Ok((
            OwnedHandle::from_raw_handle(read.0),
            OwnedHandle::from_raw_handle(write.0),
        ))
    }
}
