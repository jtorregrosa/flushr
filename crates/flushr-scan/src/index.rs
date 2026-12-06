//! NTFS volume index: every entry of a volume, read from its master file table (MFT) once per
//! scan, so walks list folders from memory instead of opening each one.
//!
//! Reading file records needs an elevated process. The OS layer of `flushr-clean` supplies them
//! through [`NtfsVolumes`]; this module only parses them. A folder the index cannot place is
//! walked from the file system as before (see `search::list`).

use std::collections::HashSet;
use std::ffi::OsString;
use std::fmt::{self, Debug};
use std::io;
use std::path::{Component, Path, PathBuf, Prefix};
use std::time::{Duration, Instant};

use rayon::prelude::*;

use crate::model::{CancelToken, ItemKind};
use crate::search::{Found, HardLinks, Listing, path_key};

/// Opens NTFS volumes for reading their file records. Implemented by the OS layer of
/// `flushr-clean`; a scanner without it walks every folder.
pub trait NtfsVolumes: Send + Sync + Debug {
    /// Opens the volume of drive `letter` (`'C'`).
    ///
    /// # Errors
    ///
    /// `Ok(None)` when the drive is not NTFS or this process may not read its file records
    /// (it is not elevated); an error for anything else. Either way the drive is walked.
    fn open(&self, letter: char) -> io::Result<Option<Box<dyn NtfsVolume>>>;
}

/// One NTFS volume whose file records can be read.
pub trait NtfsVolume: Send + Sync + Debug {
    /// Bytes per file record (usually 1024).
    fn record_size(&self) -> usize;
    /// File records in use or not, as far as the MFT's valid data reaches.
    fn record_count(&self) -> u64;
    /// A reader for one thread.
    ///
    /// # Errors
    ///
    /// When the volume cannot be opened again.
    fn reader(&self) -> io::Result<Box<dyn RecordReader + '_>>;
}

/// Reads file records of one volume.
pub trait RecordReader {
    /// Reads file record `number` into `record` (at least `record_size` bytes long). `Ok(false)`
    /// when that record is not in use.
    ///
    /// # Errors
    ///
    /// When the record cannot be read.
    fn read(&mut self, number: u64, record: &mut [u8]) -> io::Result<bool>;
}

/// How a volume took part in a scan, for timings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VolumeOutcome {
    pub(crate) letter: char,
    pub(crate) elapsed: Duration,
    /// Names in the index and records that could not be read, or why the volume is walked.
    pub(crate) result: Result<(u64, u64), String>,
}

/// The indexes of one scan.
#[derive(Debug, Default)]
pub(crate) struct Indexes {
    volumes: Vec<VolumeIndex>,
}

impl Indexes {
    /// Indexes the volumes of `letters` one after another (each in parallel), reporting how
    /// each went. Volumes that cannot be indexed are left to the walk.
    pub(crate) fn build(
        source: &dyn NtfsVolumes,
        letters: impl IntoIterator<Item = char>,
        started: &mut dyn FnMut(char),
        cancel: &CancelToken,
    ) -> (Self, Vec<VolumeOutcome>) {
        let mut letters: Vec<char> = letters
            .into_iter()
            .map(|letter| letter.to_ascii_uppercase())
            .collect();
        letters.sort_unstable();
        letters.dedup();
        let mut indexes = Self::default();
        let mut outcomes = Vec::new();
        for letter in letters {
            if cancel.is_cancelled() {
                break;
            }
            started(letter);
            let clock = Instant::now();
            let result = match source.open(letter) {
                Ok(Some(volume)) => VolumeIndex::build(letter, volume.as_ref(), cancel)
                    .map_err(|error| error.to_string()),
                Ok(None) => Err("not NTFS, or not elevated".to_owned()),
                Err(error) => Err(error.to_string()),
            };
            let result = result.map(|index| {
                let counts = (index.names.len() as u64, index.unreadable);
                indexes.volumes.push(index);
                counts
            });
            outcomes.push(VolumeOutcome {
                letter,
                elapsed: clock.elapsed(),
                result,
            });
        }
        (indexes, outcomes)
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.volumes.is_empty()
    }

    /// Everything below `dir`, as `search::list_below` lists it, or `None` when no index can
    /// place `dir`.
    pub(crate) fn list_below(
        &self,
        dir: &Path,
        files_only: bool,
        skip: Option<&HashSet<String>>,
        cancel: &CancelToken,
    ) -> Option<Listing> {
        let letter = drive_letter(dir)?;
        let index = self.volumes.iter().find(|index| index.letter == letter)?;
        index.list_below(dir, files_only, skip, cancel)
    }
}

/// A folder of an indexed volume: which volume and which record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct IndexedDir {
    volume: usize,
    record: u32,
}

/// One entry of an indexed folder.
#[derive(Debug, Clone)]
pub(crate) struct IndexedChild {
    pub(crate) name: OsString,
    pub(crate) kind: ItemKind,
    /// Set for folders, to list them in turn.
    pub(crate) dir: Option<IndexedDir>,
}

