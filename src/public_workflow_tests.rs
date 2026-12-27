//! Community workflow against a controlled public directory.
//!
//! The directory endpoint is compiled in and has no runtime override. These tests re-run
//! the test binary as a CLI subprocess and replace only the HTTPS exchange, after URL
//! validation. Parsing, consent, planning, acquisition and transactions are unmodified.

use crate::public_transport::PUBLIC_DIRECTORY_URL;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
};
use url::Url;

const FIXTURE_DIR: &str = "FRILADD_TEST_PUBLIC_FIXTURE";
const CLI_ARGS: &str = "FRILADD_TEST_CLI_ARGS";
const OUTPUT_MARKER: &str = "--- friladd output ---\n";
const REQUEST_LOG: &str = "requests.log";
const REVISION: &str = "0123456789abcdef0123456789abcdef01234567";
const NEXT_REVISION: &str = "89abcdef0123456789abcdef0123456789abcdef";

pub(crate) fn fixture_response(url: &Url, max_bytes: usize) -> Option<Result<Vec<u8>, String>> {
    let root = PathBuf::from(env::var_os(FIXTURE_DIR)?);
    let mut log = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(root.join(REQUEST_LOG))
        .unwrap();
    writeln!(log, "{url}").unwrap();
    Some(match fs::read(response_path(&root, url.as_str())) {
        Ok(bytes) if bytes.len() <= max_bytes => Ok(bytes),
        Ok(_) => Err(format!(
            "Public response exceeds the {max_bytes} byte limit"
        )),
        Err(_) => Err("Public registry request failed".into()),
    })
}

fn response_path(root: &Path, url: &str) -> PathBuf {
    root.join(url.strip_prefix("https://").unwrap())
}

/// Subprocess entry point. It does nothing during a normal test run.
#[test]
fn cli_subprocess() {
    let Ok(args) = env::var(CLI_ARGS) else {
        return;
    };
    let args: Vec<String> = serde_json::from_str(&args).unwrap();
    print!("{OUTPUT_MARKER}");
    let code = match crate::cli::run_from(args) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("Error: {error}");
            2
        }
    };
    std::io::stdout().flush().unwrap();
    std::process::exit(code);
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

struct Run {
    code: i32,
    stdout: String,
    stderr: String,
    requests: Vec<String>,
}

impl Run {
    #[track_caller]
    fn succeeds(self) -> Self {
        assert_eq!(self.code, 0, "{}\n{}", self.stdout, self.stderr);
        assert!(self.stderr.is_empty(), "{}", self.stderr);
        self
    }

    #[track_caller]
    fn fails_with(self, message: &str) -> Self {
        assert_eq!(self.code, 2, "{}\n{}", self.stdout, self.stderr);
        assert!(self.stdout.is_empty(), "{}", self.stdout);
        assert!(self.stderr.contains(message), "{}", self.stderr);
        self
    }

    fn json(&self) -> Value {
        serde_json::from_str(&self.stdout).unwrap()
    }

    fn requested_artifact(&self) -> bool {
        self.requests.iter().any(|url| url.ends_with(".bin"))
    }
}

struct Provider {
    owner: &'static str,
    tier: &'static str,
    status: &'static str,
    revision: &'static str,
    digest: String,
}

/// A public directory, its providers, and one isolated consumer project.
struct World {
    temp: tempfile::TempDir,
    providers: BTreeMap<&'static str, Provider>,
}

