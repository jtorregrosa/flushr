//! Running another tool's program under the guardrails of ADR 0012: an absolute path, an
//! argument array without a shell, no window, no input, a timeout, and the exit code as the
//! only answer.
//!
//! A release build runs elevated (ADR 0010), and a tool installed per user lives in a folder
//! that user can write. Such a program is never run with flushr's elevated token: it runs with
//! the desktop shell's token, which is the signed-in user's own, unelevated one, and that
//! user's environment. An unelevated flushr (dev builds) starts it directly.

use std::ffi::OsString;
use std::io;
use std::path::PathBuf;
use std::time::Duration;

/// One run of another tool's program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Program {
    /// What the item calls the tool in its messages (`uv`).
    pub(crate) name: &'static str,
    /// The executable, found at a fixed location, never through `PATH`.
    pub(crate) exe: PathBuf,
    /// Fixed arguments, passed as they are.
    pub(crate) args: Vec<OsString>,
    /// After this the program is ended and the run fails.
    pub(crate) timeout: Duration,
}

/// Runs programs; tests pass a fake.
pub(crate) trait Runner {
    /// Runs `program` to its end and returns its exit code.
    fn run(&self, program: &Program) -> io::Result<u32>;
}

/// Runs `program` through `runner`; any exit code but 0 is an error naming the tool.
pub(crate) fn run(runner: &dyn Runner, program: &Program) -> io::Result<()> {
    match runner.run(program) {
        Ok(0) => Ok(()),
        Ok(code) => Err(io::Error::other(format!(
            "{} exited with code {code}",
            program.name
        ))),
        Err(error) if error.kind() == io::ErrorKind::TimedOut => Err(io::Error::new(
            io::ErrorKind::TimedOut,
            format!("{} did not finish in time and was stopped", program.name),
        )),
        Err(error) => Err(error),
    }
}

/// The real runner: as the signed-in user when flushr is elevated, directly otherwise.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct System;

impl Runner for System {
    fn run(&self, program: &Program) -> io::Result<u32> {
        if !program.exe.is_absolute() || !program.exe.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("{} is not installed", program.name),
            ));
        }
        if super::elevation::is_elevated()? {
            imp::run_as_shell_user(program)
        } else {
            run_directly(program)
        }
    }
}

