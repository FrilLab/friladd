//! Deterministic mutation tests for parsers that read untrusted bytes.
//!
//! Every case must return normally. Accepted documents must still satisfy the path and
//! round-trip rules that the installer relies on. Failures print a seed to reproduce.

use friladd::{
    lockfile::{Content, Dependency, Item, Lock, OwnedFile, Provider},
    public_directory::PublicDirectory,
    registry_v2::{RegistryV2, TargetMap},
};
use serde_json::{Value, json};
use std::panic::{AssertUnwindSafe, catch_unwind};

const CASES: u64 = 20_000;

/// xorshift64*, which keeps cases reproducible without another dependency.
struct Random(u64);

impl Random {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_add(1).wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }

    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 33) as usize % limit
    }
}

fn hostile_value(random: &mut Random) -> Value {
    const STRINGS: &[&str] = &[
        "",
        ".",
        "..",
        "../outside",
        "a/../../b",
        "/etc/passwd",
        "C:\\Windows",
        "\\\\server\\share",
        "a\\b",
        "a//b",
        "a/",
        "con",
        "NUL.txt",
        "file.txt:stream",
        "name.",
        ".git/config",
        "SRC/.GIT/hooks",
        ".friladd/transaction",
        "friladd.lock.json",
        "line\nbreak",
        "\u{0}",
        "\u{1b}[31m",
        "\u{202e}txt",
        "é",
        "https://example.test/registry.json",
        "https://user:secret@example.test/a",
        "https://example.test/a?b#c",
        "http://example.test/a",
        "file:///etc/passwd",
        "file://server/share/a",
        "1.0.0",
        "99999999999999999999.0.0",
        "official",
        "suspended",
        "v1:",
        "v2:x",
    ];
    match random.below(8) {
        0 => Value::Null,
        1 => [json!(0), json!(1), json!(2), json!(-1), json!(u64::MAX)][random.below(5)].clone(),
        2 => json!([]),
        3 => json!({}),
        4 => json!("a".repeat([64, 129, 9000][random.below(3)])),
        _ => json!(STRINGS[random.below(STRINGS.len())]),
    }
}

/// Changes one node, chosen by walking down from the root.
fn mutate_value(value: &mut Value, random: &mut Random) {
    let descend = random.below(8) != 0;
    match value {
        Value::Object(map) if descend && !map.is_empty() => {
            let key = map.keys().nth(random.below(map.len())).unwrap().clone();
            match random.below(16) {
                0 => {
                    map.remove(&key);
                }
                1 => {
                    map.insert("unexpected".into(), hostile_value(random));
                }
                _ => mutate_value(&mut map[&key], random),
            }
        }
        Value::Array(items) if descend && !items.is_empty() => {
            let index = random.below(items.len());
            match random.below(12) {
                0 => {
                    items.remove(index);
                }
                1 => items.push(items[index].clone()),
                _ => mutate_value(&mut items[index], random),
            }
        }
        _ => *value = hostile_value(random),
    }
}

fn strings<'a>(value: &'a Value, found: &mut Vec<&'a str>) {
    match value {
        Value::String(text) => found.push(text),
        Value::Array(items) => items.iter().for_each(|item| strings(item, found)),
        Value::Object(map) => map.values().for_each(|item| strings(item, found)),
        _ => {}
    }
}

fn replace_string(value: &mut Value, from: &str, to: &Value) {
    match value {
        Value::String(text) if text == from => *value = to.clone(),
        Value::Array(items) => items
            .iter_mut()
            .for_each(|item| replace_string(item, from, to)),
        Value::Object(map) => map
            .values_mut()
            .for_each(|item| replace_string(item, from, to)),
        _ => {}
    }
}

/// Changes every copy of one string, so cross-field equality checks cannot mask
/// a missing check on the value itself.
fn mutate_string(value: &mut Value, random: &mut Random) {
    let mut found = Vec::new();
    strings(value, &mut found);
    if found.is_empty() {
        return;
    }
    let from = found[random.below(found.len())].to_owned();
    replace_string(value, &from, &hostile_value(random));
}