impl Indexes {
    /// The folder `dir` in an index, or `None` when no index can place it.
    pub(crate) fn locate(&self, dir: &Path) -> Option<IndexedDir> {
        let letter = drive_letter(dir)?;
        let volume = self
            .volumes
            .iter()
            .position(|index| index.letter == letter)?;
        let record = self.volumes.get(volume)?.resolve(dir)?;
        Some(IndexedDir { volume, record })
    }

    /// The entries of an indexed folder (long names only): files, folders and links.
    pub(crate) fn children(&self, dir: IndexedDir) -> Vec<IndexedChild> {
        let Some(index) = self.volumes.get(dir.volume) else {
            return Vec::new();
        };
        index
            .children(dir.record)
            .iter()
            .filter(|name| !name.is_dos())
            .filter_map(|name| {
                let kind = match index.node(name.record).kind {
                    Kind::Dir => ItemKind::Dir,
                    Kind::File => ItemKind::File,
                    Kind::Link => ItemKind::Link,
                    Kind::Unused => return None,
                };
                Some(IndexedChild {
                    name: os_name(index.units(*name)),
                    kind,
                    dir: (kind == ItemKind::Dir).then_some(IndexedDir {
                        volume: dir.volume,
                        record: name.record,
                    }),
                })
            })
            .collect()
    }
}

/// The drive letter of `path` (`C:\x`, `\\?\C:\x`), upper-case.
pub(crate) fn drive_letter(path: &Path) -> Option<char> {
    match path.components().next()? {
        Component::Prefix(prefix) => match prefix.kind() {
            Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => {
                Some(char::from(letter).to_ascii_uppercase())
            }
            _ => None,
        },
        _ => None,
    }
}

// ------------------------------------------------------------------------------------------
// Records

const REF_MASK: u64 = 0x0000_FFFF_FFFF_FFFF;
/// The root folder's record.
const ROOT: u32 = 5;
/// Records below this are volume metafiles (`$MFT`, `$Extend`, ...).
const FIRST_USER_RECORD: u32 = 24;
/// Longest folder chain followed; a longer one means the records changed while being read.
const MAX_DEPTH: usize = 1024;

const ATTR_STANDARD_INFORMATION: u32 = 0x10;
const ATTR_FILE_NAME: u32 = 0x30;
const ATTR_DATA: u32 = 0x80;
const ATTR_REPARSE_POINT: u32 = 0xC0;
const ATTR_END: u32 = 0xFFFF_FFFF;
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
const REPARSE_TAG_NAME_SURROGATE: u32 = 0x2000_0000;
const NAMESPACE_DOS: u8 = 2;
/// The update sequence protects the last two bytes of every 512-byte stride.
const STRIDE: usize = 512;

const IN_USE: u8 = 1;
const DIR: u8 = 2;
const REPARSE: u8 = 4;
const SURROGATE: u8 = 8;

fn u16_at(bytes: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_le_bytes(
        bytes.get(offset..offset.checked_add(2)?)?.try_into().ok()?,
    ))
}

fn u32_at(bytes: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(offset..offset.checked_add(4)?)?.try_into().ok()?,
    ))
}

fn u64_at(bytes: &[u8], offset: usize) -> Option<u64> {
    Some(u64::from_le_bytes(
        bytes.get(offset..offset.checked_add(8)?)?.try_into().ok()?,
    ))
}

fn usize_at(bytes: &[u8], offset: usize) -> Option<usize> {
    usize::try_from(u32_at(bytes, offset)?).ok()
}

/// Restores the bytes the update sequence replaced at the end of each stride. A record that
/// was already restored is left as it is: the stored bytes are the original ones.
fn fixup(record: &mut [u8]) {
    let (Some(array), Some(count)) = (u16_at(record, 4), u16_at(record, 6)) else {
        return;
    };
    let (array, count) = (usize::from(array), usize::from(count));
    let Some(&[low, high]) = record.get(array..array + 2) else {
        return;
    };
    for stride in 1..count {
        let Some(&[a, b]) = record.get(array + 2 * stride..array + 2 * stride + 2) else {
            return;
        };
        let end = stride * STRIDE - 2;
        match record.get_mut(end..end + 2) {
            Some(tail) if tail == [low, high] => tail.copy_from_slice(&[a, b]),
            Some(_) => {}
            None => return,
        }
    }
}

/// What one record adds to its base record.
#[derive(Debug, Clone, Copy, Default)]
struct Update {
    flags: u8,
    bytes: Option<u64>,
}

/// A name of a record in its parent folder.
#[derive(Debug, Clone, Copy)]
struct Name {
    record: u32,
    parent: u32,
    /// Offset into the text of `chunk`.
    start: u32,
    /// UTF-16 length; [`DOS_NAME`] marks a short (8.3) name kept only to resolve paths.
    len: u16,
    chunk: u16,
}

const DOS_NAME: u16 = 0x8000;

impl Name {
    fn is_dos(self) -> bool {
        self.len & DOS_NAME != 0
    }

    fn units(self) -> usize {
        usize::from(self.len & !DOS_NAME)
    }
}

/// What one thread parsed.
#[derive(Debug, Default)]
struct Part {
    updates: Vec<(u32, Update)>,
    names: Vec<Name>,
    text: Vec<u16>,
    failed: u64,
}

