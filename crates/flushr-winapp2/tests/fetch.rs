//! Downloads against a one-shot HTTP server on the loopback interface.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::thread::{self, JoinHandle};

use flushr_winapp2::MAX_FILE_BYTES;
use flushr_winapp2::fetch::{FetchError, fetch};

/// Serves one request with `status` and `body`, returning the URL to fetch.
fn serve(status: &'static str, body: Vec<u8>) -> (String, JoinHandle<()>) {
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
        // The client may hang up early (oversized bodies); write errors are expected then.
        let _ = stream.write_all(head.as_bytes());
        let _ = stream.write_all(&body);
    });
    (url, handle)
}

#[test]
fn downloads_text_from_this_machine() {
    let (url, server) = serve("200 OK", b"; Version: 1\r\n".to_vec());
    assert_eq!(fetch(&url).unwrap(), "; Version: 1\r\n");
    server.join().unwrap();
}

#[test]
fn error_statuses_are_reported() {
    let (url, server) = serve("404 Not Found", b"missing".to_vec());
    assert!(matches!(fetch(&url), Err(FetchError::Status(404))));
    server.join().unwrap();
}

#[test]
fn oversized_files_are_refused() {
    let (url, server) = serve("200 OK", vec![b'a'; MAX_FILE_BYTES + 1]);
    assert!(matches!(fetch(&url), Err(FetchError::TooLarge)));
    server.join().unwrap();
}

#[test]
fn binary_files_are_refused() {
    let (url, server) = serve("200 OK", vec![0xff, 0xfe, 0x00, 0x80]);
    assert!(matches!(fetch(&url), Err(FetchError::NotText)));
    server.join().unwrap();
}

#[test]
fn plain_http_elsewhere_is_refused_before_connecting() {
    assert!(matches!(
        fetch("http://example.com/Winapp2.ini"),
        Err(FetchError::InsecureUrl { .. })
    ));
}