impl World {
    /// `example-tools/widget` and the official `frilkit/panel` both depend on
    /// `other-assets/icon`, a second community provider.
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        for directory in ["public", "project", "config"] {
            fs::create_dir(temp.path().join(directory)).unwrap();
        }
        let mut world = Self {
            temp,
            providers: BTreeMap::new(),
        };
        world.publish(
            "other-assets",
            "other",
            "community",
            REVISION,
            "icon",
            "1.0.0",
            None,
        );
        world.publish_widget(REVISION, "1.0.0");
        let icon = world.icon_dependency();
        world.publish(
            "frilkit",
            "FrilLab",
            "official",
            REVISION,
            "panel",
            "1.0.0",
            Some(icon),
        );
        world
    }

    fn icon_dependency(&self) -> Value {
        json!({
            "providerId": "other-assets", "itemId": "icon", "version": "1.0.0",
            "manifestSha256": self.providers["other-assets"].digest
        })
    }

    fn publish_widget(&mut self, revision: &'static str, version: &str) {
        let icon = self.icon_dependency();
        self.publish(
            "example-tools",
            "example",
            "community",
            revision,
            "widget",
            version,
            Some(icon),
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn publish(
        &mut self,
        id: &'static str,
        owner: &'static str,
        tier: &'static str,
        revision: &'static str,
        item: &str,
        version: &str,
        dependency: Option<Value>,
    ) {
        let content = format!("{item} {version}");
        let manifest = json!({
            "schemaVersion": 2, "id": id, "name": id,
            "items": [{
                "id": item, "version": version, "kind": "component",
                "files": [{
                    "source": format!("{item}.bin"), "target": format!("vendor/{item}.bin"),
                    "sha256": sha256(content.as_bytes()), "size": content.len()
                }],
                "dependencies": dependency.into_iter().collect::<Vec<_>>()
            }]
        })
        .to_string();
        let base = format!("https://raw.githubusercontent.com/{owner}/{id}/{revision}");
        self.serve(&format!("{base}/registry.json"), manifest.as_bytes());
        self.serve(&format!("{base}/{item}.bin"), content.as_bytes());
        self.providers.insert(
            id,
            Provider {
                owner,
                tier,
                status: "active",
                revision,
                digest: sha256(manifest.as_bytes()),
            },
        );
        self.publish_directory();
    }

    fn set_status(&mut self, id: &str, status: &'static str) {
        self.providers.get_mut(id).unwrap().status = status;
        self.publish_directory();
    }

    fn publish_directory(&self) {
        let registries: Vec<_> = self
            .providers
            .iter()
            .map(|(id, provider)| {
                let Provider { owner, tier, status, revision, digest } = provider;
                json!({
                    "id": id, "displayName": id, "description": "Controlled fixture",
                    "registryUrl": format!("https://raw.githubusercontent.com/{owner}/{id}/{revision}/registry.json"),
                    "repository": format!("https://github.com/{owner}/{id}"),
                    "publisher": format!("github:{owner}"), "tier": tier, "status": status,
                    "reviewedRevision": revision, "manifestSha256": digest,
                    "review": {
                        "reviewedAt": "2026-12-01T00:00:00Z", "reviewer": "fixture", "notes": "fixture"
                    }
                })
            })
            .collect();
        let document = json!({ "schemaVersion": 1, "registries": registries });
        self.serve(PUBLIC_DIRECTORY_URL, document.to_string().as_bytes());
    }

    fn path(&self, name: &str) -> PathBuf {
        self.temp.path().join(name)
    }

    fn serve(&self, url: &str, bytes: &[u8]) {
        let path = response_path(&self.path("public"), url);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    fn run(&self, args: &[&str]) -> Run {
        let log = self.path("public").join(REQUEST_LOG);
        let _ = fs::remove_file(&log);
        let args: Vec<_> = std::iter::once("friladd")
            .chain(args.iter().copied())
            .collect();
        let output = Command::new(env::current_exe().unwrap())
            .args([
                "--exact",
                "public_workflow_tests::cli_subprocess",
                "--nocapture",
            ])
            .env(CLI_ARGS, serde_json::to_string(&args).unwrap())
            .env(FIXTURE_DIR, self.path("public"))
            .env("FRILADD_CONFIG_DIR", self.path("config"))
            .current_dir(self.path("project"))
            .output()
            .unwrap();
        let stdout = String::from_utf8(output.stdout).unwrap();
        Run {
            code: output.status.code().unwrap(),
            stdout: stdout.split_once(OUTPUT_MARKER).unwrap().1.to_owned(),
            stderr: String::from_utf8(output.stderr).unwrap(),
            requests: fs::read_to_string(log)
                .unwrap_or_default()
                .lines()
                .map(str::to_owned)
                .collect(),
        }
    }

    /// Every consumer file and its bytes, across the project and global configuration.
    fn state(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        fn collect(directory: &Path, state: &mut BTreeMap<PathBuf, Vec<u8>>) {
            for entry in fs::read_dir(directory).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    collect(&path, state);
                } else {
                    state.insert(path.clone(), fs::read(path).unwrap());
                }
            }
        }
        let mut state = BTreeMap::new();
        collect(&self.path("project"), &mut state);
        collect(&self.path("config"), &mut state);
        state
    }

    #[track_caller]
    fn rejects(&self, args: &[&str], message: &str) {
        let before = self.state();
        let run = self.run(args).fails_with(message);
        assert!(!run.requested_artifact(), "{:?}", run.requests);
        assert_eq!(self.state(), before);
    }

    fn vendored(&self, name: &str) -> Option<String> {
        fs::read_to_string(self.path("project").join("vendor").join(name)).ok()
    }
}

const TRUST_BOTH: [&str; 4] = [
    "--trust-community",
    "example-tools",
    "--trust-community",
    "other-assets",
];