/// Starts `program` as a child of this unelevated process.
fn run_directly(program: &Program) -> io::Result<u32> {
    use std::process::{Command, Stdio};
    use std::time::Instant;

    let mut command = Command::new(&program.exe);
    command
        .args(&program.args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command.spawn()?;
    let deadline = Instant::now() + program.timeout;
    loop {
        if let Some(status) = child.try_wait()? {
            // A code that does not fit (a crash status) still reads as a failure.
            return Ok(status
                .code()
                .map_or(u32::MAX, |code| u32::try_from(code).unwrap_or(u32::MAX)));
        }
        if Instant::now() >= deadline {
            // flushr's own child: ending it is not killing another app.
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::from(io::ErrorKind::TimedOut));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The command line of `program`, quoted as `CommandLineToArgvW` reads it.
fn command_line(program: &Program) -> OsString {
    let mut line = OsString::new();
    for (index, part) in std::iter::once(program.exe.as_os_str())
        .chain(program.args.iter().map(OsString::as_os_str))
        .enumerate()
    {
        if index > 0 {
            line.push(" ");
        }
        line.push(quote(&part.to_string_lossy()));
    }
    line
}

/// Quotes one argument: backslashes are doubled only before a quote or the closing quote.
fn quote(argument: &str) -> String {
    if !argument.is_empty() && !argument.contains([' ', '\t', '"']) {
        return argument.to_owned();
    }
    let mut quoted = String::from('"');
    let mut backslashes = 0;
    for c in argument.chars() {
        match c {
            '\\' => backslashes += 1,
            '"' => {
                quoted.extend(std::iter::repeat_n('\\', backslashes * 2 + 1));
                quoted.push('"');
                backslashes = 0;
            }
            _ => {
                quoted.extend(std::iter::repeat_n('\\', backslashes));
                quoted.push(c);
                backslashes = 0;
            }
        }
    }
    quoted.extend(std::iter::repeat_n('\\', backslashes * 2));
    quoted.push('"');
    quoted
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod imp {
    use std::ffi::c_void;
    use std::io;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::{null, null_mut};

    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT};
    use windows_sys::Win32::Security::{
        DuplicateTokenEx, SecurityImpersonation, TOKEN_ADJUST_DEFAULT, TOKEN_ADJUST_SESSIONID,
        TOKEN_ASSIGN_PRIMARY, TOKEN_DUPLICATE, TOKEN_QUERY, TokenPrimary,
    };
    use windows_sys::Win32::System::Environment::{
        CreateEnvironmentBlock, DestroyEnvironmentBlock,
    };
    use windows_sys::Win32::System::Threading::{
        CREATE_NEW_CONSOLE, CREATE_UNICODE_ENVIRONMENT, CreateProcessWithTokenW,
        GetExitCodeProcess, OpenProcess, OpenProcessToken, PROCESS_INFORMATION,
        PROCESS_QUERY_LIMITED_INFORMATION, STARTF_USESHOWWINDOW, STARTUPINFOW, TerminateProcess,
        WaitForSingleObject,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetShellWindow, GetWindowThreadProcessId, SW_HIDE,
    };

    use super::{Program, command_line};

    /// Closes a handle when dropped.
    struct Owned(HANDLE);

    impl Drop for Owned {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: the handle was returned open by the call that created it and is
                // closed only here.
                unsafe { CloseHandle(self.0) };
            }
        }
    }

    /// The signed-in user's environment block, destroyed when dropped.
    struct Environment(*mut c_void);

    impl Drop for Environment {
        fn drop(&mut self) {
            // SAFETY: the block came from CreateEnvironmentBlock and is destroyed only here.
            unsafe { DestroyEnvironmentBlock(self.0) };
        }
    }

    fn check(result: i32) -> io::Result<()> {
        if result == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }

    /// A primary token copied from the desktop shell: the signed-in user, unelevated.
    fn shell_token() -> io::Result<Owned> {
        // SAFETY: no arguments; returns null when there is no shell.
        let shell = unsafe { GetShellWindow() };
        if shell.is_null() {
            return Err(io::Error::other(
                "no desktop shell to run the program as the signed-in user",
            ));
        }
        let mut pid = 0u32;
        // SAFETY: `shell` is a window handle and `pid` a valid out pointer.
        unsafe { GetWindowThreadProcessId(shell, &raw mut pid) };
        if pid == 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: plain call; a null handle is checked below.
        let process = Owned(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) });
        if process.0.is_null() {
            return Err(io::Error::last_os_error());
        }
        let mut token: HANDLE = null_mut();
        // SAFETY: `process` is open with query access; `token` is a valid out pointer.
        check(unsafe { OpenProcessToken(process.0, TOKEN_DUPLICATE, &raw mut token) })?;
        let token = Owned(token);
        let mut primary: HANDLE = null_mut();
        // SAFETY: `token` is open with TOKEN_DUPLICATE; `primary` is a valid out pointer.
        check(unsafe {
            DuplicateTokenEx(
                token.0,
                TOKEN_QUERY
                    | TOKEN_DUPLICATE
                    | TOKEN_ASSIGN_PRIMARY
                    | TOKEN_ADJUST_DEFAULT
                    | TOKEN_ADJUST_SESSIONID,
                null(),
                SecurityImpersonation,
                TokenPrimary,
                &raw mut primary,
            )
        })?;
        Ok(Owned(primary))
    }

    pub(super) fn run_as_shell_user(program: &Program) -> io::Result<u32> {
        let token = shell_token()?;
        let mut block: *mut c_void = null_mut();
        // SAFETY: `token` is a primary token with TOKEN_QUERY; `block` is a valid out pointer.
        check(unsafe { CreateEnvironmentBlock(&raw mut block, token.0, 0) })?;
        let environment = Environment(block);

        let exe: Vec<u16> = program.exe.as_os_str().encode_wide().chain([0]).collect();
        let mut line: Vec<u16> = command_line(program).encode_wide().chain([0]).collect();
        // SAFETY: STARTUPINFOW is a plain C struct; all-zero is its documented empty state.
        let mut startup: STARTUPINFOW = unsafe { std::mem::zeroed() };
        startup.cb = u32::try_from(size_of::<STARTUPINFOW>()).unwrap_or(u32::MAX);
        // A console program gets its own console, hidden: no window ever shows.
        startup.dwFlags = STARTF_USESHOWWINDOW;
        startup.wShowWindow = u16::try_from(SW_HIDE).unwrap_or(0);
        // SAFETY: PROCESS_INFORMATION is a plain C struct filled in by the call.
        let mut info: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
        // SAFETY: every pointer is valid for the call: `exe` and `line` are NUL-terminated
        // (`line` is mutable, as the call requires), the environment block is the user's
        // Unicode block, and `startup` and `info` live on this stack frame.
        check(unsafe {
            CreateProcessWithTokenW(
                token.0,
                0,
                exe.as_ptr(),
                line.as_mut_ptr(),
                CREATE_NEW_CONSOLE | CREATE_UNICODE_ENVIRONMENT,
                environment.0,
                null(),
                &raw const startup,
                &raw mut info,
            )
        })?;
        let process = Owned(info.hProcess);
        drop(Owned(info.hThread));

        let millis = u32::try_from(program.timeout.as_millis()).unwrap_or(u32::MAX - 1);
        // SAFETY: `process` is the open handle of the child just started.
        match unsafe { WaitForSingleObject(process.0, millis) } {
            WAIT_OBJECT_0 => {}
            WAIT_TIMEOUT => {
                // flushr's own child: ending it is not killing another app.
                // SAFETY: `process` is open with full access, as returned by the call.
                unsafe { TerminateProcess(process.0, 1) };
                return Err(io::Error::from(io::ErrorKind::TimedOut));
            }
            _ => return Err(io::Error::last_os_error()),
        }
        let mut code = 0u32;
        // SAFETY: `process` has ended; `code` is a valid out pointer.
        check(unsafe { GetExitCodeProcess(process.0, &raw mut code) })?;
        Ok(code)
    }
}

