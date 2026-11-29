# FrilX

FrilX is a source distribution CLI with optional lifecycle management. From your project, use the v0.2.2 package to copy selected source files and their declared file dependencies:

```sh
npx frilx search envelope
npx frilx info envelope-reveal
npx frilx add envelope-reveal
```

FrilX finds official items through the curated public directory without registration. With no explicit registry or configured default, `info` and `add` require a unique exact match among active official providers.

Add `--managed` when you want lifecycle commands to track the installation:

```sh
npx frilx add envelope-reveal --managed
npx frilx status
```

Use a fresh project for the managed example if you already copied the same item. Existing destinations are protected. Default copies need no project configuration for official providers and leave no FrilX metadata in a clean project. Managed installs record ownership in `friladd.lock.json` and use `.friladd/` for transaction coordination. FrilX reports declared package requirements for you to install separately.

Starting with v0.2.2, the canonical npm package is `frilx`. Existing v0.2.0 and v0.2.1 registry configuration and managed state remain compatible. Community add, update, and restore require `--trust-community ID` on every invocation for each community provider involved, including transitive dependencies.

The package exposes `frilx` and its backward-compatible `fril` and `friladd` aliases on macOS ARM64, macOS x64, Linux x64, and Windows x64. Install globally with `npm install -g frilx`. Use `npx frilx add frilcraft/envelope-reveal` to select FrilCraft directly. For a custom registry, use `frilx registry add company-ui https://example.com/registry.json` or pass `--registry` explicitly.

Optional [community badges and brand assets](https://github.com/FrilLab/friladd/blob/main/docs/branding.md) are available for projects using FrilX and compatible registry authors.

See the [full documentation](https://github.com/FrilLab/friladd#readme) for safety, configuration, and compatibility with v0.2.0.