fn mutate_bytes(bytes: &mut Vec<u8>, random: &mut Random) {
    let index = random.below(bytes.len());
    match random.below(4) {
        0 => bytes.truncate(index),
        1 => bytes[index] ^= 1 << random.below(8),
        2 => bytes.insert(index, b"\"\\{}[],:\0\xff"[random.below(10)]),
        _ => {
            let end = (index + 1 + random.below(32)).min(bytes.len());
            let copy = bytes[index..end].to_vec();
            bytes.splice(index..index, copy);
        }
    }
}

/// Runs `check` on mutated documents. It returns whether the parser accepted the input.
fn run_cases(seeds: &[Value], check: impl Fn(&[u8]) -> bool) {
    let mut accepted = 0;
    for document in seeds {
        assert!(check(document.to_string().as_bytes()), "invalid seed");
    }
    for seed in 0..CASES {
        let mut random = Random::new(seed);
        let mut document = seeds[random.below(seeds.len())].clone();
        let mut bytes = if random.below(4) == 0 {
            document.to_string().into_bytes()
        } else {
            if random.below(2) == 0 {
                mutate_string(&mut document, &mut random);
            } else {
                for _ in 0..=random.below(3) {
                    mutate_value(&mut document, &mut random);
                }
            }
            document.to_string().into_bytes()
        };
        if random.below(4) == 0 {
            mutate_bytes(&mut bytes, &mut random);
        }
        match catch_unwind(AssertUnwindSafe(|| check(&bytes))) {
            Ok(valid) => accepted += u64::from(valid),
            Err(_) => panic!("seed {seed} failed: {}", String::from_utf8_lossy(&bytes)),
        }
    }
    // Guard against mutations that only ever reach the first validation step.
    assert!(
        accepted > CASES / 100,
        "only {accepted} cases were accepted"
    );
    assert!(accepted < CASES, "no mutation was rejected");
}

/// Restates the documented target rules independently of the production validator.
fn assert_safe_path(path: &str) {
    assert!(!path.is_empty() && path.is_ascii(), "{path:?}");
    assert!(
        !path.contains(['\\', ':', '\0']) && !path.chars().any(char::is_control),
        "{path:?}"
    );
    for segment in path.split('/') {
        let lower = segment.to_ascii_lowercase();
        assert!(!segment.is_empty() && !segment.ends_with('.'), "{path:?}");
        assert!(
            !matches!(
                lower.as_str(),
                ".git"
                    | ".hg"
                    | ".svn"
                    | ".jj"
                    | ".friladd"
                    | ".friladd.json"
                    | "friladd.lock.json"
            ) && !lower.starts_with(".friladd-"),
            "{path:?}"
        );
        assert!(
            !matches!(lower.split('.').next(), Some("con" | "nul" | "aux" | "prn")),
            "{path:?}"
        );
    }
}

fn sample_lock() -> Lock {
    let manifest = "https://example.test/registry.json";
    let digest = "a".repeat(64);
    let content = Content::of(b"asset");
    let item = |id: &str, dependencies| Item {
        provider_id: "v2:example".into(),
        item_id: id.into(),
        version: Some("1.0.0".into()),
        manifest_source: manifest.into(),
        manifest_sha256: digest.clone(),
        target_root: (id == "root").then(|| "vendor".into()),
        dependencies,
        files: vec![OwnedFile {
            source: format!("{id}.bin"),
            resolved_source: format!("https://example.test/{id}.bin"),
            declared_target: format!("{id}.bin"),
            target: if id == "root" {
                "vendor/root.bin".into()
            } else {
                format!("{id}.bin")
            },
            expected_sha256: content.sha256.clone(),
            installed: content.clone(),
        }],
    };
    Lock {
        schema_version: 1,
        providers: vec![Provider {
            provider_id: "v2:example".into(),
            declared_source: manifest.into(),
            resolved_source: manifest.into(),
            manifest_sha256: digest.clone(),
            public_identity: None,
        }],
        items: vec![
            item("leaf", Vec::new()),
            item(
                "root",
                vec![Dependency {
                    provider_id: "v2:example".into(),
                    item_id: "leaf".into(),
                    version: "1.0.0".into(),
                    manifest_sha256: digest.clone(),
                }],
            ),
        ],
    }
}

