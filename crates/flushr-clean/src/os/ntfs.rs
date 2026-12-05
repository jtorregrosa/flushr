//! NTFS file records for the scanner's volume index (ADR 0010). [`SystemVolumes`] opens a
//! drive's volume and reads its master file table one record at a time through
//! `FSCTL_GET_NTFS_FILE_RECORD`, which goes through NTFS and its cache, so it sees the live
//! state and works on `BitLocker` volumes. It needs an elevated process; unelevated, every
//! volume reports `None` and the scanner walks folders.

use std::io;

use flushr_scan::{NtfsVolume, NtfsVolumes};

/// The real Windows volumes. Only the command-line and desktop hosts pass it in.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemVolumes;

impl NtfsVolumes for SystemVolumes {
    fn open(&self, letter: char) -> io::Result<Option<Box<dyn NtfsVolume>>> {
        if !letter.is_ascii_alphabetic() {
            return Ok(None);
        }
        imp::open(letter.to_ascii_uppercase())
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod imp {
    use std::fs::{File, OpenOptions};
    use std::io;
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;

    use flushr_scan::{NtfsVolume, RecordReader};
    use windows_sys::Win32::Foundation::{
        ERROR_INVALID_FUNCTION, ERROR_INVALID_PARAMETER, ERROR_NOT_SUPPORTED,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
    };
    use windows_sys::Win32::System::IO::DeviceIoControl;
    use windows_sys::Win32::System::Ioctl::{
        FSCTL_GET_NTFS_FILE_RECORD, FSCTL_GET_NTFS_VOLUME_DATA, NTFS_VOLUME_DATA_BUFFER,
    };

    const REF_MASK: u64 = 0x0000_FFFF_FFFF_FFFF;
    /// `NTFS_FILE_RECORD_OUTPUT_BUFFER`: reference number (8 bytes), length (4), record.
    const HEADER: usize = 12;

    fn open_volume(path: &str) -> io::Result<File> {
        OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
            .open(path)
    }

    pub(super) fn open(letter: char) -> io::Result<Option<Box<dyn NtfsVolume>>> {
        let path = format!(r"\\.\{letter}:");
        let file = match open_volume(&path) {
            Ok(file) => file,
            // Not elevated, or no such drive.
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::PermissionDenied | io::ErrorKind::NotFound
                ) =>
            {
                return Ok(None);
            }
            Err(error) => return Err(error),
        };
        let mut data = NTFS_VOLUME_DATA_BUFFER::default();
        let mut returned = 0u32;
        let size = u32::try_from(size_of::<NTFS_VOLUME_DATA_BUFFER>()).unwrap_or(u32::MAX);
        // SAFETY: `file` is an open volume handle; the output buffer is a
        // NTFS_VOLUME_DATA_BUFFER of `size` bytes that outlives the call, there is no input
        // buffer, and `returned` is a valid out pointer. The call is synchronous.
        let ok = unsafe {
            DeviceIoControl(
                file.as_raw_handle(),
                FSCTL_GET_NTFS_VOLUME_DATA,
                std::ptr::null(),
                0,
                (&raw mut data).cast(),
                size,
                &raw mut returned,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            let error = io::Error::last_os_error();
            // Not an NTFS volume.
            let not_ntfs = [
                ERROR_INVALID_FUNCTION,
                ERROR_NOT_SUPPORTED,
                ERROR_INVALID_PARAMETER,
            ]
            .iter()
            .any(|code| error.raw_os_error() == i32::try_from(*code).ok());
            return if not_ntfs { Ok(None) } else { Err(error) };
        }
        let record_size = usize::try_from(data.BytesPerFileRecordSegment)
            .ok()
            .filter(|size| *size >= 256)
            .ok_or_else(|| io::Error::other("unexpected file record size"))?;
        let valid = u64::try_from(data.MftValidDataLength).unwrap_or(0);
        Ok(Some(Box::new(Volume {
            path,
            record_size,
            record_count: valid / record_size as u64,
        })))
    }

    #[derive(Debug)]
    struct Volume {
        path: String,
        record_size: usize,
        record_count: u64,
    }

    impl NtfsVolume for Volume {
        fn record_size(&self) -> usize {
            self.record_size
        }

        fn record_count(&self) -> u64 {
            self.record_count
        }

        fn reader(&self) -> io::Result<Box<dyn RecordReader + '_>> {
            // A handle per reader: synchronous handles serialize their requests.
            Ok(Box::new(Reader {
                file: open_volume(&self.path)?,
                output: vec![0u8; HEADER + self.record_size],
            }))
        }
    }

    #[derive(Debug)]
    struct Reader {
        file: File,
        output: Vec<u8>,
    }

    impl RecordReader for Reader {
        fn read(&mut self, number: u64, record: &mut [u8]) -> io::Result<bool> {
            let input = i64::try_from(number)
                .map_err(|_| io::Error::other("record number out of range"))?
                .to_le_bytes();
            let mut returned = 0u32;
            let output_len = u32::try_from(self.output.len()).unwrap_or(u32::MAX);
            // SAFETY: `self.file` is an open volume handle; `input` is an 8-byte
            // NTFS_FILE_RECORD_INPUT_BUFFER and `self.output` a buffer of `output_len` bytes,
            // both alive for the call; `returned` is a valid out pointer. The call is
            // synchronous.
            let ok = unsafe {
                DeviceIoControl(
                    self.file.as_raw_handle(),
                    FSCTL_GET_NTFS_FILE_RECORD,
                    input.as_ptr().cast(),
                    8,
                    self.output.as_mut_ptr().cast(),
                    output_len,
                    &raw mut returned,
                    std::ptr::null_mut(),
                )
            };
            if ok == 0 {
                return Err(io::Error::last_os_error());
            }
            // The call returns the closest record in use at or below the one asked for.
            let header = self.output.get(..HEADER).unwrap_or_default();
            let (Some(got), Some(length)) = (
                header
                    .get(0..8)
                    .and_then(|b| b.try_into().ok())
                    .map(|b| u64::from_le_bytes(b) & REF_MASK),
                header
                    .get(8..12)
                    .and_then(|b| b.try_into().ok())
                    .map(u32::from_le_bytes)
                    .and_then(|length| usize::try_from(length).ok()),
            ) else {
                return Ok(false);
            };
            if got != number {
                return Ok(false);
            }
            let length = length.min(record.len());
            match self.output.get(HEADER..HEADER + length) {
                Some(bytes) => {
                    record[..length].copy_from_slice(bytes);
                    Ok(true)
                }
                None => Ok(false),
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use std::io;

    use flushr_scan::NtfsVolume;

    pub(super) fn open(_letter: char) -> io::Result<Option<Box<dyn NtfsVolume>>> {
        Ok(None)
    }
}
