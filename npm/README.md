# FrilAdd

FrilAdd is a source distribution CLI with optional lifecycle management. From your project, use the v0.2.3 package to copy selected source files and their declared file dependencies:

```sh
npx friladd search envelope
npx friladd info envelope-reveal
npx friladd add envelope-reveal
```

FrilAdd finds official items through the curated public directory without registration. With no explicit registry or configured default, `info` and `add` require a unique exact match among active official providers.

Add `--managed` when you want lifecycle commands to track the installation:

```sh
npx friladd add envelope-reveal --managed
npx friladd status
```

Use a fresh project for the managed example if you already copied the same item. Existing destinations are protected. Default copies need no project configuration for official providers and leave no FrilAdd metadata in a clean project. Managed installs record ownership in `friladd.lock.json` and use `.friladd/` for transaction coordination. FrilAdd reports declared package requirements for you to install separately.

`friladd` is the canonical npm package and sole CLI executable. Existing v0.2.x registry configuration and managed state remain compatible. Community add, update, and restore require `--trust-community ID` on every invocation for each community provider involved, including transitive dependencies. Restoring missing files from a custom HTTPS registry requires that registry in the global configuration or `--trust-source URL`.

The package ships `friladd` on macOS ARM64, macOS x64, Linux x64, and Windows x64. Install globally with `npm install -g friladd`. Use `npx friladd add frilcraft/envelope-reveal` to select FrilCraft directly. For a custom registry, use `friladd registry add company-ui https://example.com/registry.json` or pass `--registry` explicitly.

Optional [community badges and brand assets](https://github.com/FrilLab/friladd/blob/main/docs/branding.md) are available for projects using FrilAdd and compatible registry authors.

See the [full documentation](https://github.com/FrilLab/friladd#readme) for safety, configuration, and compatibility with v0.2.0.
