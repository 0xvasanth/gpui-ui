//! Where registry data comes from: raw HTTP (users) or a local checkout (tests, e2e).

use std::path::PathBuf;

use anyhow::{Context, Result};

use crate::consts::{SUPPORTED_SCHEMA, TOOL_NAME};
use crate::schema::{Registry, Release, Releases};
use crate::validate::check_tag;

/// Upper bound for one HTTP request, so an unreachable host can't hang the CLI.
const REQUEST_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

pub trait Source {
    /// Whether `tag` selects a release. A local checkout has only its
    /// working tree and ignores it.
    fn supports_tags(&self) -> bool {
        true
    }
    fn releases(&self) -> Result<Releases>;
    fn registry(&self, tag: &str) -> Result<Registry>;
    fn file(&self, tag: &str, path: &str) -> Result<String>;
}

/// Fetches from `{base}/{tag}/{path}` (e.g. raw GitHub URLs). One agent
/// serves every request, so connections are reused across files.
pub struct HttpSource {
    pub base: String,
    agent: ureq::Agent,
}

impl HttpSource {
    pub fn new(base: &str) -> Self {
        HttpSource {
            base: base.to_string(),
            agent: ureq::Agent::config_builder()
                .timeout_global(Some(REQUEST_TIMEOUT))
                .build()
                .into(),
        }
    }

    pub fn url(&self, tag: &str, path: &str) -> String {
        format!("{}/{tag}/{path}", self.base.trim_end_matches('/'))
    }

    fn get(&self, tag: &str, path: &str) -> Result<String> {
        check_tag(tag)?;
        let url = self.url(tag, path);
        let mut resp = self.agent.get(&url).call().map_err(|e| match e {
            ureq::Error::StatusCode(code) => anyhow::Error::new(HttpStatus {
                url: url.clone(),
                code,
            }),
            other => anyhow::anyhow!("GET {url} failed: {other}"),
        })?;
        resp.body_mut()
            .read_to_string()
            .with_context(|| format!("reading response body from {url}"))
    }
}

/// An HTTP error status, kept as a type so callers can react to a 404.
#[derive(Debug)]
struct HttpStatus {
    url: String,
    code: u16,
}

impl std::fmt::Display for HttpStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "GET {} failed: HTTP status {}", self.url, self.code)
    }
}

impl std::error::Error for HttpStatus {}

impl Source for HttpSource {
    /// releases.json always lives on `main` (see the design spec); a 404
    /// there gets an error that says so.
    fn releases(&self) -> Result<Releases> {
        let body = self.get("main", "releases.json").map_err(|e| {
            match e.downcast_ref::<HttpStatus>() {
                Some(status) if status.code == 404 => anyhow::anyhow!(
                    "no releases.json on the `main` branch of {}; the registry must publish releases.json on `main`, or pass `--registry-version <tag>` to skip release discovery",
                    self.base.trim_end_matches('/')
                ),
                _ => e,
            }
        })?;
        serde_json_from(&body, &self.url("main", "releases.json"))
    }

    fn registry(&self, tag: &str) -> Result<Registry> {
        let body = self.get(tag, "registry.json")?;
        serde_json_from(&body, &self.url(tag, "registry.json"))
    }

    fn file(&self, tag: &str, path: &str) -> Result<String> {
        self.get(tag, path)
    }
}

/// Reads from a repo working tree; ignores `tag`.
pub struct DirSource {
    pub root: PathBuf,
}

impl DirSource {
    fn read(&self, path: &str) -> Result<String> {
        let full = self.root.join(path);
        std::fs::read_to_string(&full).with_context(|| format!("reading {}", full.display()))
    }
}

impl Source for DirSource {
    fn supports_tags(&self) -> bool {
        false
    }

    fn releases(&self) -> Result<Releases> {
        let reg = self.registry("local")?;
        Ok(Releases {
            schema: 1,
            releases: vec![Release {
                tag: "local".into(),
                version: reg.version,
                gpui: reg.gpui,
            }],
        })
    }

    fn registry(&self, _tag: &str) -> Result<Registry> {
        let body = self.read("registry.json")?;
        serde_json_from(&body, "registry.json")
    }

    fn file(&self, _tag: &str, path: &str) -> Result<String> {
        self.read(path)
    }
}

pub fn source_for(registry: &str) -> Box<dyn Source> {
    if registry.starts_with("http://") || registry.starts_with("https://") {
        Box::new(HttpSource::new(registry))
    } else {
        Box::new(DirSource {
            root: PathBuf::from(registry),
        })
    }
}

fn serde_json_from<T: serde::de::DeserializeOwned>(body: &str, origin: &str) -> Result<T> {
    let value: serde_json::Value =
        serde_json::from_str(body).with_context(|| format!("parsing {origin}"))?;
    check_schema(value.get("schema"), origin)?;
    serde_json::from_value(value).with_context(|| format!("parsing {origin}"))
}