/// Parses one file record into `part`.
fn parse_record(record: &mut [u8], number: u32, part: &mut Part) {
    if record.get(0..4) != Some(b"FILE".as_slice()) {
        return;
    }
    fixup(record);
    let record = &*record;
    let Some(flags) = u16_at(record, 0x16) else {
        return;
    };
    if flags & 1 == 0 {
        return;
    }
    let Some(base) = u64_at(record, 0x20).map(|base| base & REF_MASK) else {
        return;
    };
    let is_base = base == 0;
    let Ok(target) = u32::try_from(if is_base { u64::from(number) } else { base }) else {
        return;
    };
    let is_dir = flags & 2 != 0;
    let mut update = Update {
        flags: if is_base {
            IN_USE | if is_dir { DIR } else { 0 }
        } else {
            0
        },
        bytes: None,
    };
    let used = usize_at(record, 0x18).unwrap_or(0).min(record.len());
    let mut offset = usize::from(u16_at(record, 0x14).unwrap_or(0));
    while offset + 16 <= used {
        let (Some(kind), Some(length)) = (u32_at(record, offset), usize_at(record, offset + 4))
        else {
            break;
        };
        if kind == ATTR_END || length < 16 || offset + length > used {
            break;
        }
        let attribute = &record[offset..offset + length];
        let resident = attribute[8] == 0;
        let named = attribute[9] != 0;
        match kind {
            ATTR_STANDARD_INFORMATION
                if resident
                    && value(attribute).and_then(|v| u32_at(v, 0x20)).is_some_and(
                        |attributes| attributes & FILE_ATTRIBUTE_REPARSE_POINT != 0,
                    ) =>
            {
                update.flags |= REPARSE;
            }
            ATTR_FILE_NAME if resident => {
                if let Some(v) = value(attribute) {
                    file_name(v, target, is_base && is_dir, &mut update, part);
                }
            }
            ATTR_DATA if !named => {
                if resident {
                    update.bytes = usize_at(attribute, 0x10).map(|length| length as u64);
                } else if u64_at(attribute, 0x10) == Some(0) {
                    // The first extent carries the stream's sizes.
                    update.bytes = u64_at(attribute, 0x30);
                }
            }
            ATTR_REPARSE_POINT
                if resident
                    && value(attribute)
                        .and_then(|v| u32_at(v, 0))
                        .is_some_and(|tag| tag & REPARSE_TAG_NAME_SURROGATE != 0) =>
            {
                update.flags |= SURROGATE;
            }
            _ => {}
        }
        offset += length;
    }
    part.updates.push((target, update));
}

/// The value of a resident attribute.
fn value(attribute: &[u8]) -> Option<&[u8]> {
    let length = usize_at(attribute, 0x10)?;
    let offset = usize::from(u16_at(attribute, 0x14)?);
    attribute.get(offset..offset.checked_add(length)?)
}

/// Adds a `$FILE_NAME` value: the name (DOS-only names only for folders) and its reparse tag.
fn file_name(value: &[u8], record: u32, is_dir: bool, update: &mut Update, part: &mut Part) {
    let (Some(parent), Some(attributes), Some(tag), Some(&units), Some(&namespace)) = (
        u64_at(value, 0).map(|parent| parent & REF_MASK),
        u32_at(value, 0x38),
        u32_at(value, 0x3C),
        value.get(0x40),
        value.get(0x41),
    ) else {
        return;
    };
    if attributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 && tag & REPARSE_TAG_NAME_SURROGATE != 0 {
        update.flags |= SURROGATE;
    }
    let dos = namespace == NAMESPACE_DOS;
    if dos && !is_dir {
        return;
    }
    let (Ok(parent), Ok(start)) = (u32::try_from(parent), u32::try_from(part.text.len())) else {
        return;
    };
    let Some(name) = value.get(0x42..0x42 + 2 * usize::from(units)) else {
        return;
    };
    let (pairs, _) = name.as_chunks::<2>();
    part.text
        .extend(pairs.iter().map(|pair| u16::from_le_bytes(*pair)));
    part.names.push(Name {
        record,
        parent,
        start,
        len: u16::from(units) | if dos { DOS_NAME } else { 0 },
        chunk: 0,
    });
}

// ------------------------------------------------------------------------------------------
// Index

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Kind {
    #[default]
    Unused,
    File,
    Dir,
    Link,
}

#[derive(Debug, Clone, Copy, Default)]
struct Node {
    bytes: u64,
    kind: Kind,
    /// Long names of the record under a folder: its hard links.
    links: u16,
}

/// The entries of one volume: nodes by record number and names grouped by parent folder.
pub(crate) struct VolumeIndex {
    letter: char,
    nodes: Vec<Node>,
    /// Names grouped by parent: the children of record `r` are `names[starts[r]..starts[r + 1]]`.
    names: Vec<Name>,
    starts: Vec<u32>,
    /// UTF-16 name text, one chunk per parsing thread.
    text: Vec<Vec<u16>>,
    /// Records that could not be read; their entries are missing.
    unreadable: u64,
}

