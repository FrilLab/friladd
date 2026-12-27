<div align="center">

# FrilAdd

**Source distribution CLI with optional lifecycle management**

[![npm version](https://img.shields.io/npm/v/friladd?color=1388C9&label=npm)](https://www.npmjs.com/package/friladd)
[![npm downloads](https://img.shields.io/npm/dm/friladd?color=1388C9)](https://www.npmjs.com/package/friladd)
[![CI](https://github.com/FrilLab/friladd/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/FrilLab/friladd/actions/workflows/ci.yml?query=branch%3Amain)
[![CodeQL](https://github.com/FrilLab/friladd/actions/workflows/codeql.yml/badge.svg?branch=main)](https://github.com/FrilLab/friladd/actions/workflows/codeql.yml?query=branch%3Amain)
[![Node.js version](https://img.shields.io/node/v/friladd?color=1388C9)](https://www.npmjs.com/package/friladd)
[![MIT license](https://img.shields.io/npm/l/friladd?color=1388C9)](LICENSE)

[Quick start](#quick-start) · [CLI](#cli) · [Safety](#installation-safety) · [Registry format](docs/registry-format.md) · [Changelog](CHANGELOG.md) · [Contributing](CONTRIBUTING.md)

</div>

FrilAdd copies selected components, assets, animations, and their declared file dependencies into your project. Your project can build and run independently of FrilAdd.

```console
$ npx friladd add envelope-reveal
FrilAdd installation plan

Registry: frilcraft
Component: envelope-reveal
Project: /path/to/my-app

Files:
  + src/components/envelope-reveal/EnvelopeReveal.tsx
  + src/components/envelope-reveal/index.ts
  + src/components/envelope-reveal/LICENSE

3 file(s) planned.
Installed src/components/envelope-reveal/EnvelopeReveal.tsx
Installed src/components/envelope-reveal/index.ts
Installed src/components/envelope-reveal/LICENSE
```

## Quick start

[`friladd`](https://www.npmjs.com/package/friladd) is available on npm. It requires Node.js 18 or later and needs no installation or registry setup. From your project:

```sh
npx friladd search envelope
npx friladd info envelope-reveal
npx friladd add envelope-reveal
```

FrilAdd finds the official FrilCraft item through the curated public directory without registration. Install by exact ID or choose a provider directly with `npx friladd add frilcraft/envelope-reveal`. An explicit `--registry` or a configured default takes precedence for unqualified items. With neither, FrilAdd requires a unique exact match among active official providers and prints qualified install commands if several match.

A successful default install leaves only the declared files and directories in a clean project. To opt into status, update, remove and exact restore, run the managed example in a fresh project:

```sh
npx friladd add envelope-reveal --managed
npx friladd status
```

`friladd` is the canonical npm package and sole CLI executable. For a global installation use `npm install -g friladd`.

### Copy or managed

| | Default copy | `--managed` |
| --- | --- | --- |
| Command | `npx friladd add ITEM` | `npx friladd add ITEM --managed` |
| Digest check before writing | Yes | Yes |
| Overwrites existing unmanaged files | Never | Never |
| Project metadata | None in a clean project | `friladd.lock.json` and `.friladd/` |
| `status`, `update`, `remove`, `restore` | Not tracked | Supported |

### Supported platforms

| Platform | Architecture |
| --- | --- |
| macOS | ARM64, x64 |
| Linux | x64 |
| Windows | x64 |

## What it does

- Lists items in a selected local or HTTPS registry, including registered aliases.
- Registers independent project or global registries and resolves a configured default.
- Plans or installs only the selected item's declared files.
- Verifies every declared file in a registry before publication, without installing it.
- Checks manifest structure and source/destination paths before installation.
- Verifies every downloaded file against its declared SHA-256 digest.
- Refuses existing files, symlinks in the destination path, path traversal, and unsupported file types.
- Keeps downloaded files as source code; it never executes them or invokes npm.

FrilAdd resolves declared file dependencies from the selected provider and eligible public or configured registries. It reports package requirements and leaves package manifests and package manager lockfiles untouched. FrilAdd does not provide general shadcn Registry compatibility.

## Quick start from this repository

Requirements: Rust stable (edition 2024) and Cargo. To build and try the local fixture:

```sh
cargo build --release
./target/release/friladd --help
./target/release/friladd --version
./target/release/friladd list --registry registry/registry.json

mkdir -p /tmp/friladd-consumer
./target/release/friladd add envelope-reveal \
  --registry registry/registry.json \
  --project /tmp/friladd-consumer \
  --dry-run
./target/release/friladd add envelope-reveal \
  --registry registry/registry.json \
  --project /tmp/friladd-consumer
```

The final command writes two files under `/tmp/friladd-consumer/src/components/envelope-reveal/`. Repeating a copy reports an existing-file conflict, even for identical bytes. To use the managed example, start with a separate clean project and add `--managed`. An unchanged managed add is a no-op.

## CLI

```text
friladd --help
friladd --version
friladd registry add <alias> <path-or-https-url> [--global | --project <directory>] [--default]
friladd registry list [--global | --project <directory>] [--json]
friladd registry default <alias> [--global | --project <directory>]
friladd registry remove <alias> [--global | --project <directory>]
friladd registry discover [<registry-id>] [--json]
friladd registry verify [<registry-alias> | --registry <alias-or-source>] [--project <directory>] [--json]
friladd list [<registry-alias> | --registry <alias-or-source> | --all-registries | --public] [--project <directory>] [--json]
friladd search <query> [--registry <alias-or-source> | --all-registries | --public] [--project <directory>] [--json]
friladd info <item-or-registry/item> [--registry <alias-or-source>] [--project <directory>] [--json]
friladd add <item-or-registry/item> [--registry <alias-or-path-or-https-url>] [--managed] [--project <directory>] [--dry-run] [--json]
friladd installed [--project <directory>] [--json]
friladd status [<item-or-registry/item>] [--project <directory>] [--json] [--check]
friladd update <item-or-registry/item> --registry <alias-or-source> [--version <exact-v2-version>] [--allow-downgrade] [--project <directory>] [--dry-run] [--json]
friladd remove <item-or-registry/item> [--project <directory>] [--dry-run] [--json]
friladd restore [<item-or-registry/item>] [--trust-source <url>] [--project <directory>] [--dry-run] [--json]
friladd doctor [--project <directory>] [--json] [--online]
```

For legacy commands, `--registry` remains supported. Explicit local paths resolve from the current directory. A registry stored in project `.friladd.json` resolves local paths from that file's directory; a local source registered globally is normalized to an absolute path. Remote registries must use HTTPS; file sources are resolved against the manifest directory or final manifest URL and stay on the same HTTPS origin. See the [CLI contract](docs/cli-contract.md), [security model](docs/security-model.md), and [lock and recovery reference](docs/lock-and-recovery.md) for managed ownership and recovery behavior.

Registry authors can use [Registry v2](docs/registry-v2.md) for versioned metadata and asset declarations. Registry v1 remains supported.

Examples using this repository's fixture:

```sh
friladd list --registry ./registry/registry.json --json
friladd search model --all-registries --json
friladd info triangle --registry ./registry/examples/v2/assets/registry.json --json
friladd add envelope-reveal --registry ./registry/registry.json --dry-run
friladd add envelope-reveal --managed --registry ./registry/registry.json --project ./my-app
friladd installed --project ./my-app
friladd status --project ./my-app --check
```

### Registering custom registries

Project registrations are stored in `.friladd.json` at the selected project root and can be committed with the project. `registry add` defaults to project scope; `--global` stores entries in the platform application configuration directory. Global settings are changed only by commands with `--global`.

```sh
friladd registry add team-ui https://example.com/registry.json --default
friladd add button
friladd add other-ui/envelope-reveal
friladd list team-ui
friladd registry list
friladd registry default other-ui
friladd registry remove team-ui
```

The configuration schema is separate from the Registry Manifest v1 format:

```json
{
  "schemaVersion": 1,
  "defaultRegistry": "team-ui",
  "registries": {
    "team-ui": { "source": "https://example.com/registry.json" },
    "local-dev": { "source": "./registry/registry.json" }
  }
}
```

Resolution order for an unqualified item is explicit `--registry`, then project default, then global default, then a unique exact match among active official providers. A `registry/item` identifier tries configured aliases first, then the public directory. Project entries shadow global entries with the same alias. `search --all-registries` and `list --all-registries` inspect the configured effective aliases only; they do not discover providers. An explicit `--registry` can be a registered alias, local manifest path, or HTTPS manifest URL. Qualified identifiers cannot be combined with `--registry`. A broken configured project default is reported instead of falling through to global configuration. Community add, update, and exact restore require `--trust-community ID` on every invocation for each community provider involved, including transitive dependencies.

`search` matches case-insensitively across item ID, name, description, tags, and kind. Empty or whitespace-only queries are errors; no matches is a successful empty result. Multi-registry operations inspect up to 64 effective aliases and fail as a whole if any selected registry is unavailable or invalid, so failures are never hidden. `list`, `search`, and `info` accept `--json`; their versioned output is documented in the CLI contract and output schema. Metadata commands read manifests only and never fetch asset files.

### Provider verification

`friladd registry verify` checks the manifest and the SHA-256 digest of every declared source file using the same acquisition logic as installation. It exits nonzero for a missing, invalid, oversized, or changed source file. It does not create or change consumer files; unlike `add --dry-run`, it does not check consumer destination conflicts. A registry may be empty.

```sh
friladd registry verify --registry ./registry.json
friladd registry verify frilcraft
```

Providers should run this command in their publication CI after reviewing the manifest and asset bytes. See the [provider validation workflow](docs/provider-validation.md) for native and packed npm examples.

`friladd doctor` diagnoses project configuration and managed-file state without network access by default. `--online` checks configured registry manifests only. It never repairs files or runs package managers. Missing package manager lockfiles are warnings; the native CLI itself does not require Node.js.

The installer and verifier preserve exact bytes, including binary data such as GLB models, PNG textures, and audio. Registry v1 retains its 10 MiB per-file cap; Registry v2 streams files up to 100 MiB and caps each operation at 512 MiB. Acquisition hashes and counts bytes incrementally into temporary staging files before the transaction can write project destinations. Verification uses the same streaming path and removes temporary files. These limits do not validate model, image, or audio formats. Publish only reviewed assets with appropriate license notices.

### Dry run

`--dry-run` uses the same manifest parsing, destination planning, content acquisition, hash checks, and transaction preconditions as installation. It prints each planned destination and ownership effect. It creates no project directories, lock, transaction state, or cache and changes no project files. For remote registries, it may download the manifest and declared source files to check their hashes.

### Managed state

An add with `--managed` records ownership in `friladd.lock.json`. Managed transactions retain `.friladd/mutation.lock` for coordination with existing managed projects. v0.2.0 lockfiles continue to work. A new item added without `--managed` remains a copy even in a managed project. Repeating an add for an already tracked item preserves ownership and fails on local edits or missing files. Either mode refuses to overwrite existing unmanaged destinations. See the [lock and recovery reference](docs/lock-and-recovery.md) for details.

`friladd installed` and `friladd status` read managed records offline. Use `status --check` to return exit status 2 for modified, missing, unsafe, or unreadable managed files.

`update` requires an explicit candidate registry for custom sources and resolves the active directory entry for public sources. It never selects a newer version automatically, refuses provider changes and local edits, and requires `--allow-downgrade` for a Registry v2 downgrade. `remove` deletes only unchanged managed files. `restore` recreates only missing files from the exact digest and locator in the lock; it never substitutes a newer source. For a custom HTTPS registry, register the manifest with `friladd registry add ALIAS URL --global` or pass `--trust-source URL` on each restore. The project's own `.friladd.json` does not count as approval. Resolve local edits manually before retrying lifecycle operations, and keep normal project backups for recovery from user mistakes.

## Registry manifest v1

The registry format is independent of FrilCraft. See [docs/registry-format.md](docs/registry-format.md) for the complete rules. A minimal working manifest is:

```json
{
  "schemaVersion": 1,
  "name": "local-dev",
  "items": [
    {
      "name": "envelope-reveal",
      "description": "A small interactive envelope sample for local development.",
      "files": [
        {
          "source": "fixtures/envelope-reveal/EnvelopeReveal.tsx",
          "target": "src/components/envelope-reveal/EnvelopeReveal.tsx",
          "sha256": "aef017b275d8420fe22161db1e0db57edc916c0bd9a812dba09ffd573b003398"
        },
        {
          "source": "fixtures/envelope-reveal/envelope-reveal.css",
          "target": "src/components/envelope-reveal/envelope-reveal.css",
          "sha256": "513830c41af1ed42684d795b06565699f3c9ac711bb21b9460e976337581493a"
        }
      ]
    }
  ]
}
```

The sample files live under `registry/fixtures/` and are not represented as published FrilCraft components. To generate a digest for a file, use `shasum -a 256 path/to/file` on macOS/Linux or `Get-FileHash -Algorithm SHA256 path\to\file` in PowerShell.

## Installation safety

- Manifest schema version 1 is required. Unknown fields, invalid names, duplicate item names, duplicate target paths, missing fields, and malformed SHA-256 digests are rejected.
- `source` and `target` are relative slash-separated paths. Absolute paths, empty segments, `.`/`..`, backslashes, drive letters, UNC paths, Windows device names such as `NUL`, trailing dots, URL syntax, and non-portable path characters are rejected.
- A local source must be a regular file inside the manifest directory. Symlinks in source paths are rejected.
- Target ancestors are checked component by component. Any symlink is rejected, including one that currently resolves inside the project. Existing target files are reported as conflicts and block installation.
- Registry manifests are limited to 1 MiB. Registry v1 files are limited to 10 MiB; Registry v2 files are limited to 100 MiB and each staged operation to 512 MiB. HTTPS uses a 5-second connect timeout, a 30-second manifest timeout, and a 5-minute artifact request timeout. Artifact redirects are limited to four and remain on the original HTTPS origin. Hash and v2 size verification apply while streaming after redirects.
- All selected file bytes are acquired and verified before installation. Both modes use a recoverable project transaction and publish new files with no-overwrite hard links. Recovery preserves unexpected bytes and reports anything it cannot safely clean up.
- A manifest's digest detects content that differs from that manifest; it is not a signature or publisher identity. Review the registry and source code you choose to trust.

The filesystem checks protect against accidental traversal and existing symlinks. Like a normal cross-platform CLI using standard filesystem APIs, FrilAdd cannot lock a project against another process that maliciously swaps directories between checks and writes. Install into a project that is not being concurrently modified by an untrusted process. File creation is atomic per file. A journal enables rollback or cleanup after interruption.

## npm and npx

The `friladd` npm package ships one Rust executable per [supported platform](#supported-platforms). `friladd --version` prints `friladd VERSION`. Project files and global registry configuration keep their existing names and formats.

The repository's `registry/` fixtures are excluded from the npm tarball. The public directory is served at `https://registry.frillab.com/registries.json`. Community add, update, and restore require `--trust-community <registry-id>` on each operation, including transitive providers. See the [directory operations runbook](docs/operations/public-directory.md) for the current production status.

## Third-party registries

FrilAdd does not import FrilCraft code. FrilCraft can publish a versioned manifest beside its component files:

```text
FrilCraft source files
        |
        v
Versioned FrilAdd registry manifest
        |
        v
FrilAdd CLI
        |
        v
Developer's React project
```

For any deployed third-party manifest, register its actual HTTPS URL and run:

```sh
npx friladd registry add frilcraft https://your-frilcraft-host.example/registry/registry.json --global --default
npx friladd add envelope-reveal --project ./my-app
```

The URL above is a placeholder. Each manifest can expose selected source files; FrilAdd does not require developers to clone a provider repository. FrilAdd does not install declared npm dependencies; component authors should document those requirements.

## Community

[![Built with FrilAdd](branding/badges/built-with-friladd.svg)](docs/branding.md) [![FrilAdd Registry](branding/badges/friladd-registry.svg)](docs/branding.md)

Using FrilAdd in your project? See our [community badges and brand assets](docs/branding.md).

## Development and tests

For contributor setup, validation commands, and architecture notes, see [CONTRIBUTING.md](CONTRIBUTING.md).

The CI workflow validates Rust formatting, Clippy, tests, four native builds, and packed npm consumer tests.

## License

MIT. See [LICENSE](LICENSE).
