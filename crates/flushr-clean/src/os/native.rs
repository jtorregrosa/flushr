//! Native System facilities: the Recycle Bin, the DNS resolver cache, the
//! clipboard and the Explorer refresh notification, plus Docker objects through the Docker
//! Engine API ([`super::docker`]) and the WSL and Docker virtual disks ([`super::vhdx`]). [`SystemNative`] measures them for the scanner and cleans them
//! for the flusher. Only the command-line and desktop hosts pass it in, so
//! tests never touch the real facilities.

use std::io;

use flushr_core::rules::NativeCommand;
use flushr_scan::NativeProbe;

use super::{docker, uv, vhdx};
use crate::native::{NativeOps, NativeRun};

/// The real Windows implementation of [`NativeProbe`] and [`NativeOps`].
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemNative;

impl NativeProbe for SystemNative {
    fn probe(&self, command: NativeCommand) -> io::Result<Option<u64>> {
        match command {
            NativeCommand::RecycleBin => imp::recycle_bin_size(),
            NativeCommand::DnsCache | NativeCommand::ShellChangeNotify => Ok(Some(0)),
            NativeCommand::Clipboard => Ok(imp::clipboard_has_content().then_some(0)),
            NativeCommand::DockerBuildCache
            | NativeCommand::DockerDanglingImages
            | NativeCommand::DockerUnusedImages
            | NativeCommand::DockerAnonymousVolumes
            | NativeCommand::DockerStoppedContainers => {
                docker::probe(&docker::Pipe, command, docker::installed())
            }
            NativeCommand::DockerDisk | NativeCommand::WslDisks => Ok(vhdx::probe(command)),
            NativeCommand::UvCachePrune => Ok(uv::probe()),
        }
    }
}

impl NativeOps for SystemNative {
    fn run(&self, command: NativeCommand) -> io::Result<NativeRun> {
        match command {
            NativeCommand::RecycleBin => imp::empty_recycle_bin().map(|()| NativeRun::done(None)),
            NativeCommand::DnsCache => imp::flush_dns_cache().map(|()| NativeRun::done(None)),
            NativeCommand::Clipboard => imp::empty_clipboard().map(|()| NativeRun::done(None)),
            NativeCommand::ShellChangeNotify => {
                imp::shell_change_notify().map(|()| NativeRun::done(None))
            }
            NativeCommand::DockerBuildCache
            | NativeCommand::DockerDanglingImages
            | NativeCommand::DockerUnusedImages
            | NativeCommand::DockerAnonymousVolumes
            | NativeCommand::DockerStoppedContainers => {
                docker::prune(&docker::Pipe, command).map(NativeRun::done)
            }
            NativeCommand::DockerDisk | NativeCommand::WslDisks => vhdx::compact(command),
            NativeCommand::UvCachePrune => uv::prune(),
        }
    }

