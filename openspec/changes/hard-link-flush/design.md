## Context

The executor deletes the items of an option in parallel, grouped by folder. It measured freed bytes as `metadata.len()` of each deleted file. Windows reports a file's link count through `GetFileInformationByHandle` (`nNumberOfLinks`), along with its volume serial number and file index, which identify the file across all its links.

## Goals / Non-Goals

**Goals:**
- The receipt's freed bytes match what the disk gains when hard-linked files are deleted.
- Check, on a real elevated run, what unit tests cannot: the NTFS index on a live volume, the flush, and tools started as the signed-in user.

**Non-Goals:**
- Counting links across options in the scan (an option's estimate still ignores links held by another selected option). The flush tally spans the whole flush, so the freed bytes are right in that case too.

## Decisions

- **Read the link count before deleting, tally by file identity.** Reading the count after the deletion is impossible (the path is gone), and two parallel deletions of two links may both read 2 first. The tally keeps, per file, the first count read and how many links were deleted; the deletion that brings the deleted count to that number frees the size. A link whose count reads 1 frees its size directly. The tally is cleared at the start of each flush and survives poisoning (a panic elsewhere must not hide freed bytes).
- **One extra handle per deleted file.** The count is read with no data access and full sharing, so nothing is locked out. It is opened only for files the plan deletes, next to the deletion's own open.
- **Dry run trusts the plan for linked files.** All links still exist in a dry run, so the count cannot say which link would be last; the plan's item bytes (from the scan's link-aware estimate) can.
- **Sandbox with UAC on.** Windows Sandbox runs with UAC off, which makes every process elevated; like the elevation scenario, the first logon turns UAC on with "elevate without prompting" and restarts. A compiled C# stand-in replaces uv because the sandbox has no network and the point is how flushr starts it.

## Risks / Trade-offs

- [A file's links change between scan and flush] → the count is read at deletion time, so the freed bytes stay right; the scan estimate may differ, as for any file that changed.
- [NTFS reuses a file index after the last link is deleted] → only a file created by another program during the flush could take it, and its links would be counted against the old file's tally; this can only misplace one file's size within that flush.
