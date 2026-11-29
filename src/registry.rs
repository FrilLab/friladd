use serde::Deserialize;
use std::{collections::HashSet, fs, path::PathBuf};
use url::Url;

use crate::{downloader, registry_v2::RegistryV2};
use sha2::{Digest, Sha256};

pub const MAX_MANIFEST_BYTES: usize = 1024 * 1024;
pub(crate) const MAX_ITEMS: usize = 1_000;
pub(crate) const MAX_FILES_PER_ITEM: usize = 256;

#[derive(Clone, Debug)]
pub enum RegistrySource {
    Local {
        root: PathBuf,
    },
    Remote {
        manifest_url: Url,
    },
    PublicRemote {
        manifest_url: Url,
        approved_repository: crate::public_transport::ApprovedRepository,
        entry: Box<crate::public_directory::DirectoryEntry>,
    },
}

#[derive(Debug)]
pub struct LoadedRegistry {
    pub registry: Registry,
    pub source: RegistrySource,
    pub v2: Option<RegistryV2>,
    pub manifest_sha256: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Registry {
    pub schema_version: u32,
    pub name: String,
    pub items: Vec<RegistryItem>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegistryItem {
    pub name: String,
    pub description: String,
    pub files: Vec<RegistryFile>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegistryFile {
    pub source: String,
    pub target: String,
    pub sha256: String,
}

pub fn load_registry(location: &str) -> Result<LoadedRegistry, String> {
    load_registry_inner(location, None)
}

#[cfg(test)]
pub(crate) fn load_registry_with_test_root(
    location: &str,
    root: reqwest::Certificate,
) -> Result<LoadedRegistry, String> {
    load_registry_inner(location, Some(root))
}

fn load_registry_inner(
    location: &str,
    test_root: Option<reqwest::Certificate>,
) -> Result<LoadedRegistry, String> {
    let (bytes, source) = if location.contains("://") {
        let url = Url::parse(location).map_err(|_| "Invalid registry URL".to_string())?;
        if url.scheme() != "https"
            || url.host_str().is_none()
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err(
                "Remote registries must use an HTTPS URL without embedded credentials".to_string(),
            );
        }
        let (bytes, final_url) = match test_root {
            Some(root) => downloader::fetch_url_with_root(
                &url,
                MAX_MANIFEST_BYTES,
                "registry manifest",
                Some(root),
            )?,
            None => downloader::fetch_url(&url, MAX_MANIFEST_BYTES, "registry manifest")?,
        };
        (
            bytes,
            RegistrySource::Remote {
                manifest_url: final_url,
            },
        )
    } else {
        let manifest = canonical_local_manifest(location)?;
        let file = fs::File::open(&manifest)
            .map_err(|error| format!("Cannot open registry {}: {error}", manifest.display()))?;
        let bytes = downloader::read_bounded(file, MAX_MANIFEST_BYTES, "registry manifest")?;
        let root = manifest
            .parent()
            .ok_or_else(|| "Registry manifest has no parent directory".to_string())?
            .to_path_buf();
        (bytes, RegistrySource::Local { root })
    };

    parse_manifest_bytes(bytes, source, location)
}

pub fn load_public_registry(
    manifest_url: &str,
    bytes: Vec<u8>,
    approved_repository: crate::public_transport::ApprovedRepository,
    entry: crate::public_directory::DirectoryEntry,
) -> Result<LoadedRegistry, String> {
    if bytes.len() > MAX_MANIFEST_BYTES {
        return Err("Registry manifest exceeds the byte limit".into());
    }
    let manifest_url = approved_repository.validate_manifest_url(manifest_url)?;
    parse_manifest_bytes(
        bytes,
        RegistrySource::PublicRemote {
            manifest_url,
            approved_repository,
            entry: Box::new(entry),
        },
        "[curated public registry]",
    )
}

fn parse_manifest_bytes(
    bytes: Vec<u8>,
    source: RegistrySource,
    declared_location: &str,
) -> Result<LoadedRegistry, String> {
    let text = std::str::from_utf8(&bytes)
        .map_err(|_| "Registry manifest is not valid UTF-8".to_string())?;
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Header {
        schema_version: u32,
    }
    let header: Header = serde_json::from_str(text).map_err(|error| {
        format!(
            "Invalid registry manifest at line {}, column {}",
            error.line(),
            error.column()
        )
    })?;
    let (registry, v2) = if header.schema_version == 2 {
        if let RegistrySource::Remote { manifest_url }
        | RegistrySource::PublicRemote { manifest_url, .. } = &source
            && (manifest_url.query().is_some()
                || manifest_url.fragment().is_some()
                || Url::parse(declared_location)
                    .is_ok_and(|url| url.query().is_some() || url.fragment().is_some()))
        {
            return Err(
                "Registry v2 manifest locators must omit query strings and fragments".into(),
            );
        }
        let v2 = RegistryV2::parse(text)?;
        (v2.projection(), Some(v2))
    } else {
        (parse_registry(text)?, None)
    };
    Ok(LoadedRegistry {
        registry,
        source,
        v2,
        manifest_sha256: Sha256::digest(&bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>(),
    })
}

pub fn canonical_local_manifest(location: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(location);
    let metadata = fs::symlink_metadata(&path)
        .map_err(|error| format!("Cannot inspect registry {}: {error}", path.display()))?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err(format!(
            "Registry manifest must be a regular non-symlink file: {}",
            path.display()
        ));
    }
    fs::canonicalize(&path)
        .map_err(|error| format!("Cannot resolve registry {}: {error}", path.display()))
}

/// Return an operation-local cache key for a manifest locator without exposing it.
pub fn canonical_identity(location: &str) -> Result<String, String> {
    if location.contains("://") {
        let url = Url::parse(location).map_err(|_| "Invalid registry URL")?;
        if url.scheme() != "https"
            || url.host_str().is_none()
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err("Remote registries must use HTTPS without embedded credentials".into());
        }
        Ok(url.to_string())
    } else {
        Ok(canonical_local_manifest(location)?
            .into_os_string()
            .into_string()
            .map_err(|_| "Registry path is not UTF-8")?)
    }
}

pub fn display_location(location: &str) -> String {
    if !location.contains("://") {
        let mut printable = String::with_capacity(location.len());
        for c in location.chars() {
            if c.is_control() {
                printable.extend(c.escape_default());
            } else {
                printable.push(c);
            }
        }
        return printable;
    }
    url::Url::parse(location)
        .ok()
        .filter(|url| url.scheme() == "https" && url.host_str().is_some())
        .map_or_else(
            || "[invalid remote source]".into(),
            |url| {
                if !url.username().is_empty()
                    || url.password().is_some()
                    || url.query().is_some()
                    || url.fragment().is_some()
                {
                    format!("{}/[redacted]", url.origin().ascii_serialization())
                } else {
                    url.to_string()
                }
            },
        )
}

pub fn parse_registry(content: &str) -> Result<Registry, String> {
    if content.len() > MAX_MANIFEST_BYTES {
        return Err(format!(
            "Registry manifest exceeds the {} byte limit",
            MAX_MANIFEST_BYTES
        ));
    }
    let registry: Registry = serde_json::from_str(content)
        .map_err(|error| format!("Invalid registry manifest: {error}"))?;
    validate_registry(&registry)?;
    Ok(registry)
}

fn validate_registry(registry: &Registry) -> Result<(), String> {
    if registry.schema_version != 1 {
        return Err(format!(
            "Unsupported registry schema version: {}",
            registry.schema_version
        ));
    }
    validate_name(&registry.name, "registry")?;
    if registry.items.len() > MAX_ITEMS {
        return Err(format!("Registry contains more than {MAX_ITEMS} items"));
    }

    let mut item_names = HashSet::new();
    for item in &registry.items {
        validate_name(&item.name, "item")?;
        if !item_names.insert(item.name.to_ascii_lowercase()) {
            return Err(format!("Duplicate item name: {}", item.name));
        }
        if item.description.trim().is_empty() || item.description.len() > 1_024 {
            return Err(format!(
                "Item {} must have a description of 1 to 1024 bytes",
                item.name
            ));
        }
        if item.files.is_empty() || item.files.len() > MAX_FILES_PER_ITEM {
            return Err(format!(
                "Item {} must declare between 1 and {MAX_FILES_PER_ITEM} files",
                item.name
            ));
        }
        validate_targets(item.files.iter().map(|file| file.target.as_str()))?;
        for file in &item.files {
            validate_relative_path(&file.source, "source")?;
            if file.sha256.len() != 64 || !file.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(format!(
                    "Invalid SHA-256 digest for {}: expected 64 hexadecimal characters",
                    file.target
                ));
            }
        }
    }
    Ok(())
}