impl Debug for VolumeIndex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VolumeIndex")
            .field("letter", &self.letter)
            .field("records", &self.nodes.len())
            .field("names", &self.names.len())
            .finish_non_exhaustive()
    }
}

/// Records read by one parallel task.
const CHUNK: u32 = 1 << 16;

impl VolumeIndex {
    /// Reads every record of `volume` in parallel, one reader per worker.
    fn build(letter: char, volume: &dyn NtfsVolume, cancel: &CancelToken) -> io::Result<Self> {
        let total = u32::try_from(volume.record_count())
            .map_err(|_| io::Error::other("too many file records"))?;
        let size = volume.record_size();
        let parts: Vec<io::Result<Part>> = (0..total.div_ceil(CHUNK))
            .into_par_iter()
            .map_init(
                || (volume.reader(), vec![0u8; size]),
                |(reader, buffer), chunk| {
                    let reader = reader
                        .as_mut()
                        .map_err(|error| io::Error::new(error.kind(), error.to_string()))?;
                    let mut part = Part::default();
                    let first = chunk * CHUNK;
                    for number in first..total.min(first + CHUNK) {
                        if number % 4096 == 0 && cancel.is_cancelled() {
                            return Err(io::Error::from(io::ErrorKind::Interrupted));
                        }
                        match reader.read(u64::from(number), buffer) {
                            Ok(true) => parse_record(buffer, number, &mut part),
                            Ok(false) => {}
                            Err(_) => part.failed += 1,
                        }
                    }
                    Ok(part)
                },
            )
            .collect();
        let parts = parts.into_iter().collect::<io::Result<Vec<Part>>>()?;
        let failed: u64 = parts.iter().map(|part| part.failed).sum();
        if failed * 100 > u64::from(total) {
            return Err(io::Error::other(format!(
                "{failed} of {total} file records could not be read"
            )));
        }
        let mut index = Self::merge(letter, total, parts)?;
        index.unreadable = failed;
        Ok(index)
    }

    /// Joins what the threads parsed into nodes and names grouped by parent.
    fn merge(letter: char, total: u32, parts: Vec<Part>) -> io::Result<Self> {
        let records = total as usize;
        let mut flags = vec![0u8; records];
        let mut nodes = vec![Node::default(); records];
        let mut names = Vec::with_capacity(parts.iter().map(|part| part.names.len()).sum());
        let mut text = Vec::with_capacity(parts.len());
        for (chunk, part) in parts.into_iter().enumerate() {
            let chunk = u16::try_from(chunk).map_err(|_| io::Error::other("too many chunks"))?;
            for (record, update) in part.updates {
                let record = record as usize;
                if let (Some(flag), Some(node)) = (flags.get_mut(record), nodes.get_mut(record)) {
                    *flag |= update.flags;
                    if let Some(bytes) = update.bytes {
                        node.bytes = bytes;
                    }
                }
            }
            names.extend(part.names.into_iter().map(|name| Name { chunk, ..name }));
            text.push(part.text);
        }
        for (node, flag) in nodes.iter_mut().zip(flags) {
            node.kind = if flag & IN_USE == 0 {
                Kind::Unused
            } else if flag & REPARSE != 0 && flag & SURROGATE != 0 {
                Kind::Link
            } else if flag & DIR != 0 {
                Kind::Dir
            } else {
                Kind::File
            };
        }
        // Keep names of records in use, under a folder, that are not metafiles; group them by
        // parent (counting sort).
        let listed = |name: &Name| {
            let parent = nodes.get(name.parent as usize).map(|node| node.kind);
            let own = nodes.get(name.record as usize).map(|node| node.kind);
            name.record != name.parent
                && parent == Some(Kind::Dir)
                && own.is_some_and(|kind| kind != Kind::Unused)
                && !(name.parent == ROOT && name.record < FIRST_USER_RECORD)
        };
        let mut starts = vec![0u32; records + 1];
        let mut links = vec![0u16; records];
        for name in names.iter().filter(|name| listed(name)) {
            starts[name.parent as usize + 1] += 1;
            if !name.is_dos()
                && let Some(count) = links.get_mut(name.record as usize)
            {
                *count = count.saturating_add(1);
            }
        }
        for record in 0..records {
            starts[record + 1] += starts[record];
        }
        let mut next = starts.clone();
        let mut grouped = vec![
            Name {
                record: 0,
                parent: 0,
                start: 0,
                len: 0,
                chunk: 0
            };
            starts[records] as usize
        ];
        for name in names.into_iter().filter(|name| listed(name)) {
            let slot = &mut next[name.parent as usize];
            grouped[*slot as usize] = name;
            *slot += 1;
        }
        for (node, count) in nodes.iter_mut().zip(links) {
            node.links = count;
        }
        Ok(Self {
            letter,
            nodes,
            names: grouped,
            starts,
            text,
            unreadable: 0,
        })
    }

    fn children(&self, record: u32) -> &[Name] {
        let record = record as usize;
        match (self.starts.get(record), self.starts.get(record + 1)) {
            (Some(&start), Some(&end)) => self
                .names
                .get(start as usize..end as usize)
                .unwrap_or_default(),
            _ => &[],
        }
    }