fn with<'a>(command: &[&'a str], extra: &[&'a str]) -> Vec<&'a str> {
    [command, extra].concat()
}

#[test]
fn community_install_needs_consent_for_every_provider_in_the_graph() {
    let world = World::new();
    let discovered = world.run(&["registry", "discover", "--json"]).succeeds();
    assert_eq!(
        discovered.json()["data"]["registries"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert!(world.state().is_empty());

    for mode in [&[][..], &["--managed"], &["--dry-run"]] {
        let add = with(&["add", "example-tools/widget"], mode);
        world.rejects(&add, "--trust-community example-tools");
        world.rejects(
            &with(&add, &["--trust-community", "example-tools"]),
            "--trust-community other-assets",
        );
        world.rejects(
            &with(&add, &["--trust-community", "other-assets"]),
            "--trust-community example-tools",
        );
    }
    // Official approval does not extend to a community dependency.
    world.rejects(&["add", "frilkit/panel"], "--trust-community other-assets");

    world
        .run(&with(
            &["add", "example-tools/widget", "--dry-run"],
            &TRUST_BOTH,
        ))
        .succeeds();
    assert!(world.state().is_empty());

    world
        .run(&with(&["add", "example-tools/widget"], &TRUST_BOTH))
        .succeeds();
    assert_eq!(world.vendored("widget.bin").unwrap(), "widget 1.0.0");
    assert_eq!(world.vendored("icon.bin").unwrap(), "icon 1.0.0");
    assert_eq!(
        world.state().len(),
        2,
        "copy mode records no consent or state"
    );
}

#[test]
fn community_lifecycle_reauthorizes_restore_and_update() {
    let mut world = World::new();
    world
        .run(&with(
            &["add", "example-tools/widget", "--managed"],
            &TRUST_BOTH,
        ))
        .succeeds();
    let project = world.path("project");
    let locked = fs::read(project.join("friladd.lock.json")).unwrap();

    // Moving the directory to a new revision must not affect locked operations.
    world.publish_widget(NEXT_REVISION, "1.1.0");
    for offline in [&["installed"][..], &["status", "--check"]] {
        assert!(world.run(offline).succeeds().requests.is_empty());
    }

    fs::remove_file(project.join("vendor/widget.bin")).unwrap();
    fs::remove_file(project.join("vendor/icon.bin")).unwrap();
    world.rejects(&["restore"], "--trust-community");
    world.rejects(
        &["restore", "--trust-community", "example-tools"],
        "--trust-community other-assets",
    );
    let restored = world.run(&with(&["restore"], &TRUST_BOTH)).succeeds();
    assert!(
        !restored
            .requests
            .iter()
            .any(|url| url == PUBLIC_DIRECTORY_URL)
    );
    assert!(restored.requests.iter().all(|url| url.contains(REVISION)));
    assert_eq!(world.vendored("widget.bin").unwrap(), "widget 1.0.0");
    assert_eq!(fs::read(project.join("friladd.lock.json")).unwrap(), locked);

    world.rejects(&["update", "widget"], "--trust-community example-tools");
    world
        .run(&with(&["update", "widget"], &TRUST_BOTH))
        .succeeds();
    assert_eq!(world.vendored("widget.bin").unwrap(), "widget 1.1.0");

    let removed = world.run(&["remove", "widget"]).succeeds();
    assert!(removed.requests.is_empty());
    assert!(world.vendored("widget.bin").is_none());
}

#[test]
fn suspended_and_deprecated_providers_fail_closed_despite_consent() {
    for status in ["suspended", "deprecated"] {
        let mut world = World::new();
        world
            .run(&with(
                &["add", "example-tools/widget", "--managed"],
                &TRUST_BOTH,
            ))
            .succeeds();
        world.set_status("example-tools", status);
        world.rejects(&with(&["update", "widget"], &TRUST_BOTH), "refusing update");
        assert!(
            world
                .run(&["status", "--check"])
                .succeeds()
                .requests
                .is_empty()
        );
        fs::remove_file(world.path("project").join("vendor/widget.bin")).unwrap();
        world.run(&with(&["restore"], &TRUST_BOTH)).succeeds();

        let mut world = World::new();
        world.set_status("example-tools", status);
        world.rejects(
            &with(&["add", "example-tools/widget"], &TRUST_BOTH),
            "example-tools",
        );

        // A suspended dependency blocks its dependents.
        let mut world = World::new();
        world.set_status("other-assets", status);
        for item in ["example-tools/widget", "frilkit/panel"] {
            world.rejects(&with(&["add", item], &TRUST_BOTH), "other-assets");
        }
    }
}

#[test]
fn altered_or_unavailable_public_data_writes_nothing() {
    let world = World::new();
    let add = with(&["add", "example-tools/widget", "--managed"], &TRUST_BOTH);
    let base = format!("https://raw.githubusercontent.com/example/example-tools/{REVISION}");

    world.serve(&format!("{base}/widget.bin"), b"widget 6.6.6");
    let run = world.run(&add).fails_with("SHA-256 mismatch");
    assert!(run.requested_artifact());
    assert!(world.state().is_empty());

    world.serve(&format!("{base}/registry.json"), b"{}");
    world.rejects(&add, "reviewed SHA-256 digest");

    fs::remove_file(response_path(&world.path("public"), PUBLIC_DIRECTORY_URL)).unwrap();
    world.rejects(&add, "Public directory failed");
    world.rejects(&["registry", "discover"], "Public directory failed");
}