/// Refuses a registry.json or releases.json whose `schema` this build
/// doesn't read: newer than [`SUPPORTED_SCHEMA`], or missing, 0 or not a
/// number. Checked before the rest is parsed, since serde would silently
/// ignore fields a newer format added.
fn check_schema(schema: Option<&serde_json::Value>, origin: &str) -> Result<()> {
    match schema.and_then(|s| s.as_u64()) {
        Some(n) if n > u64::from(SUPPORTED_SCHEMA) => anyhow::bail!(
            "this registry uses format v{n}; upgrade `{TOOL_NAME}` to use it ({origin})"
        ),
        Some(n) if n >= 1 => Ok(()),
        _ => anyhow::bail!(
            "{origin}: missing or invalid `schema`; expected a format version from 1 to {SUPPORTED_SCHEMA}"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    #[test]
    fn dir_source_reads_repo() {
        let src = DirSource { root: repo_root() };
        let reg = src.registry("anything").unwrap();
        assert!(reg.items.iter().any(|i| i.name == "button"));
        let body = src
            .file("anything", "crates/registry/src/components/button.rs")
            .unwrap();
        assert!(!body.is_empty());
    }

    #[test]
    fn dir_source_releases_is_synthetic_local() {
        let src = DirSource { root: repo_root() };
        let reg = src.registry("x").unwrap();
        let rels = src.releases().unwrap();
        assert_eq!(rels.schema, 1);
        assert_eq!(rels.releases.len(), 1);
        assert_eq!(rels.releases[0].tag, "local");
        assert_eq!(rels.releases[0].version, reg.version);
        assert_eq!(rels.releases[0].gpui, reg.gpui);
    }

    #[test]
    fn dir_source_missing_file_error_names_path() {
        let src = DirSource { root: repo_root() };
        let err = src.file("t", "no/such/file.rs").unwrap_err();
        assert!(format!("{err:#}").contains("no/such/file.rs"), "{err:#}");
    }

    #[test]
    fn http_url_building_with_and_without_trailing_slash() {
        for base in ["https://example.com/o/r", "https://example.com/o/r/"] {
            let s = HttpSource::new(base);
            assert_eq!(
                s.url("main", "releases.json"),
                "https://example.com/o/r/main/releases.json"
            );
            assert_eq!(
                s.url("v0.1.0", "crates/a/b.rs"),
                "https://example.com/o/r/v0.1.0/crates/a/b.rs"
            );
        }
    }

    #[test]
    fn source_for_dispatches_on_scheme() {
        // A path is a DirSource: reading the repo registry works.
        let root = repo_root();
        let s = source_for(root.to_str().unwrap());
        assert!(s.registry("t").is_ok());
        // An http URL is an HttpSource: its error mentions the URL (unroutable port 1).
        let s = source_for("http://127.0.0.1:1/x");
        let err = s.registry("t").unwrap_err();
        assert!(
            format!("{err:#}").contains("http://127.0.0.1:1/x/t/registry.json"),
            "{err:#}"
        );
    }

    /// Serves one request with `status_line` and an empty body; returns
    /// the base URL and the server thread.
    fn one_shot_server(status_line: &'static str) -> (String, std::thread::JoinHandle<()>) {
        serve_once(status_line, String::new())
    }

    /// Serves one request with `status_line` and `body`.
    fn serve_once(
        status_line: &'static str,
        body: String,
    ) -> (String, std::thread::JoinHandle<()>) {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut buf = [0u8; 1024];
            let _ = s.read(&mut buf);
            let response = format!(
                "{status_line}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            s.write_all(response.as_bytes()).unwrap();
        });
        (format!("http://{addr}"), server)
    }

    /// Accepts a single connection and answers `n` keep-alive requests on
    /// it; any further connection is refused. Returns the base URL.
    fn single_connection_server(n: usize) -> (String, std::thread::JoinHandle<usize>) {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            drop(listener);
            let mut served = 0;
            let mut pending = Vec::new();
            let mut buf = [0u8; 1024];
            while served < n {
                while !pending.windows(4).any(|w| w == b"\r\n\r\n") {
                    match s.read(&mut buf) {
                        Ok(0) | Err(_) => return served,
                        Ok(k) => pending.extend_from_slice(&buf[..k]),
                    }
                }
                let end = pending.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
                pending.drain(..end);
                s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok")
                    .unwrap();
                served += 1;
            }
            served
        });
        (format!("http://{addr}"), server)
    }

    #[test]
    fn requests_reuse_one_connection() {
        let (base, server) = single_connection_server(3);
        let source = HttpSource::new(&base);
        for path in ["a.rs", "b.rs", "c.rs"] {
            assert_eq!(source.file("v1", path).unwrap(), "ok", "{path}");
        }
        drop(source);
        assert_eq!(server.join().unwrap(), 3);
    }

    const REGISTRY_ITEMS: &str = r#""version": "0.1.0", "gpui": "0.3.0", "items": []"#;
    const RELEASES_ITEMS: &str = r#""releases": []"#;

    fn upgrade_message(n: u32) -> String {
        format!("this registry uses format v{n}; upgrade `ui` to use it")
    }

    #[test]
    fn dir_source_rejects_unsupported_schema() {
        let dir = tempfile::tempdir().unwrap();
        let src = DirSource {
            root: dir.path().to_path_buf(),
        };
        let write = |json: String| std::fs::write(dir.path().join("registry.json"), json).unwrap();

        write(format!(r#"{{"schema": 2, {REGISTRY_ITEMS}}}"#));
        let err = format!("{:#}", src.registry("t").unwrap_err());
        assert!(err.contains(&upgrade_message(2)), "{err}");
        // DirSource::releases is built from registry.json, so it fails too.
        let err = format!("{:#}", src.releases().unwrap_err());
        assert!(err.contains(&upgrade_message(2)), "{err}");

        for bad in [
            format!(r#"{{"schema": 0, {REGISTRY_ITEMS}}}"#),
            format!(r#"{{{REGISTRY_ITEMS}}}"#),
            format!(r#"{{"schema": "1", {REGISTRY_ITEMS}}}"#),
        ] {
            write(bad.clone());
            let err = format!("{:#}", src.registry("t").unwrap_err());
            assert!(
                err.contains("`schema`") && err.contains("registry.json"),
                "{bad}: {err}"
            );
        }

        write(format!(r#"{{"schema": 1, {REGISTRY_ITEMS}}}"#));
        assert_eq!(src.registry("t").unwrap().schema, 1);
    }

    #[test]
    fn http_source_refuses_unsafe_tags_without_a_request() {
        // Port 1 refuses connections: an error naming the tag shows no
        // request was attempted.
        let source = HttpSource::new("http://127.0.0.1:1/x");
        for tag in ["../../other/repo/main", "v1?x=1", "v1#x"] {
            let err = format!("{:#}", source.registry(tag).unwrap_err());
            assert!(err.contains("invalid registry version"), "{tag}: {err}");
            let err = format!("{:#}", source.file(tag, "a.rs").unwrap_err());
            assert!(err.contains("invalid registry version"), "{tag}: {err}");
        }
    }

    #[test]
    fn http_source_rejects_unsupported_schema() {
        let (base, server) = serve_once(
            "HTTP/1.1 200 OK",
            format!(r#"{{"schema": 3, {RELEASES_ITEMS}}}"#),
        );
        let err = format!("{:#}", HttpSource::new(&base).releases().unwrap_err());
        server.join().unwrap();
        assert!(err.contains(&upgrade_message(3)), "{err}");

        let (base, server) = serve_once(
            "HTTP/1.1 200 OK",
            format!(r#"{{"schema": 9, {REGISTRY_ITEMS}}}"#),
        );
        let err = format!("{:#}", HttpSource::new(&base).registry("v1").unwrap_err());
        server.join().unwrap();
        assert!(err.contains(&upgrade_message(9)), "{err}");

        let (base, server) = serve_once("HTTP/1.1 200 OK", format!(r#"{{{RELEASES_ITEMS}}}"#));
        let err = format!("{:#}", HttpSource::new(&base).releases().unwrap_err());
        server.join().unwrap();
        assert!(
            err.contains("`schema`") && err.contains("releases.json"),
            "{err}"
        );

        let (base, server) = serve_once(
            "HTTP/1.1 200 OK",
            format!(r#"{{"schema": 1, {RELEASES_ITEMS}}}"#),
        );
        let releases = HttpSource::new(&base).releases().unwrap();
        server.join().unwrap();
        assert_eq!(releases.schema, 1);
    }

    #[test]
    fn missing_releases_json_on_main_explains_what_to_do() {
        let (base, server) = one_shot_server("HTTP/1.1 404 Not Found");
        let err = HttpSource::new(&base).releases().unwrap_err();
        server.join().unwrap();
        assert_eq!(
            format!("{err:#}"),
            format!(
                "no releases.json on the `main` branch of {base}; the registry must publish releases.json on `main`, or pass `--registry-version <tag>` to skip release discovery"
            )
        );
    }

    #[test]
    fn other_releases_errors_keep_url_and_status() {
        let (base, server) = one_shot_server("HTTP/1.1 500 Internal Server Error");
        let err = HttpSource::new(&base).releases().unwrap_err();
        server.join().unwrap();
        let msg = format!("{err:#}");
        assert!(
            msg.contains(&format!("{base}/main/releases.json")) && msg.contains("500"),
            "{msg}"
        );
    }

    #[test]
    fn http_404_error_names_url_and_status() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut buf = [0u8; 1024];
            let _ = s.read(&mut buf);
            s.write_all(
                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            )
            .unwrap();
        });
        let base = format!("http://{addr}");
        let err = HttpSource::new(&base).registry("v9").unwrap_err();
        server.join().unwrap();
        let msg = format!("{err:#}");
        assert!(msg.contains(&format!("{base}/v9/registry.json")), "{msg}");
        assert!(msg.contains("404"), "{msg}");
    }
}