    fn units(&self, name: Name) -> &[u16] {
        let start = name.start as usize;
        self.text
            .get(usize::from(name.chunk))
            .and_then(|text| text.get(start..start + name.units()))
            .unwrap_or_default()
    }

    fn node(&self, record: u32) -> Node {
        self.nodes.get(record as usize).copied().unwrap_or_default()
    }

    /// The record of folder `dir`, through long or short names, or `None` when a component is
    /// missing, is not a folder or is a link.
    fn resolve(&self, dir: &Path) -> Option<u32> {
        let mut record = ROOT;
        for component in dir.components() {
            match component {
                Component::Prefix(_) | Component::RootDir | Component::CurDir => {}
                Component::ParentDir => return None,
                Component::Normal(part) => {
                    let wanted = part.to_string_lossy().to_lowercase();
                    record = self
                        .children(record)
                        .iter()
                        .find(|name| {
                            String::from_utf16_lossy(self.units(**name)).to_lowercase() == wanted
                        })
                        .map(|name| name.record)?;
                    if self.node(record).kind != Kind::Dir {
                        return None;
                    }
                }
            }
        }
        Some(record)
    }

    fn list_below(
        &self,
        dir: &Path,
        files_only: bool,
        skip: Option<&HashSet<String>>,
        cancel: &CancelToken,
    ) -> Option<Listing> {
        let record = self.resolve(dir)?;
        self.below(record, dir, files_only, skip, cancel, 0)
    }

    /// Everything below folder `record` at `path`: files and links first, then each sub-folder's
    /// contents followed by the sub-folder, sub-folders in parallel (as `search::list_below`).
    fn below(
        &self,
        record: u32,
        path: &Path,
        files_only: bool,
        skip: Option<&HashSet<String>>,
        cancel: &CancelToken,
        depth: usize,
    ) -> Option<Listing> {
        if depth > MAX_DEPTH {
            return None;
        }
        let mut listing = Listing::default();
        let mut subdirs = Vec::new();
        for name in self.children(record) {
            if name.is_dos() {
                continue;
            }
            let node = self.node(name.record);
            let child = path.join(os_name(self.units(*name)));
            match node.kind {
                Kind::Dir => subdirs.push((name.record, child)),
                Kind::Link => listing.found.push(Found {
                    path: child,
                    kind: ItemKind::Link,
                    bytes: 0,
                    hard_links: None,
                }),
                Kind::File => listing.found.push(Found {
                    path: child,
                    kind: ItemKind::File,
                    bytes: node.bytes,
                    hard_links: (node.links > 1).then_some(HardLinks {
                        volume: self.letter,
                        record: name.record,
                        count: node.links,
                    }),
                }),
                Kind::Unused => {}
            }
        }
        if cancel.is_cancelled() {
            return Some(Listing::default());
        }
        let children: Vec<Option<Listing>> = subdirs
            .into_par_iter()
            .map(|(record, sub)| {
                if skip.is_some_and(|skip| skip.contains(&path_key(&sub))) {
                    return Some(Listing::default());
                }
                let mut child = self.below(record, &sub, files_only, skip, cancel, depth + 1)?;
                if !files_only {
                    child.found.push(Found {
                        path: sub,
                        kind: ItemKind::Dir,
                        bytes: 0,
                        hard_links: None,
                    });
                }
                Some(child)
            })
            .collect();
        for child in children {
            listing.found.extend(child?.found);
        }
        Some(listing)
    }
}

#[cfg(windows)]
fn os_name(units: &[u16]) -> OsString {
    use std::os::windows::ffi::OsStringExt;
    OsString::from_wide(units)
}

#[cfg(not(windows))]
fn os_name(units: &[u16]) -> OsString {
    OsString::from(String::from_utf16_lossy(units))
}

/// The drive letters of `roots`, sorted and without duplicates.
pub(crate) fn letters_of<'a>(roots: impl IntoIterator<Item = &'a PathBuf>) -> Vec<char> {
    let mut letters: Vec<char> = roots
        .into_iter()
        .filter_map(|root| drive_letter(root))
        .collect();
    letters.sort_unstable();
    letters.dedup();
    letters
}

#[cfg(test)]
#[allow(
    clippy::cast_possible_truncation,
    reason = "synthetic records are small and built by the tests themselves"
)]
pub(crate) mod fake {
    //! Synthetic NTFS records for tests.

    use std::collections::HashMap;
    use std::io;
    use std::sync::Mutex;

    use super::{NtfsVolume, NtfsVolumes, ROOT, RecordReader};

    pub(crate) const RECORD: usize = 1024;

    /// One entry of a fake volume.
    #[derive(Debug, Clone)]
    pub(crate) struct Entry {
        pub(crate) record: u32,
        pub(crate) parent: u32,
        pub(crate) name: String,
        pub(crate) short: Option<String>,
        pub(crate) dir: bool,
        pub(crate) bytes: u64,
        pub(crate) link: bool,
        /// Put the data size in an extension record.
        pub(crate) extension: Option<u32>,
        /// More hard links to the same record: parent and name.
        pub(crate) links: Vec<(u32, String)>,
    }