    fn preview(&self, command: NativeCommand) -> NativeRun {
        match command {
            NativeCommand::DockerDisk | NativeCommand::WslDisks => vhdx::preview(command),
            _ => NativeRun::done(None),
        }
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod imp {
    use std::io;
    use std::ptr::null_mut;
    use std::thread;
    use std::time::Duration;

    use windows_sys::Win32::Foundation::FreeLibrary;
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, CountClipboardFormats, EmptyClipboard, OpenClipboard,
    };
    use windows_sys::Win32::System::LibraryLoader::{
        GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
    };
    use windows_sys::Win32::UI::Shell::{
        SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI,
        SHERB_NOSOUND, SHEmptyRecycleBinW, SHQUERYRBINFO, SHQueryRecycleBinW,
    };

    #[allow(
        clippy::unnecessary_wraps,
        reason = "same signature as the other facilities and the non-Windows stub"
    )]
    pub(super) fn shell_change_notify() -> io::Result<()> {
        // SAFETY: SHCNE_ASSOCCHANGED with SHCNF_IDLIST documents both item
        // pointers as null; the call has no other inputs.
        unsafe {
            SHChangeNotify(
                SHCNE_ASSOCCHANGED.cast_signed(),
                SHCNF_IDLIST,
                std::ptr::null(),
                std::ptr::null(),
            );
        }
        // SHChangeNotify reports no errors.
        Ok(())
    }

    /// `SHEmptyRecycleBinW` returns `E_UNEXPECTED` for an already empty bin,
    /// which is success for us.
    const E_UNEXPECTED: i32 = 0x8000_FFFF_u32.cast_signed();

    fn hresult(code: i32) -> io::Result<()> {
        if code >= 0 {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(code))
        }
    }

    pub(super) fn recycle_bin_size() -> io::Result<Option<u64>> {
        let mut info = SHQUERYRBINFO {
            cbSize: u32::try_from(size_of::<SHQUERYRBINFO>()).unwrap_or(u32::MAX),
            i64Size: 0,
            i64NumItems: 0,
        };
        // SAFETY: a null root asks for every drive; `info` is initialised
        // with its size and outlives the call.
        hresult(unsafe { SHQueryRecycleBinW(std::ptr::null(), &raw mut info) })?;
        if info.i64NumItems <= 0 {
            return Ok(None);
        }
        Ok(Some(u64::try_from(info.i64Size).unwrap_or(0)))
    }

    pub(super) fn empty_recycle_bin() -> io::Result<()> {
        // SAFETY: null window and root are documented values (no owner, all
        // drives); the flags suppress every confirmation, progress UI and sound.
        let code = unsafe {
            SHEmptyRecycleBinW(
                null_mut(),
                std::ptr::null(),
                SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
            )
        };
        if code == E_UNEXPECTED {
            return Ok(());
        }
        hresult(code)
    }

    pub(super) fn clipboard_has_content() -> bool {
        // SAFETY: takes no arguments and only reads clipboard state.
        unsafe { CountClipboardFormats() > 0 }
    }

    pub(super) fn empty_clipboard() -> io::Result<()> {
        let mut opened = false;
        for _ in 0..5 {
            // SAFETY: a null owner associates the clipboard with this task.
            if unsafe { OpenClipboard(null_mut()) } != 0 {
                opened = true;
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        if !opened {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: the clipboard is open by this thread.
        let emptied = unsafe { EmptyClipboard() };
        let error = (emptied == 0).then(io::Error::last_os_error);
        // SAFETY: closes the clipboard opened above.
        unsafe { CloseClipboard() };
        error.map_or(Ok(()), Err)
    }

    pub(super) fn flush_dns_cache() -> io::Result<()> {
        let name: Vec<u16> = "dnsapi.dll\0".encode_utf16().collect();
        // SAFETY: `name` is NUL-terminated; loading is restricted to System32.
        let module =
            unsafe { LoadLibraryExW(name.as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) };
        if module.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `module` is a loaded library and the name is NUL-terminated.
        let proc = unsafe { GetProcAddress(module, c"DnsFlushResolverCache".as_ptr().cast()) };
        let result = match proc {
            Some(function) => {
                // SAFETY: DnsFlushResolverCache takes no arguments and returns
                // a BOOL, which matches the FARPROC signature.
                let flushed = unsafe { function() };
                if flushed == 0 {
                    Err(io::Error::other(
                        "the DNS resolver cache could not be flushed",
                    ))
                } else {
                    Ok(())
                }
            }
            None => Err(io::Error::last_os_error()),
        };
        // SAFETY: releases the reference taken by LoadLibraryExW above.
        unsafe { FreeLibrary(module) };
        result
    }
}

#[cfg(not(windows))]
mod imp {
    use std::io;

    fn unsupported<T>() -> io::Result<T> {
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }

    pub(super) fn recycle_bin_size() -> io::Result<Option<u64>> {
        unsupported()
    }

    pub(super) fn empty_recycle_bin() -> io::Result<()> {
        unsupported()
    }

    pub(super) fn clipboard_has_content() -> bool {
        false
    }

    pub(super) fn empty_clipboard() -> io::Result<()> {
        unsupported()
    }

    pub(super) fn flush_dns_cache() -> io::Result<()> {
        unsupported()
    }

    pub(super) fn shell_change_notify() -> io::Result<()> {
        unsupported()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Probing is read-only, so it is safe on a developer machine. Cleaning is
    // exercised only in Windows Sandbox (scripts/sandbox).
    #[test]
    fn probes_never_fail_for_dns_and_clipboard() {
        assert_eq!(
            SystemNative.probe(NativeCommand::DnsCache).ok(),
            Some(Some(0))
        );
        assert!(SystemNative.probe(NativeCommand::Clipboard).is_ok());
    }

    #[cfg(windows)]
    #[test]
    fn recycle_bin_can_be_measured() {
        assert!(SystemNative.probe(NativeCommand::RecycleBin).is_ok());
    }
}