pub fn validate_targets<'a>(targets: impl IntoIterator<Item = &'a str>) -> Result<(), String> {
    let mut sorted = Vec::new();
    for target in targets {
        validate_relative_path(target, "target")?;
        if target.split('/').any(is_reserved_target_segment) {
            return Err(format!("Reserved target path: {target}"));
        }
        sorted.push((target.to_ascii_lowercase(), target));
    }
    // Comparing by segment keeps a file adjacent to its descendants and
    // groups paths that share a case-insensitive directory prefix.
    sorted.sort_unstable_by(|(a, _), (b, _)| a.split('/').cmp(b.split('/')));
    for pair in sorted.windows(2) {
        let [(_, a), (_, b)] = pair else {
            unreachable!()
        };
        let siblings = a
            .split('/')
            .zip(b.split('/'))
            .find(|(left, right)| left != right);
        if siblings.is_none_or(|(left, right)| left.eq_ignore_ascii_case(right)) {
            return Err(format!(
                "Duplicate destination or target path collision: {a} and {b}"
            ));
        }
    }
    Ok(())
}

fn is_reserved_target_segment(segment: &str) -> bool {
    let segment = segment.to_ascii_lowercase();
    matches!(
        segment.as_str(),
        ".git" | ".hg" | ".svn" | ".jj" | ".friladd" | ".friladd.json" | "friladd.lock.json"
    ) || segment.starts_with(".friladd-")
}

