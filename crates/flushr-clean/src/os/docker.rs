//! Docker objects, measured and pruned through the Docker Engine API (ADR 0012).
//!
//! flushr talks HTTP/1.1 to the engine's named pipe (`\\.\pipe\docker_engine`, Docker
//! Desktop's default) with no child process, no shell and no `PATH` lookup. Requests use API
//! version 1.44, the oldest version current engines accept, so the response shapes stay fixed.
//! Every request has a timeout. The engine computes what each prune frees; flushr only adds up
//! the objects that prune would remove.

use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use flushr_core::rules::NativeCommand;
use serde::Deserialize;

/// Docker Desktop's engine pipe on Windows.
const PIPE: &str = r"\\.\pipe\docker_engine";
/// The API version every request names.
const API: &str = "/v1.44";
/// Measuring can take a while with a large build cache.
const MEASURE_TIMEOUT: Duration = Duration::from_secs(60);
/// A prune of a large build cache or many images can take minutes.
const PRUNE_TIMEOUT: Duration = Duration::from_mins(30);
/// One scan asks once per option; the answer is reused for this long.
const DF_TTL: Duration = Duration::from_secs(30);
/// The label the engine puts on anonymous volumes.
const ANONYMOUS: &str = "com.docker.volume.anonymous";

/// What the engine answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Response {
    /// HTTP status code.
    pub status: u16,
    /// Decoded body.
    pub body: Vec<u8>,
}

/// A connection to the engine. The real one is [`Pipe`]; tests use fakes.
pub(crate) trait Engine: Sync {
    /// Sends one request without a body and returns the answer.
    ///
    /// # Errors
    ///
    /// `NotFound` when the engine is not running; any other I/O error or a timeout.
    fn request(&self, method: &str, path: &str, timeout: Duration) -> io::Result<Response>;
}

/// The engine's named pipe.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct Pipe;