#[cfg(not(windows))]
mod imp {
    use std::io;

    use super::Program;

    pub(super) fn run_as_shell_user(_: &Program) -> io::Result<u32> {
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    struct Exits(io::Result<u32>);

    impl Runner for Exits {
        fn run(&self, _: &Program) -> io::Result<u32> {
            match &self.0 {
                Ok(code) => Ok(*code),
                Err(error) => Err(io::Error::from(error.kind())),
            }
        }
    }

    fn uv() -> Program {
        Program {
            name: "uv",
            exe: PathBuf::from(r"C:\Users\ana\.local\bin\uv.exe"),
            args: vec!["cache".into(), "prune".into()],
            timeout: Duration::from_secs(1),
        }
    }

    #[test]
    fn exit_codes_and_timeouts_name_the_tool() {
        assert!(run(&Exits(Ok(0)), &uv()).is_ok());
        assert_eq!(
            run(&Exits(Ok(2)), &uv()).unwrap_err().to_string(),
            "uv exited with code 2"
        );
        assert_eq!(
            run(&Exits(Err(io::Error::from(io::ErrorKind::TimedOut))), &uv())
                .unwrap_err()
                .to_string(),
            "uv did not finish in time and was stopped"
        );
    }

    #[test]
    fn arguments_are_quoted_as_windows_reads_them() {
        let program = Program {
            args: vec![
                "a b".into(),
                "plain".into(),
                r#"say "hi""#.into(),
                r"C:\x y\".into(),
            ],
            exe: PathBuf::from(r"C:\Program Files\t\t.exe"),
            ..uv()
        };
        assert_eq!(
            command_line(&program).to_string_lossy(),
            r#""C:\Program Files\t\t.exe" "a b" plain "say \"hi\"" "C:\x y\\""#
        );
        assert_eq!(quote(""), r#""""#);
    }

    #[test]
    fn a_missing_program_is_not_installed() {
        let error = System
            .run(&Program {
                exe: std::env::temp_dir().join("flushr-no-such-tool.exe"),
                ..uv()
            })
            .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        assert_eq!(error.to_string(), "uv is not installed");
    }

    #[cfg(windows)]
    #[test]
    fn runs_a_system_program_without_a_window_and_reads_its_exit_code() {
        // `where.exe` with a name it cannot find exits 1; with `/?` it exits 0.
        let system32 = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32");
        let program = |arg: &str| Program {
            name: "where",
            exe: system32.join("where.exe"),
            args: vec![arg.into()],
            timeout: Duration::from_secs(30),
        };
        assert_eq!(run_directly(&program("/?")).unwrap(), 0);
        assert_eq!(
            run_directly(&program("flushr-no-such-program-xyz")).unwrap(),
            1
        );
    }

    /// Only meaningful elevated (a release build, or an elevated terminal): run it with
    /// `cargo test -p flushr-clean -- --ignored` from an administrator prompt.
    #[cfg(windows)]
    #[test]
    #[ignore = "needs an elevated process"]
    fn runs_as_the_signed_in_user_when_elevated() {
        if !crate::os::elevation::is_elevated().unwrap() {
            return;
        }
        let system32 = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32");
        let program = |arg: &str| Program {
            name: "where",
            exe: system32.join("where.exe"),
            args: vec![arg.into()],
            timeout: Duration::from_secs(30),
        };
        assert_eq!(imp::run_as_shell_user(&program("/?")).unwrap(), 0);
        assert_eq!(
            imp::run_as_shell_user(&program("flushr-no-such-program-xyz")).unwrap(),
            1
        );
    }
}