    impl Entry {
        pub(crate) fn file(record: u32, parent: u32, name: &str, bytes: u64) -> Self {
            Self {
                record,
                parent,
                name: name.to_owned(),
                short: None,
                dir: false,
                bytes,
                link: false,
                extension: None,
                links: Vec::new(),
            }
        }

        pub(crate) fn dir(record: u32, parent: u32, name: &str) -> Self {
            Self {
                dir: true,
                ..Self::file(record, parent, name, 0)
            }
        }
    }

    fn attribute(
        kind: u32,
        resident_value: Option<&[u8]>,
        non_resident_size: Option<u64>,
        name_len: u8,
    ) -> Vec<u8> {
        let mut attr = Vec::new();
        if let Some(value) = resident_value {
            let length = (0x18 + value.len()).div_ceil(8) * 8;
            attr.resize(length, 0);
            attr[0..4].copy_from_slice(&kind.to_le_bytes());
            attr[4..8].copy_from_slice(&(length as u32).to_le_bytes());
            attr[8] = 0;
            attr[9] = name_len;
            attr[0x10..0x14].copy_from_slice(&(value.len() as u32).to_le_bytes());
            attr[0x14..0x16].copy_from_slice(&0x18u16.to_le_bytes());
            attr[0x18..0x18 + value.len()].copy_from_slice(value);
        } else {
            attr.resize(0x48, 0);
            attr[0..4].copy_from_slice(&kind.to_le_bytes());
            attr[4..8].copy_from_slice(&0x48u32.to_le_bytes());
            attr[8] = 1;
            attr[9] = name_len;
            attr[0x30..0x38].copy_from_slice(&non_resident_size.unwrap_or(0).to_le_bytes());
        }
        attr
    }

    fn file_name(parent: u32, name: &str, namespace: u8, reparse_tag: Option<u32>) -> Vec<u8> {
        let units: Vec<u16> = name.encode_utf16().collect();
        let mut value = vec![0u8; 0x42 + units.len() * 2];
        value[0..8].copy_from_slice(&u64::from(parent).to_le_bytes());
        if let Some(tag) = reparse_tag {
            value[0x38..0x3C].copy_from_slice(&0x400u32.to_le_bytes());
            value[0x3C..0x40].copy_from_slice(&tag.to_le_bytes());
        }
        value[0x40] = units.len() as u8;
        value[0x41] = namespace;
        for (i, unit) in units.iter().enumerate() {
            value[0x42 + 2 * i..0x44 + 2 * i].copy_from_slice(&unit.to_le_bytes());
        }
        value
    }

    /// A file record with the given attributes, protected by an update sequence whose value
    /// lands at the end of each 512-byte stride.
    pub(crate) fn record(base: u32, dir: bool, attributes: &[Vec<u8>]) -> Vec<u8> {
        let mut record = vec![0u8; RECORD];
        record[0..4].copy_from_slice(b"FILE");
        record[4..6].copy_from_slice(&0x30u16.to_le_bytes()); // update sequence array
        record[6..8].copy_from_slice(&3u16.to_le_bytes()); // 1 + 2 strides
        record[0x14..0x16].copy_from_slice(&0x38u16.to_le_bytes()); // first attribute
        record[0x16..0x18].copy_from_slice(&(1u16 | if dir { 2 } else { 0 }).to_le_bytes());
        record[0x20..0x28].copy_from_slice(&u64::from(base).to_le_bytes());
        let mut offset = 0x38;
        for attr in attributes {
            record[offset..offset + attr.len()].copy_from_slice(attr);
            offset += attr.len();
        }
        record[offset..offset + 4].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        record[0x18..0x1C].copy_from_slice(&((offset + 8) as u32).to_le_bytes());
        // Protect: save the real stride ends in the array, write the sequence number there.
        let usn = [0xAB, 0xCD];
        record[0x30..0x32].copy_from_slice(&usn);
        for stride in 1..3 {
            let end = stride * 512 - 2;
            let saved = [record[end], record[end + 1]];
            record[0x30 + 2 * stride..0x32 + 2 * stride].copy_from_slice(&saved);
            record[end..end + 2].copy_from_slice(&usn);
        }
        record
    }

    /// The records of `entries` (plus the root folder) by number.
    pub(crate) fn records(entries: &[Entry]) -> HashMap<u32, Vec<u8>> {
        let mut out = HashMap::new();
        let root = record(
            0,
            true,
            &[attribute(
                0x30,
                Some(&file_name(ROOT, ".", 3, None)),
                None,
                0,
            )],
        );
        out.insert(ROOT, root);
        for entry in entries {
            let tag = entry.link.then_some(0xA000_0003u32); // junction
            let mut standard = vec![0u8; 0x48];
            if entry.link {
                standard[0x20..0x24].copy_from_slice(&0x400u32.to_le_bytes());
            }
            let mut attrs = vec![attribute(0x10, Some(&standard), None, 0)];
            let namespace = if entry.short.is_some() { 1 } else { 3 };
            attrs.push(attribute(
                0x30,
                Some(&file_name(entry.parent, &entry.name, namespace, tag)),
                None,
                0,
            ));
            if let Some(short) = &entry.short {
                attrs.push(attribute(
                    0x30,
                    Some(&file_name(entry.parent, short, 2, tag)),
                    None,
                    0,
                ));
            }
            for (parent, name) in &entry.links {
                attrs.push(attribute(
                    0x30,
                    Some(&file_name(*parent, name, 0, tag)),
                    None,
                    0,
                ));
            }
            let data = attribute(0x80, None, Some(entry.bytes), 0);
            match entry.extension {
                Some(number) => {
                    out.insert(number, record(entry.record, false, &[data]));
                }
                None if !entry.dir => attrs.push(data),
                None => {}
            }
            out.insert(entry.record, record(0, entry.dir, &attrs));
        }
        out
    }