pub fn validate_relative_path(value: &str, field: &str) -> Result<String, String> {
    if value.is_empty()
        || value.starts_with('/')
        || value.starts_with('\\')
        || value.contains('\\')
        || value.contains(':')
    {
        return Err(format!(
            "Invalid {field} path: expected a relative slash-separated path"
        ));
    }
    let segments: Vec<&str> = value.split('/').collect();
    if segments.iter().any(|part| {
        part.is_empty()
            || *part == "."
            || *part == ".."
            || part.ends_with('.')
            || is_windows_reserved_name(part)
            || !part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
    }) {
        return Err(format!("Invalid {field} path: {value}"));
    }
    Ok(segments.join("/"))
}

fn is_windows_reserved_name(segment: &str) -> bool {
    let stem = segment
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ["COM", "LPT"].iter().any(|prefix| {
            stem.strip_prefix(prefix).is_some_and(|suffix| {
                suffix.len() == 1 && matches!(suffix.as_bytes()[0], b'1'..=b'9')
            })
        })
}

pub(crate) fn validate_name(name: &str, kind: &str) -> Result<(), String> {
    if name.is_empty() || name.len() > 128 || !name.is_ascii() {
        return Err(format!(
            "Invalid {kind} name: expected 1 to 128 ASCII characters"
        ));
    }
    let bytes = name.as_bytes();
    if !bytes[0].is_ascii_lowercase() && !bytes[0].is_ascii_digit() {
        return Err(format!("Invalid {kind} name: {name}"));
    }
    if !bytes.iter().all(|byte| {
        byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'_' | b'.')
    }) {
        return Err(format!("Invalid {kind} name: {name}"));
    }
    Ok(())
}

