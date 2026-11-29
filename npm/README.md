# Fril

Fril is a source distribution CLI with optional lifecycle management. From your project, use the v0.2.1 package to copy selected source files and their declared file dependencies:

```sh
npx fril search button
npx fril info envelope-reveal
npx fril add envelope-reveal
```

With no explicit registry or configured default, `info` and `add` require a unique exact match among active official providers.

Add `--managed` when you want lifecycle commands to track the installation:

```sh
npx fril add envelope-reveal --managed
npx fril status
```

Use a fresh project for the managed example if you already copied the same item. Existing destinations are protected. Default copies need no project configuration for official providers and leave no Fril metadata in a clean project. Managed installs record ownership in `friladd.lock.json` and use `.friladd/` for transaction coordination. Fril reports declared package requirements for you to install separately.

The package exposes `fril` and its `friladd` alias on macOS ARM64, macOS x64, Linux x64, and Windows x64. Install globally with `npm install -g fril`. Use `npx fril add frilcraft/envelope-reveal` to select FrilCraft directly. For a custom registry, use `fril registry add company-ui https://example.com/registry.json` or pass `--registry` explicitly.

Optional [community badges and brand assets](https://github.com/FrilLab/friladd/blob/main/docs/branding.md) are available for projects using Fril and compatible registry authors.

See the [full documentation](https://github.com/FrilLab/friladd#readme) for safety, configuration, and compatibility with v0.2.0.