#[test]
fn mutated_locks_never_panic_or_admit_unsafe_targets() {
    let mut public = serde_json::to_value(sample_lock()).unwrap();
    let revision = "b".repeat(40);
    let url = format!("https://raw.githubusercontent.com/example/tools/{revision}/registry.json");
    public["providers"][0]["resolvedSource"] = json!(url);
    public["providers"][0]["publicIdentity"] = json!({
        "registryId": "tools", "publisher": "github:example", "tier": "community",
        "repository": "https://github.com/example/tools", "registryUrl": url,
        "reviewedRevision": revision, "manifestSha256": "a".repeat(64)
    });
    let seeds = [serde_json::to_value(sample_lock()).unwrap(), public];
    run_cases(&seeds, |bytes| {
        let Ok(lock) = Lock::parse(bytes) else {
            return false;
        };
        for file in lock.items.iter().flat_map(|item| &item.files) {
            assert_safe_path(&file.target);
            assert_eq!(file.expected_sha256, file.installed.sha256);
        }
        let encoded = lock.encode().unwrap();
        assert_eq!(Lock::parse(&encoded).unwrap(), lock);
        true
    });
}

#[test]
fn mutated_registry_manifests_never_panic_or_admit_unsafe_paths() {
    let seeds = [
        include_str!("../registry/examples/v2/assets/registry.json"),
        include_str!("../registry/examples/v2/components/registry.json"),
        include_str!("../registry/examples/v2/compositions/registry.json"),
    ]
    .map(|text| serde_json::from_str::<Value>(text).unwrap());
    run_cases(&seeds, |bytes| {
        let Ok(manifest) = std::str::from_utf8(bytes)
            .map_err(|error| error.to_string())
            .and_then(RegistryV2::parse)
        else {
            return false;
        };
        for item in &manifest.items {
            for target in item.files.iter().map(|file| &file.target) {
                assert_safe_path(target);
            }
            if let Ok(targets) = TargetMap::default().targets(item, Some("vendor")) {
                targets.iter().for_each(|target| assert_safe_path(target));
            }
        }
        let encoded = serde_json::to_string(&manifest).unwrap();
        RegistryV2::parse(&encoded).unwrap();
        true
    });
}

#[test]
fn mutated_target_maps_never_panic_or_admit_unsafe_roots() {
    let seeds = [json!({
        "schemaVersion": 1,
        "defaultRoot": "vendor",
        "kindRoots": { "component": "src/components", "asset": "public/assets" }
    })];
    run_cases(&seeds, |bytes| {
        let Ok(map) = TargetMap::parse(bytes) else {
            return false;
        };
        map.default_root
            .iter()
            .chain(map.kind_roots.values())
            .for_each(|root| assert_safe_path(root));
        true
    });
}

#[test]
fn mutated_public_directories_never_panic_or_escape_reviewed_provenance() {
    let entry = |id: &str, owner: &str, tier: &str| {
        let revision = "c".repeat(40);
        json!({
            "id": id, "displayName": "Provider", "description": "Reviewed components",
            "registryUrl": format!("https://raw.githubusercontent.com/{owner}/{id}/{revision}/registry.json"),
            "repository": format!("https://github.com/{owner}/{id}"),
            "publisher": format!("github:{owner}"), "tier": tier, "status": "active",
            "reviewedRevision": revision, "manifestSha256": "d".repeat(64),
            "review": {
                "reviewedAt": "2026-12-01T00:00:00Z", "reviewer": "maintainer", "notes": "Reviewed"
            }
        })
    };
    let seeds = [json!({
        "schemaVersion": 1,
        "registries": [entry("frilcraft", "FrilLab", "official"), entry("tools", "example", "community")]
    })];
    run_cases(&seeds, |bytes| {
        let Ok(directory) = PublicDirectory::parse(bytes) else {
            return false;
        };
        for entry in &directory.registries {
            let repository = entry
                .repository
                .strip_prefix("https://github.com/")
                .unwrap()
                .trim_end_matches(".git");
            assert!(entry.registry_url.starts_with(&format!(
                "https://raw.githubusercontent.com/{repository}/{}/",
                entry.reviewed_revision
            )));
            let official = format!("{:?}", entry.tier) == "Official";
            assert_eq!(official, repository.starts_with("FrilLab/"));
            assert_eq!(official, entry.id.starts_with("fril"));
        }
        true
    });
}