impl Registry {
    pub fn find(&self, name: &str) -> Option<&RegistryItem> {
        self.items.iter().find(|item| item.name == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASH: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    fn manifest(items: &str) -> String {
        format!(r#"{{"schemaVersion":1,"name":"local-dev","items":{items}}}"#)
    }

    fn item(files: &str) -> String {
        format!(r#"{{"name":"sample","description":"Sample item","files":{files}}}"#)
    }

    fn file(source: &str, target: &str, hash: &str) -> String {
        format!(r#"{{"source":"{source}","target":"{target}","sha256":"{hash}"}}"#)
    }

    #[test]
    fn parses_valid_manifest_and_finds_item() {
        let json = manifest(&format!(
            "[{}]",
            item(&format!("[{}]", file("src/a.tsx", "src/a.tsx", HASH)))
        ));
        let registry = parse_registry(&json).unwrap();
        assert_eq!(registry.name, "local-dev");
        assert!(registry.find("sample").is_some());
    }

    #[test]
    fn rejects_unsupported_schema_missing_fields_and_bad_json() {
        assert!(
            parse_registry(r#"{"schemaVersion":99,"name":"x","items":[]}"#)
                .unwrap_err()
                .contains("Unsupported")
        );
        assert!(parse_registry(r#"{"schemaVersion":1,"name":"x"}"#).is_err());
        assert!(parse_registry("{").is_err());
    }

    #[test]
    fn rejects_invalid_names_and_oversized_manifests() {
        let invalid_registry_name = manifest("[]").replace("local-dev", "Not Valid");
        assert!(
            parse_registry(&invalid_registry_name)
                .unwrap_err()
                .contains("registry name")
        );
        let invalid_item_name = manifest(&format!(
            "[{}]",
            item(&format!("[{}]", file("src/a.tsx", "src/a.tsx", HASH)))
                .replace("sample", "Bad-Name")
        ));
        assert!(
            parse_registry(&invalid_item_name)
                .unwrap_err()
                .contains("item name")
        );
        let oversized = " ".repeat(MAX_MANIFEST_BYTES + 1);
        assert!(
            parse_registry(&oversized)
                .unwrap_err()
                .contains("byte limit")
        );
    }

    #[test]
    fn rejects_duplicate_items_targets_and_invalid_digests() {
        let valid = file("a.tsx", "same.tsx", HASH);
        let duplicates = manifest(&format!(
            "[{},{}]",
            item(&format!("[{valid}]")),
            item(&format!("[{valid}]"))
        ));
        assert!(
            parse_registry(&duplicates)
                .unwrap_err()
                .contains("Duplicate item")
        );
        let two_targets = manifest(&format!(
            "[{}]",
            item(&format!("[{},{}]", valid, file("b.tsx", "SAME.tsx", HASH)))
        ));
        assert!(
            parse_registry(&two_targets)
                .unwrap_err()
                .contains("Duplicate destination")
        );
        let bad_hash = manifest(&format!(
            "[{}]",
            item(&format!("[{}]", file("a.tsx", "a.tsx", "xyz")))
        ));
        assert!(parse_registry(&bad_hash).unwrap_err().contains("SHA-256"));
    }

    #[test]
    fn rejects_absolute_traversal_windows_and_url_sources() {
        for path in [
            "/tmp/file",
            "../outside",
            "a/../../b",
            r"..\outside",
            r"C:\\file",
            r"\\server\\share",
            "https://example.com/a",
            "NUL.txt",
            "folder./file.tsx",
        ] {
            assert!(
                validate_relative_path(path, "source").is_err(),
                "accepted {path}"
            );
        }
    }
}
