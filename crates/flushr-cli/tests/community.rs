//! `flushr community` against throwaway config and data folders and a one-shot HTTP
//! server on the loopback interface.
#![allow(clippy::expect_used)]

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Command, Output};
use std::thread::{self, JoinHandle};

const WINAPP2: &str = "; Version: 261205\r\n\
\r\n\
[Fixture Notes *]\r\n\
LangSecRef=3021\r\n\
FileKey1=%LocalAppData%\\FixtureNotes\\Cache|*.*\r\n";

struct Dirs {
    config: tempfile::TempDir,
    data: tempfile::TempDir,
}

impl Dirs {
    fn new() -> Self {
        Self {
            config: tempfile::tempdir().expect("tempdir"),
            data: tempfile::tempdir().expect("tempdir"),
        }
    }

    fn flushr(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_flushr"))
            .env("FLUSHR_CONFIG_DIR", self.config.path())
            .env("FLUSHR_DATA_DIR", self.data.path())
            .args(args)
            .output()
            .expect("flushr runs")
    }

    fn stored(&self) -> std::path::PathBuf {
        self.data.path().join("community").join("Winapp2.ini")
    }
}

/// Serves one request with `status` and `body`, returning the URL to download.
fn serve(status: &'static str, body: &'static str) -> (String, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!(
        "http://{}/Winapp2.ini",
        listener.local_addr().expect("addr")
    );
    let handle = thread::spawn(move || {
        let (stream, _) = listener.accept().expect("accept");
        let mut reader = BufReader::new(stream.try_clone().expect("clone"));
        let mut line = String::new();
        while reader.read_line(&mut line).is_ok_and(|n| n > 0) && line != "\r\n" {
            line.clear();
        }
        let mut stream = stream;
        let head = format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(head.as_bytes());
        let _ = stream.write_all(body.as_bytes());
    });
    (url, handle)
}

fn update(dirs: &Dirs, status: &'static str, body: &'static str) -> Output {
    let (url, server) = serve(status, body);
    let output = dirs.flushr(&["community", "update", "--url", &url]);
    server.join().expect("server");
    output
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn json(output: &Output) -> serde_json::Value {
    serde_json::from_slice(&output.stdout).expect("valid JSON")
}

fn has_source(output: &Output, id: &str) -> bool {
    json(output)["sources"]
        .as_array()
        .expect("sources")
        .iter()
        .any(|source| source["id"] == id)
}

#[test]
fn update_stores_the_file_once_and_status_describes_it() {
    let dirs = Dirs::new();
    let empty = dirs.flushr(&["community", "--json"]);
    assert_eq!(empty.status.code(), Some(0));
    assert_eq!(json(&empty)["stored"], serde_json::Value::Null);
    assert_eq!(json(&empty)["enabled"], false);

    let first = update(&dirs, "200 OK", WINAPP2);
    assert_eq!(first.status.code(), Some(0), "{}", text(&first.stderr));
    assert!(text(&first.stdout).starts_with("Updated to 261205 (1 sources)"));
    assert!(text(&first.stdout).contains("CC BY-SA 4.0"));
    assert!(dirs.stored().exists());

    let again = update(&dirs, "200 OK", WINAPP2);
    assert_eq!(again.status.code(), Some(0));
    assert_eq!(text(&again.stdout), "Already up to date (261205)\n");

    let status = dirs.flushr(&["community", "status", "--json"]);
    let stored = &json(&status)["stored"];
    assert_eq!(stored["version"], "261205");
    assert_eq!(stored["checkDue"], false);
    assert_eq!(
        json(&status)["attribution"],
        "Community cleaners from the winapp2 project, CC BY-SA 4.0"
    );
}

#[test]
fn failed_downloads_keep_the_stored_file() {
    let dirs = Dirs::new();
    assert_eq!(update(&dirs, "200 OK", WINAPP2).status.code(), Some(0));

    let missing = update(&dirs, "404 Not Found", "missing");
    assert_eq!(missing.status.code(), Some(1));
    assert!(text(&missing.stderr).contains("the stored file was kept"));

    let wrong = update(&dirs, "200 OK", "<html>not winapp2</html>");
    assert_eq!(wrong.status.code(), Some(1));
    let stored = std::fs::read_to_string(dirs.stored()).expect("stored file");
    assert_eq!(stored, WINAPP2);
}

#[test]
fn community_sources_follow_the_setting() {
    let dirs = Dirs::new();
    assert_eq!(update(&dirs, "200 OK", WINAPP2).status.code(), Some(0));
    let id = "winapp2_fixture_notes";

    let off = dirs.flushr(&["catalog", "--json"]);
    assert_eq!(off.status.code(), Some(0), "{}", text(&off.stderr));
    assert!(!has_source(&off, id));

    let set = dirs.flushr(&["settings", "set", "updates.community_cleaners", "true"]);
    assert_eq!(set.status.code(), Some(0));
    let on = dirs.flushr(&["catalog", "--json"]);
    assert_eq!(on.status.code(), Some(0), "{}", text(&on.stderr));
    assert!(has_source(&on, id));

    let scan = dirs.flushr(&["scan", "--json", "--cleaner", id]);
    assert_eq!(scan.status.code(), Some(0), "{}", text(&scan.stderr));

    let removed = dirs.flushr(&["community", "remove"]);
    assert_eq!(removed.status.code(), Some(0));
    assert!(!dirs.stored().exists());
    let gone = dirs.flushr(&["catalog", "--json"]);
    assert!(!has_source(&gone, id));
}

#[test]
fn removing_nothing_is_fine() {
    let dirs = Dirs::new();
    let removed = dirs.flushr(&["community", "remove"]);
    assert_eq!(removed.status.code(), Some(0), "{}", text(&removed.stderr));
    assert!(!Path::new(&dirs.stored()).exists());
}