    /// A volume made of synthetic records.
    #[derive(Debug)]
    pub(crate) struct FakeVolume {
        pub(crate) records: HashMap<u32, Vec<u8>>,
        pub(crate) count: u64,
        pub(crate) failing: bool,
    }

    impl NtfsVolume for FakeVolume {
        fn record_size(&self) -> usize {
            RECORD
        }
        fn record_count(&self) -> u64 {
            self.count
        }
        fn reader(&self) -> io::Result<Box<dyn RecordReader + '_>> {
            Ok(Box::new(FakeReader(self)))
        }
    }

    struct FakeReader<'a>(&'a FakeVolume);

    impl RecordReader for FakeReader<'_> {
        fn read(&mut self, number: u64, record: &mut [u8]) -> io::Result<bool> {
            if self.0.failing {
                return Err(io::Error::other("unreadable"));
            }
            match self.0.records.get(&(number as u32)) {
                Some(bytes) => {
                    record[..bytes.len()].copy_from_slice(bytes);
                    Ok(true)
                }
                None => Ok(false),
            }
        }
    }

    /// Records by number.
    pub(crate) type Records = HashMap<u32, Vec<u8>>;

    /// Volumes by drive letter, with whether every read fails.
    #[derive(Debug, Default)]
    pub(crate) struct FakeVolumes(pub(crate) Mutex<HashMap<char, (Records, bool)>>);

    impl NtfsVolumes for FakeVolumes {
        fn open(&self, letter: char) -> io::Result<Option<Box<dyn NtfsVolume>>> {
            let volumes = self.0.lock().map_err(|_| io::Error::other("poisoned"))?;
            Ok(volumes.get(&letter).map(|(records, failing)| {
                let count = u64::from(records.keys().max().copied().unwrap_or(0) + 1);
                Box::new(FakeVolume {
                    records: records.clone(),
                    count,
                    failing: *failing,
                }) as Box<dyn NtfsVolume>
            }))
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::fake::{Entry, FakeVolume, records};
    use super::*;

    fn index(entries: &[Entry]) -> VolumeIndex {
        let records = records(entries);
        let count = u64::from(records.keys().max().copied().unwrap_or(0) + 1);
        let volume = FakeVolume {
            records,
            count,
            failing: false,
        };
        VolumeIndex::build('C', &volume, &CancelToken::new()).unwrap()
    }

    /// `C:\T\a.txt` (10), `C:\T\sub\b.txt` (20), junction `C:\T\j`, `C:\T\big.bin` with its
    /// size in an extension record, and a metafile under the root.
    fn tree() -> Vec<Entry> {
        vec![
            Entry::file(3, ROOT, "$Volume", 0),
            Entry::dir(30, ROOT, "T"),
            Entry::file(31, 30, "a.txt", 10),
            Entry::dir(32, 30, "sub"),
            Entry::file(33, 32, "b.txt", 20),
            Entry {
                link: true,
                ..Entry::dir(34, 30, "j")
            },
            Entry {
                extension: Some(40),
                ..Entry::file(35, 30, "big.bin", 5_000_000_000)
            },
            Entry {
                short: Some("LONGFO~1".to_owned()),
                ..Entry::dir(36, ROOT, "Long folder name")
            },
            Entry::file(37, 36, "x.log", 7),
        ]
    }

    fn listed(listing: &Listing) -> Vec<(String, ItemKind, u64)> {
        listing
            .found
            .iter()
            .map(|f| (f.path.display().to_string(), f.kind, f.bytes))
            .collect()
    }

    #[test]
    fn hard_linked_files_carry_their_record_and_link_count() {
        let entries = vec![
            Entry::dir(30, ROOT, "T"),
            Entry::dir(31, 30, "store"),
            Entry::dir(32, 30, "project"),
            // Two long names, one short name: two links.
            Entry {
                short: Some("PACKAGE~1.JSO".to_owned()),
                links: vec![(32, "package.json".to_owned())],
                ..Entry::file(33, 31, "package.json", 100)
            },
            Entry::file(34, 31, "alone.js", 50),
        ];
        let index = index(&entries);
        let listing = index
            .list_below(Path::new(r"C:\T"), true, None, &CancelToken::new())
            .unwrap();
        let links = |path: &str| {
            listing
                .found
                .iter()
                .find(|found| found.path == Path::new(path))
                .map(|found| found.hard_links)
                .unwrap()
        };
        let both = Some(HardLinks {
            volume: 'C',
            record: 33,
            count: 2,
        });
        assert_eq!(links(r"C:\T\store\package.json"), both);
        assert_eq!(links(r"C:\T\project\package.json"), both);
        assert_eq!(links(r"C:\T\store\alone.js"), None);
        assert_eq!(listing.found.len(), 3, "the short name is not listed");
    }

    #[test]
    fn fixup_restores_stride_ends_and_is_idempotent() {
        let mut record = super::fake::record(0, false, &[]);
        assert_eq!(&record[510..512], &[0xAB, 0xCD]);
        fixup(&mut record);
        assert_eq!(&record[510..512], &[0, 0]);
        let fixed = record.clone();
        fixup(&mut record);
        assert_eq!(record, fixed);
    }

    #[test]
    fn listing_matches_the_walk_rules() {
        let index = index(&tree());
        let cancel = CancelToken::new();
        let all = index
            .list_below(Path::new(r"C:\T"), false, None, &cancel)
            .unwrap();
        let got = listed(&all);
        assert!(got.contains(&(r"C:\T\a.txt".into(), ItemKind::File, 10)));
        assert!(got.contains(&(r"C:\T\big.bin".into(), ItemKind::File, 5_000_000_000)));
        assert!(got.contains(&(r"C:\T\j".into(), ItemKind::Link, 0)));
        let b = got.iter().position(|e| e.0 == r"C:\T\sub\b.txt").unwrap();
        let sub = got.iter().position(|e| e.0 == r"C:\T\sub").unwrap();
        assert!(b < sub, "folders come after their contents");
        assert_eq!(got.len(), 5);

        let files = index
            .list_below(Path::new(r"C:\T"), true, None, &cancel)
            .unwrap();
        assert!(files.found.iter().all(|f| f.kind != ItemKind::Dir));
        assert_eq!(files.found.len(), 4);
    }

    #[test]
    fn links_and_files_cannot_be_walked_into() {
        let index = index(&tree());
        let cancel = CancelToken::new();
        assert!(
            index
                .list_below(Path::new(r"C:\T\j"), false, None, &cancel)
                .is_none()
        );
        assert!(
            index
                .list_below(Path::new(r"C:\T\a.txt"), false, None, &cancel)
                .is_none()
        );
        assert!(
            index
                .list_below(Path::new(r"C:\Missing"), false, None, &cancel)
                .is_none()
        );
    }

    #[test]
    fn folders_resolve_by_short_name_and_any_case() {
        let index = index(&tree());
        let cancel = CancelToken::new();
        let by_short = index
            .list_below(Path::new(r"C:\LONGFO~1"), false, None, &cancel)
            .unwrap();
        assert_eq!(
            listed(&by_short),
            [(r"C:\LONGFO~1\x.log".to_owned(), ItemKind::File, 7)]
        );
        let verbatim = index
            .list_below(Path::new(r"\\?\c:\long FOLDER name"), false, None, &cancel)
            .unwrap();
        assert_eq!(verbatim.found.len(), 1);
        // The root lists user entries only: no metafiles, no short names.
        let root = index
            .list_below(Path::new(r"C:\"), true, None, &cancel)
            .unwrap();
        let names = listed(&root);
        assert!(
            names
                .iter()
                .all(|(p, ..)| !p.contains("$Volume") && !p.contains('~'))
        );
    }

    #[test]
    fn skipped_folders_are_neither_listed_nor_descended() {
        let index = index(&tree());
        let skip: HashSet<String> = [path_key(Path::new(r"C:\T\sub"))].into();
        let listing = index
            .list_below(Path::new(r"C:\T"), false, Some(&skip), &CancelToken::new())
            .unwrap();
        assert!(listed(&listing).iter().all(|(p, ..)| !p.contains("sub")));
    }

    #[test]
    fn indexes_cover_their_drives_only_and_report_failures() {
        let volumes = fake::FakeVolumes::default();
        {
            let mut map = volumes.0.lock().unwrap();
            map.insert('C', (records(&tree()), false));
            map.insert('E', (records(&tree()), true));
        }
        let mut started = Vec::new();
        let (indexes, outcomes) = Indexes::build(
            &volumes,
            ['c', 'D', 'E', 'C'],
            &mut |letter| started.push(letter),
            &CancelToken::new(),
        );
        assert_eq!(started, ['C', 'D', 'E']);
        let results: Vec<(char, bool)> = outcomes
            .iter()
            .map(|o| (o.letter, o.result.is_ok()))
            .collect();
        assert_eq!(results, [('C', true), ('D', false), ('E', false)]);
        let cancel = CancelToken::new();
        assert!(
            indexes
                .list_below(Path::new(r"C:\T"), false, None, &cancel)
                .is_some()
        );
        assert!(
            indexes
                .list_below(Path::new(r"D:\T"), false, None, &cancel)
                .is_none()
        );
        assert!(
            indexes
                .list_below(Path::new(r"\\server\share\T"), false, None, &cancel)
                .is_none()
        );
    }
}