impl Engine for Pipe {
    fn request(&self, method: &str, path: &str, timeout: Duration) -> io::Result<Response> {
        let request = format!(
            "{method} {path} HTTP/1.1\r\nHost: docker\r\nUser-Agent: flushr\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
        let (sender, receiver) = mpsc::channel();
        // A pipe read cannot time out, so the exchange runs on its own thread. On a timeout
        // that thread is left to finish when the engine answers; nothing waits for it.
        thread::Builder::new()
            .name("flushr-docker".to_owned())
            .spawn(move || {
                let _ = sender.send(exchange(&request));
            })?;
        let raw = receiver.recv_timeout(timeout).map_err(|_| {
            io::Error::new(io::ErrorKind::TimedOut, "Docker did not answer in time")
        })??;
        parse_response(&raw)
    }
}

/// Writes `request` to the pipe and reads until the engine closes it.
fn exchange(request: &str) -> io::Result<Vec<u8>> {
    let mut pipe = open_pipe()?;
    pipe.write_all(request.as_bytes())?;
    let mut raw = Vec::new();
    pipe.read_to_end(&mut raw)?;
    Ok(raw)
}

/// Opens the pipe, waiting briefly while every instance is busy.
fn open_pipe() -> io::Result<std::fs::File> {
    /// `ERROR_PIPE_BUSY`.
    const PIPE_BUSY: i32 = 231;
    let mut tries = 0;
    loop {
        match OpenOptions::new().read(true).write(true).open(PIPE) {
            Err(error) if error.raw_os_error() == Some(PIPE_BUSY) && tries < 20 => {
                tries += 1;
                thread::sleep(Duration::from_millis(50));
            }
            other => return other,
        }
    }
}

/// Splits a raw HTTP/1.1 response into status and body, decoding a chunked body.
pub(crate) fn parse_response(raw: &[u8]) -> io::Result<Response> {
    let bad = |what: &str| io::Error::new(io::ErrorKind::InvalidData, format!("Docker: {what}"));
    let end = find(raw, b"\r\n\r\n").ok_or_else(|| bad("incomplete response"))?;
    let head = std::str::from_utf8(&raw[..end]).map_err(|_| bad("unreadable headers"))?;
    let mut lines = head.split("\r\n");
    let status = lines
        .next()
        .and_then(|line| line.split(' ').nth(1))
        .and_then(|code| code.parse().ok())
        .ok_or_else(|| bad("no status line"))?;
    let mut chunked = false;
    let mut length = None;
    for line in lines {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        if name.eq_ignore_ascii_case("transfer-encoding") {
            chunked = value.eq_ignore_ascii_case("chunked");
        } else if name.eq_ignore_ascii_case("content-length") {
            length = value.parse::<usize>().ok();
        }
    }
    let rest = &raw[end + 4..];
    let body = if chunked {
        dechunk(rest).ok_or_else(|| bad("broken chunked body"))?
    } else if let Some(length) = length {
        rest.get(..length)
            .ok_or_else(|| bad("short body"))?
            .to_vec()
    } else {
        rest.to_vec()
    };
    Ok(Response { status, body })
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn dechunk(mut rest: &[u8]) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    loop {
        let line_end = find(rest, b"\r\n")?;
        let size_text = std::str::from_utf8(&rest[..line_end]).ok()?;
        let size_text = size_text.split(';').next()?.trim();
        let size = usize::from_str_radix(size_text, 16).ok()?;
        rest = &rest[line_end + 2..];
        if size == 0 {
            return Some(body);
        }
        body.extend_from_slice(rest.get(..size)?);
        rest = rest.get(size + 2..)?;
    }
}

/// The parts of `GET /system/df` flushr reads.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct DataUsage {
    #[serde(default)]
    images: Option<Vec<Image>>,
    #[serde(default)]
    volumes: Option<Vec<Volume>>,
    #[serde(default)]
    build_cache: Option<Vec<BuildRecord>>,
    #[serde(default)]
    containers: Option<Vec<Container>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Container {
    #[serde(default)]
    state: String,
    /// Bytes written in the container's own layer; absent when the engine did not compute it.
    #[serde(default)]
    size_rw: Option<i64>,
}

impl Container {
    /// The states a container prune removes: never `running`, `paused` or `restarting`.
    fn stopped(&self) -> bool {
        matches!(self.state.as_str(), "created" | "exited" | "dead")
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Image {
    #[serde(default)]
    repo_tags: Option<Vec<String>>,
    size: i64,
    #[serde(default)]
    shared_size: i64,
    #[serde(default)]
    containers: i64,
}

impl Image {
    /// No tag, or only `<none>:<none>`.
    fn dangling(&self) -> bool {
        self.repo_tags
            .as_ref()
            .is_none_or(|tags| tags.iter().all(|tag| tag == "<none>:<none>"))
    }

    /// The bytes no other image shares. A shared size the engine did not compute counts as 0.
    fn own_bytes(&self) -> u64 {
        u64::try_from(self.size - self.shared_size.max(0)).unwrap_or(0)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Volume {
    #[serde(default)]
    labels: Option<BTreeMap<String, String>>,
    #[serde(default)]
    usage_data: Option<VolumeUsage>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct VolumeUsage {
    size: i64,
    ref_count: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct BuildRecord {
    #[serde(default)]
    in_use: bool,
    #[serde(default)]
    shared: bool,
    #[serde(default)]
    size: i64,
}

impl DataUsage {
    /// What pruning `command` would free, as the engine counts it. `None` for commands that
    /// are not Docker's.
    pub(crate) fn reclaimable(&self, command: NativeCommand) -> Option<u64> {
        let positive = |value: i64| u64::try_from(value).unwrap_or(0);
        let images = |dangling: bool| {
            self.images
                .iter()
                .flatten()
                .filter(|image| image.containers == 0 && image.dangling() == dangling)
                .map(Image::own_bytes)
                .sum()
        };
        Some(match command {
            NativeCommand::DockerBuildCache => self
                .build_cache
                .iter()
                .flatten()
                .filter(|record| !record.in_use && !record.shared)
                .map(|record| positive(record.size))
                .sum(),
            NativeCommand::DockerDanglingImages => images(true),
            NativeCommand::DockerUnusedImages => images(false),
            NativeCommand::DockerAnonymousVolumes => self
                .volumes
                .iter()
                .flatten()
                .filter(|volume| {
                    volume
                        .labels
                        .as_ref()
                        .is_some_and(|labels| labels.contains_key(ANONYMOUS))
                })
                .filter_map(|volume| volume.usage_data.as_ref())
                .filter(|usage| usage.ref_count == 0)
                .map(|usage| positive(usage.size))
                .sum(),
            NativeCommand::DockerStoppedContainers => self
                .containers
                .iter()
                .flatten()
                .filter(|container| container.stopped())
                .map(|container| positive(container.size_rw.unwrap_or(0)))
                .sum(),
            NativeCommand::RecycleBin
            | NativeCommand::DnsCache
            | NativeCommand::Clipboard
            | NativeCommand::ShellChangeNotify
            | NativeCommand::DockerDisk
            | NativeCommand::WslDisks
            | NativeCommand::UvCachePrune => return None,
        })
    }
}

/// The request that prunes `command`'s objects. `None` for commands that are not Docker's.
pub(crate) fn prune_path(command: NativeCommand) -> Option<String> {
    // `{"dangling":["true"]}` and `{"dangling":["false"]}`, URL-encoded.
    const DANGLING: &str = "%7B%22dangling%22%3A%5B%22true%22%5D%7D";
    const ALL_UNUSED: &str = "%7B%22dangling%22%3A%5B%22false%22%5D%7D";
    let path = match command {
        NativeCommand::DockerBuildCache => "/build/prune?all=true".to_owned(),
        NativeCommand::DockerDanglingImages => format!("/images/prune?filters={DANGLING}"),
        // Every image no container uses; the dangling ones go too.
        NativeCommand::DockerUnusedImages => format!("/images/prune?filters={ALL_UNUSED}"),
        // Since API 1.42 a volume prune removes only anonymous volumes.
        NativeCommand::DockerAnonymousVolumes => "/volumes/prune".to_owned(),
        // Every container that is not running, as `docker container prune` does.
        NativeCommand::DockerStoppedContainers => "/containers/prune".to_owned(),
        NativeCommand::RecycleBin
        | NativeCommand::DnsCache
        | NativeCommand::Clipboard
        | NativeCommand::ShellChangeNotify
        | NativeCommand::DockerDisk
        | NativeCommand::WslDisks
        | NativeCommand::UvCachePrune => return None,
    };
    Some(format!("{API}{path}"))
}

/// The last measurement, shared by the probes of one scan and dropped after any prune.
static LAST: Mutex<Option<(Instant, DataUsage)>> = Mutex::new(None);

/// Reads `GET /system/df`, reusing an answer younger than [`DF_TTL`].
fn data_usage(engine: &dyn Engine) -> io::Result<DataUsage> {
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((at, usage)) = last.as_ref()
        && at.elapsed() < DF_TTL
    {
        return Ok(usage.clone());
    }
    let response = engine.request("GET", &format!("{API}/system/df"), MEASURE_TIMEOUT)?;
    let usage: DataUsage = serde_json::from_slice(&ok(response)?)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, format!("Docker: {error}")))?;
    *last = Some((Instant::now(), usage.clone()));
    Ok(usage)
}

/// Why nothing was measured or pruned while Docker Desktop runs with its engine stopped.
const ENGINE_STOPPED: &str = "Docker Desktop's engine is stopped";

/// The body of a 2xx answer; otherwise the engine's own message as the error.
fn ok(response: Response) -> io::Result<Vec<u8>> {
    #[derive(Deserialize)]
    struct Message {
        message: String,
    }
    if (200..300).contains(&response.status) {
        return Ok(response.body);
    }
    // Docker Desktop answers an empty 500 on its pipe while its engine is stopped (the app
    // runs, the VM does not).
    if response.status >= 500 && response.body.iter().all(u8::is_ascii_whitespace) {
        return Err(io::Error::other(ENGINE_STOPPED));
    }
    let message = serde_json::from_slice::<Message>(&response.body)
        .map_or_else(|_| format!("HTTP {}", response.status), |m| m.message);
    Err(io::Error::other(format!("Docker: {message}")))
}

/// Measures a Docker command: `Some(bytes)` when its prune would free something, `None` when
/// it would free nothing or Docker Desktop is not installed. An installed engine that is not
/// running is an error, so the scan says why nothing was measured.
pub(crate) fn probe(
    engine: &dyn Engine,
    command: NativeCommand,
    installed: bool,
) -> io::Result<Option<u64>> {
    match data_usage(engine) {
        Ok(usage) => Ok(usage.reclaimable(command).filter(|&bytes| bytes > 0)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            if installed {
                Err(io::Error::other("Docker Desktop is not running"))
            } else {
                Ok(None)
            }
        }
        Err(error) => Err(error),
    }
}

/// Prunes a Docker command's objects and returns the bytes the engine says it reclaimed, or
/// `None` when its answer does not say.
pub(crate) fn prune(engine: &dyn Engine, command: NativeCommand) -> io::Result<Option<u64>> {
    #[derive(Deserialize)]
    struct Pruned {
        #[serde(rename = "SpaceReclaimed")]
        space_reclaimed: Option<u64>,
    }
    let path = prune_path(command)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "not a Docker command"))?;
    let result = engine
        .request("POST", &path, PRUNE_TIMEOUT)
        .and_then(ok)
        .map(|body| {
            serde_json::from_slice::<Pruned>(&body)
                .ok()
                .and_then(|pruned| pruned.space_reclaimed)
        });
    *LAST.lock().unwrap_or_else(PoisonError::into_inner) = None;
    match result {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            Err(io::Error::other("Docker Desktop is not running"))
        }
        other => other,
    }
}

/// Whether Docker Desktop is installed in its default location.
pub(crate) fn installed() -> bool {
    std::env::var_os("ProgramFiles").is_some_and(|dir| {
        PathBuf::from(dir)
            .join("Docker")
            .join("Docker")
            .join("Docker Desktop.exe")
            .is_file()
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    /// The probes share [`LAST`], so tests that use it run one at a time.
    static SERIAL: Mutex<()> = Mutex::new(());

    #[derive(Default)]
    struct Fake {
        answer: Option<Response>,
        calls: Mutex<Vec<String>>,
    }

    impl Engine for Fake {
        fn request(&self, method: &str, path: &str, _: Duration) -> io::Result<Response> {
            self.calls.lock().unwrap().push(format!("{method} {path}"));
            self.answer
                .clone()
                .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
        }
    }

    fn answer(status: u16, body: &str) -> Fake {
        Fake {
            answer: Some(Response {
                status,
                body: body.as_bytes().to_vec(),
            }),
            ..Fake::default()
        }
    }

    const DF: &str = r#"{
        "LayersSize": 999,
        "Images": [
            {"RepoTags": ["app:1"], "Size": 1000, "SharedSize": 400, "Containers": 0},
            {"RepoTags": ["db:2"], "Size": 5000, "SharedSize": 0, "Containers": 1},
            {"RepoTags": ["<none>:<none>"], "Size": 300, "SharedSize": -1, "Containers": 0},
            {"RepoTags": [], "Size": 200, "SharedSize": 50, "Containers": 0},
            {"RepoTags": null, "Size": 70, "SharedSize": 0, "Containers": 2}
        ],
        "Containers": [
            {"Id": "c1", "State": "exited", "SizeRw": 120},
            {"Id": "c2", "State": "running", "SizeRw": 9000},
            {"Id": "c3", "State": "created", "SizeRw": 0},
            {"Id": "c4", "State": "paused", "SizeRw": 500},
            {"Id": "c5", "State": "dead"}
        ],
        "Volumes": [
            {"Name": "a1", "Labels": {"com.docker.volume.anonymous": ""}, "UsageData": {"Size": 64, "RefCount": 0}},
            {"Name": "a2", "Labels": {"com.docker.volume.anonymous": ""}, "UsageData": {"Size": 32, "RefCount": 1}},
            {"Name": "pgdata", "Labels": null, "UsageData": {"Size": 4096, "RefCount": 0}},
            {"Name": "a3", "Labels": {"com.docker.volume.anonymous": ""}, "UsageData": {"Size": -1, "RefCount": 0}}
        ],
        "BuildCache": [
            {"ID": "x", "InUse": false, "Shared": false, "Size": 700},
            {"ID": "y", "InUse": true, "Shared": false, "Size": 100},
            {"ID": "z", "InUse": false, "Shared": true, "Size": 51}
        ]
    }"#;

    #[test]
    fn measures_what_each_prune_removes() {
        let usage: DataUsage = serde_json::from_str(DF).unwrap();
        let of = |command| usage.reclaimable(command).unwrap();
        assert_eq!(of(NativeCommand::DockerBuildCache), 700);
        // Untagged and unused: 300 (shared size unknown) + 150.
        assert_eq!(of(NativeCommand::DockerDanglingImages), 450);
        // Tagged and unused: only `app:1`, minus what it shares.
        assert_eq!(of(NativeCommand::DockerUnusedImages), 600);
        // Named volumes and volumes in use are never counted.
        assert_eq!(of(NativeCommand::DockerAnonymousVolumes), 64);
        // Exited, created and dead containers; running and paused ones are kept.
        assert_eq!(of(NativeCommand::DockerStoppedContainers), 120);
        assert_eq!(usage.reclaimable(NativeCommand::RecycleBin), None);
    }

    #[test]
    fn empty_engine_has_nothing_to_free() {
        let usage: DataUsage = serde_json::from_str(r#"{"Images": null}"#).unwrap();
        assert_eq!(usage.reclaimable(NativeCommand::DockerBuildCache), Some(0));
    }

    #[test]
    fn prunes_use_the_pinned_api_and_never_named_volumes() {
        assert_eq!(
            prune_path(NativeCommand::DockerBuildCache).unwrap(),
            "/v1.44/build/prune?all=true"
        );
        assert_eq!(
            prune_path(NativeCommand::DockerDanglingImages).unwrap(),
            "/v1.44/images/prune?filters=%7B%22dangling%22%3A%5B%22true%22%5D%7D"
        );
        assert!(
            prune_path(NativeCommand::DockerUnusedImages)
                .unwrap()
                .ends_with("%22false%22%5D%7D")
        );
        let volumes = prune_path(NativeCommand::DockerAnonymousVolumes).unwrap();
        assert_eq!(volumes, "/v1.44/volumes/prune");
        assert!(!volumes.contains("all"));
        assert_eq!(
            prune_path(NativeCommand::DockerStoppedContainers).unwrap(),
            "/v1.44/containers/prune"
        );
        assert_eq!(prune_path(NativeCommand::Clipboard), None);
    }

    #[test]
    fn parses_length_and_chunked_bodies() {
        let plain =
            b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n{}";
        assert_eq!(
            parse_response(plain).unwrap(),
            Response {
                status: 200,
                body: b"{}".to_vec()
            }
        );
        let chunked =
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n4\r\n{\"a\"\r\n3;x=y\r\n:1}\r\n0\r\n\r\n";
        assert_eq!(parse_response(chunked).unwrap().body, b"{\"a\":1}".to_vec());
        let until_close = b"HTTP/1.0 404 Not Found\r\n\r\n{\"message\":\"page not found\"}";
        assert_eq!(parse_response(until_close).unwrap().status, 404);
        assert!(parse_response(b"HTTP/1.1 200 OK\r\n").is_err());
        assert!(
            parse_response(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nzz\r\n").is_err()
        );
    }

    #[test]
    fn a_stopped_engine_is_an_error_only_when_docker_is_installed() {
        let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
        *LAST.lock().unwrap() = None;
        let paused = answer(500, "");
        assert_eq!(
            probe(&paused, NativeCommand::DockerBuildCache, true)
                .unwrap_err()
                .to_string(),
            "Docker Desktop's engine is stopped"
        );
        let failed = answer(500, r#"{"message":"disk full"}"#);
        assert_eq!(
            prune(&failed, NativeCommand::DockerBuildCache)
                .unwrap_err()
                .to_string(),
            "Docker: disk full"
        );
        let stopped = Fake::default();
        let error = probe(&stopped, NativeCommand::DockerBuildCache, true).unwrap_err();
        assert_eq!(error.to_string(), "Docker Desktop is not running");
        assert_eq!(
            probe(&stopped, NativeCommand::DockerBuildCache, false).unwrap(),
            None
        );
    }

    #[test]
    fn one_measurement_serves_every_probe_and_a_prune_drops_it() {
        let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
        *LAST.lock().unwrap() = None;
        let engine = answer(200, DF);
        assert_eq!(
            probe(&engine, NativeCommand::DockerBuildCache, true).unwrap(),
            Some(700)
        );
        assert_eq!(
            probe(&engine, NativeCommand::DockerAnonymousVolumes, true).unwrap(),
            Some(64)
        );
        assert_eq!(
            engine.calls.lock().unwrap().as_slice(),
            ["GET /v1.44/system/df"]
        );

        // The df answer carries no `SpaceReclaimed`, so the planned bytes stand.
        assert_eq!(
            prune(&engine, NativeCommand::DockerDanglingImages).unwrap(),
            None
        );
        assert!(LAST.lock().unwrap().is_none());
        assert!(engine.calls.lock().unwrap()[1].starts_with("POST /v1.44/images/prune"));
    }

    #[test]
    fn a_prune_reports_what_the_engine_reclaimed() {
        let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
        let engine = answer(
            200,
            r#"{"ImagesDeleted":[{"Deleted":"sha256:1"}],"SpaceReclaimed":123456}"#,
        );
        assert_eq!(
            prune(&engine, NativeCommand::DockerUnusedImages).unwrap(),
            Some(123_456)
        );
        let empty = answer(200, r#"{"CachesDeleted":null,"SpaceReclaimed":0}"#);
        assert_eq!(
            prune(&empty, NativeCommand::DockerBuildCache).unwrap(),
            Some(0)
        );
    }

    #[test]
    fn engine_errors_carry_its_message() {
        let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
        *LAST.lock().unwrap() = None;
        let refused = answer(409, r#"{"message":"a prune operation is already running"}"#);
        let error = prune(&refused, NativeCommand::DockerBuildCache).unwrap_err();
        assert_eq!(
            error.to_string(),
            "Docker: a prune operation is already running"
        );
        let old = answer(400, "not json");
        assert_eq!(
            probe(&old, NativeCommand::DockerBuildCache, true)
                .unwrap_err()
                .to_string(),
            "Docker: HTTP 400"
        );
        let stopped = Fake::default();
        assert_eq!(
            prune(&stopped, NativeCommand::DockerBuildCache)
                .unwrap_err()
                .to_string(),
            "Docker Desktop is not running"
        );
    }
}
