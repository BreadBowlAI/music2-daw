# Packaging music2 for game developers: research

In short: how to ship music2 through npm so a game developer's coding agent can use it from docs alone. Six questions, each with sourced facts. Research done 2026-12-07 (web lookups, npm registry reads, and a read of this repo's `core/web/js`). Nothing was installed, run, published or created.

## In short: the 10 facts that matter most

1. **One main package plus one package per platform is the standard.** The main package lists `@scope/name-<os>-<arch>` packages in `optionalDependencies`; each one sets `os`, `cpu` and, on Linux, `libc`. The package manager installs only the matching one. esbuild, Biome, Turborepo, swc, Rolldown and oxc do this. So does TypeScript itself since 7.0 (2026-07-08): `typescript@7.0.2` has 20 platform packages and no install script.
2. **A postinstall download no longer works by default anywhere.** npm 12 (2026-07-08) stopped running dependencies' `preinstall`, `install` and `postinstall` scripts unless the user approves them. pnpm 10+ (2025-01), Yarn Berry and Bun already blocked them. Current pnpm (latest 12.26.0) fails the install outright on an unreviewed build script.
3. **The per-platform pattern has known failure modes, so the launcher must say the fix.** A lockfile written on one OS can drop the other OS's package (npm/cli#4828, open from 2022, still reported in 2026). `--omit=optional` removes the binary. Native code can't run at all in StackBlitz WebContainers, which Bolt.new runs on. TypeScript 7's launcher fails with "Unable to resolve @typescript/typescript-<platform>. Either your platform is unsupported, or you are missing the package on disk."
4. **A WebAssembly fallback covers Windows, WebContainers and odd platforms, but it costs speed.** Rolldown and oxc ship a `wasm32-wasi` build next to their native ones; the napi-rs loader tries native first, then wasm. esbuild says its wasm build is "often 10x slower" in Node. rquickjs, which `m2` embeds, lists `wasm32-wasip1` as a supported target, and Javy runs on it. One `.wasm` can serve Node and the browser: `esbuild-wasm` ships one 14 MB `esbuild.wasm` for both.
5. **Trusted publishing (GitHub Actions OIDC) has been the way to publish since 2025.** It needs npm ≥ 11.5.1, Node ≥ 22.14, a GitHub-hosted runner and `id-token: write`. Provenance is then automatic for a public repo; `BreadBowlAI/music2-daw` is public. Each npm package, platform packages included, needs its own trusted-publisher entry, and `npm trust` only works on a package that already exists. Since 2026-10-02 a new package can be created with `npm stage publish` and a maintainer's 2FA approval. npm aims to end direct publishing with 2FA-bypass tokens in January 2027.
6. **Only literal `new Worker(new URL("./w.js", import.meta.url), { type: "module" })` and `new URL("./x.wasm", import.meta.url)` work across bundlers, and only some of them.** Vite, webpack 5 and Parcel need the expression written out in place; a helper function hides it. music2's `core/web/js/player.mjs` calls `new Worker(here("./worker.mjs"))` and `addModule(here("./worklet.mjs"))`, so a bundled game would probably miss both files. esbuild has no support (issue #795, open since 2021), and Rollup needs a plugin. No bundler finds an AudioWorklet portably. That is why Tone.js, Elementary, Strudel's superdough and Csound put the worklet's code inside their JS and load it from a Blob or `data:` URL.
7. **Vite 8 (2026-03-12, Rolldown inside) fixed the pre-bundling bug that broke `new URL(…, import.meta.url)` in dependencies.** On Vite 5 to 7, users must add the package to `optimizeDeps.exclude`. A worker inside a pre-bundled library is still broken in Vite (issue #21422, open). For build-time compiling, a Vite plugin uses `load`/`transform` and `this.emitFile` in builds. In dev, `emitFile` doesn't work, so the plugin serves the bytes from `configureServer` middleware, as `vite-imagetools` does. `unplugin` turns one plugin into plugins for Vite, Rollup, Rolldown, webpack, Rspack, esbuild, Farm and Bun.
8. **The best evidence on agent docs: an always-loaded docs index in `AGENTS.md` beat skills.** In Vercel's evals (2026-01-27) the agent passed 53% of tasks with no docs and 53% with a skill (79% when told to use it). With a compressed docs index in `AGENTS.md` (8 KB) it passed 100%. In 56% of cases the agent never used the skill. Next.js 16.2+ ships version-matched docs in `node_modules/next/dist/docs/`. `next dev` writes a managed block into the project's `AGENTS.md` that points there. TanStack Intent ships `SKILL.md` files in `node_modules/<pkg>/skills/`. Claude Code reads `AGENTS.md` directly since v2.1.277 when there is no `CLAUDE.md`.
9. **A vibe-coded Three.js game is usually Vite plus `three` (or Vite plus React Three Fiber), hosted statically.** Common hosts are GitHub Pages, Cloudflare Pages, Vercel, Netlify, itch.io or Bolt's own hosting. GitHub Pages can't set COOP/COEP headers, and itch.io needs a checkbox. music2's web player already plays without them, through a MessagePort (WEB-10). Vibe Jam 2026's rules say "NO loading screens and heavy downloads". Audio today is Howler (1.5 M weekly downloads), Tone.js (413 K), hand-written Web Audio code, or files generated with ElevenLabs or Suno.
10. **The names are unregistered on npm, but the unscoped one may still be refused.** On 2026-12-07 the registry returned 404 for `music2`, and "Scope not found" for the `@music2` scope. npm refuses new unscoped names it finds "too similar" to an existing name, by rules it doesn't publish; in 2026 it refused `audio-encode` because `audio-decode` exists. `music` exists. A scope avoids that check. Nearby: `music2-gen` (2026-09, "The music CLI for coding agents") exists. The `@m2` scope belongs to the npm user `m2`, so the `@m2/...` pack names can't go to npm under that scope.

---

## 1. Shipping a native CLI through npm

### 1.1 The per-platform package pattern

How it works: the main package is small JS. Its `bin` is a launcher that finds the installed platform package and runs the binary in it. Each platform package sets `os` and `cpu` (and `libc` on Linux), so npm, pnpm, Yarn and Bun install only the one that matches.

| Tool (version read) | Platform packages | Install script | Notes |
|---|---|---|---|
| esbuild 0.28.2 | 26 `@esbuild/<os>-<arch>` | `postinstall: node install.js` | The script checks the binary's version. If the optional package is missing, it downloads it from the registry. `package.json` also holds `esbuild.binaryHashes`: a SHA-256 for each platform's binary. Its use isn't documented. |
| Biome 2.6.10 | 10 `@biomejs/cli-*` (glibc and musl Linux builds) | none | The launcher `bin/biome` picks by `process.platform`/`arch`, detects musl with `ldd --version`, and lets a `BIOME_BINARY` env var override the path. A missing package throws a raw `require.resolve` error, not a friendly message. Platform packages set `publishConfig.provenance: true`. |
| Turborepo 2.11.x | 6 `@turbo/*` | none (only `postversion`, `prepack`) | |
| swc 1.16.30 | 12 `@swc/core-*` (with `libc`) | none at install | Built with napi-rs. |
| Rolldown 1.4.0 | 16 `@rolldown/binding-*`, including `binding-wasm32-wasi` | none | The wasm package sets `cpu: ["wasm32"]`, so package managers skip it unless asked. |
| oxc-parser 0.162.0 | 19 `@oxc-parser/binding-*` | none | It also ships `parser.wasm32-wasip1.wasm` (1.8 MB) inside the main package, with a `browser` export that uses wasm. |
| TypeScript 7.0.2 | 20 `@typescript/typescript-<os>-<arch>` | none | `preferUnplugged: true` (for Yarn PnP). The launcher resolves `@typescript/typescript-${platform}-${arch}`, then runs the binary with `process.execve` where Node has it (≥ 22.15), else `execFileSync`. |

Sources:
- esbuild `package.json`: https://raw.githubusercontent.com/evanw/esbuild/main/npm/esbuild/package.json (0.28.2).
- esbuild install docs: https://esbuild.github.io/getting-started/ (read 2026-12-07).
- Biome: https://raw.githubusercontent.com/biomejs/biome/main/packages/@biomejs/biome/package.json, `bin/biome`, `cli-linux-x64-musl/package.json` (2.6.10).
- Turborepo: https://raw.githubusercontent.com/vercel/turborepo/main/packages/turbo/package.json (2.11.14-canary.10).
- Rolldown, swc, oxc, TypeScript: npm registry `/<name>/latest` documents, read 2026-12-07. TypeScript launcher: https://cdn.jsdelivr.net/npm/typescript@7.0.2/lib/getExePath.js and `lib/tsc.js`.
- TypeScript 7.0 release, 2026-07-08: https://devblogs.microsoft.com/typescript/announcing-typescript-7-0/
- Sentry's guide (Luca Forstner, 2024-01-05): "The most reliable option is to ship the binaries inside of `optionalDependencies`." It keeps a postinstall download as a backup. https://blog.sentry.io/publishing-binaries-on-npm/
- npm's `package.json` docs (v12): `libc` "only applies if `os` is `linux`". On optional dependencies: "It is still your program's responsibility to handle the lack of the dependency." https://docs.npmjs.com/cli/v12/configuring-npm/package-json

Download size per platform (npm `unpackedSize`, 2026-12-07):

| Package | Unpacked |
|---|---|
| `@esbuild/linux-x64` 0.28.2 | 11.4 MB |
| `@esbuild/darwin-arm64` | 10.6 MB |
| `@swc/core-linux-x64-gnu` 1.16.30 | 9.7 MB |
| `@oxc-parser/binding-linux-x64-gnu` 0.162.0 | 2.8 MB |
| `@oxc-transform/binding-linux-x64-gnu` | 5.9 MB |
| `@rolldown/binding-linux-x64-gnu` 1.4.0 | 23.4 MB |
| `@typescript/typescript-linux-x64` 7.0.2 | 27.9 MB |
| `@turbo/linux-64` 2.11.14 | 67.2 MB |
| `@biomejs/cli-linux-x64` 2.6.10 | 87.4 MB |

### 1.2 The postinstall download, and why it is over

- **npm 12.0.0** was published to the registry on 2026-07-08. "`allowScripts` defaults to off." npm no longer runs dependencies' `preinstall`, `install` or `postinstall` scripts unless they are allowed. Users approve them with `npm approve-scripts`, which writes an allowlist into `package.json`. npm 11.16.0+ shows warnings first. https://blog.github.com/changelog/2026-06-24-upcoming-breaking-changes-for-npm-v12/ ; registry time for `npm@12.0.0`.
- Secondary reports say a skipped script prints a warning and the install still succeeds; `strict-allow-scripts` turns it into an error. https://www.infoq.com/news/2026/08/npm-12-released/ (not checked against npm's own docs).
- **pnpm 10.0.0** (2025-01-07): "Lifecycle scripts of dependencies are not executed during installation by default." https://socket.dev/blog/pnpm-10-0-0-blocks-lifecycle-scripts-by-default
- **pnpm 11** (2026-04-28) replaced `onlyBuiltDependencies` with `allowBuilds`. In the current docs (the latest pnpm on 2026-12-07 is 12.26.0), `strictDepBuilds` is on by default: "the installation will exit with a non-zero exit code if any dependencies have unreviewed build scripts". The docs don't say which version made it the default. https://pnpm.io/settings/build
- **Yarn (Berry)**: `enableScripts` "If false (the default), Yarn will not execute the `postinstall` scripts from third-party packages". https://yarnpkg.com/configuration/yarnrc (as shown on 2026-12-07).
- **Bun** runs lifecycle scripts only for packages in `trustedDependencies` plus "A curated list of popular npm packages". https://bun.com/docs/pm/lifecycle
- Claude Code's own `npm` plugin source also never runs install scripts. https://code.claude.com/docs/en/plugins/marketplace-reference.md

Meaning: a design that needs a postinstall step fails by default in all four package managers. esbuild keeps its script only as a check and a fallback. Its main path is `optionalDependencies`, which needs no script.

### 1.3 Known failure modes of the pattern

- **Lockfile made on another OS.** npm/cli#4828, "Platform-specific optional dependencies not being included in `package-lock.json` when reinstalling with `node_modules` present", opened 2022-04-29. A Mac developer can commit a lockfile that breaks Linux CI. The usual fix is to delete `node_modules` and `package-lock.json` and install again. It is closed now, but in 2026 commenters still say it happens on npm 11.16 and 11.17. https://github.com/npm/cli/issues/4828
- **`libc` missing from the lockfile.** npm installed both the glibc and the musl Rolldown bindings (npm/cli#8514, opened 2025-08-17, fixed by PR #9025 on 2026-02-24). https://github.com/npm/cli/issues/8514
- **`--no-optional` / `--omit=optional` / pnpm `optional=false`.** These skip the platform package. esbuild falls back to downloading it, but "it cannot work at all when both of these flags are present" (with `--ignore-scripts`). https://esbuild.github.io/getting-started/ ; https://pnpm.io/settings/dependency-resolution
- **`node_modules` copied to another OS** (for example a Docker bind mount). esbuild: "You cannot install esbuild on one OS, copy the `node_modules` directory to another OS without reinstalling." https://esbuild.github.io/getting-started/
- **Installing for another platform on purpose:**
  - npm has `--os`, `--cpu` and (later) `--libc` flags. They were added in a 2023 PR and tested on npm 10.2.3. A bad value silently installs nothing. https://github.com/npm/cli/pull/6914
  - pnpm uses `supportedArchitectures` (`os`, `cpu`, `libc`, `"current"`). https://pnpm.io/settings/dependency-resolution
  - Yarn uses `supportedArchitectures`. https://yarnpkg.com/configuration/yarnrc
  - Bun has `--cpu` and `--os`. Its `bun.lock` stores each package's `os`/`cpu`, so the lockfile is the same on every platform. https://bun.com/docs/pm/cli/install
- **Yarn Plug'n'Play.** Packages stay zipped unless unplugged. `preferUnplugged` "lets you define yourself, as a package author, whether your package works or not" from a zip. Yarn skips an optional dependency whose `os`/`cpu`/`libc` don't match. https://yarnpkg.com/configuration/manifest . esbuild supports PnP natively.
- **WebContainers (StackBlitz; Bolt.new runs on them).** "It is not possible to run native addons" unless "they can be compiled to WebAssembly". https://developer.stackblitz.com/platform/webcontainers/troubleshooting-webcontainers . That Bolt runs on WebContainers is from secondary sources: https://posthog.com/newsletter/inside-bolt-dot-new
- **Missing platform.** music2's CLI builds only for macOS arm64 and Linux x64 (per the brief). A Windows or Intel Mac user would get no binary. Biome prints "The Biome CLI package doesn't ship with prebuilt binaries for your platform yet." TypeScript throws "Unable to resolve … Either your platform is unsupported, or you are missing the package on disk."

### 1.4 npm provenance and trusted publishing (2025–2026)

- **Trusted publishing (OIDC) has been generally available since 2025-07-31.** https://github.blog/changelog/2025-07-31-npm-trusted-publishing-with-oidc-is-generally-available/
- **Requirements**, per npm's docs (last edited 2026-10-06), https://docs.npmjs.com/trusted-publishers :
  - "npm CLI version 11.5.1 or later and Node version 22.14.0 or higher."
  - Providers: GitHub Actions (GitHub-hosted runners), GitLab.com shared runners, CircleCI cloud. "Self-hosted runners are not currently supported."
  - GitHub needs `permissions: id-token: write`. On npmjs.com you enter the org or user, the repo and the workflow file name.
  - Up to 10 trusted publishers per package. Multiple configurations went GA on 2026-09-03.
  - "A newly created trusted publisher configuration must complete its first successful publish within 2 days", or it expires.
  - npm advises setting the package to "Require two-factor authentication and disallow tokens".
- **Provenance.**
  - With trusted publishing it "happens by default" for GitHub Actions and GitLab, from a public repo, for a public package. It doesn't work on CircleCI.
  - Without trusted publishing: npm ≥ 9.5.0, `--provenance`, and a `repository` field that matches the public repo exactly, case included. https://docs.npmjs.com/generating-provenance-statements
  - Users can check it with `npm audit signatures`.
  - `gh repo view BreadBowlAI/music2-daw` reports `"visibility": "PUBLIC"` (2026-12-07).
- **`npm trust`** (npm ≥ 11.15.0) sets up a trusted publisher from the command line: `npm trust github <pkg> --file publish.yml --repo owner/repo --allow-publish`. "The package you're configuring must already exist on the npm registry." https://docs.npmjs.com/cli/v12/commands/npm-trust/
- **Staged publishing.**
  - npm 11.15.0 (May 2026) added `npm stage publish`. A maintainer approves each staged version with 2FA. https://github.blog/changelog/2026-05-22-staged-publishing-and-new-install-time-controls-for-npm/
  - Since 2026-10-02, staged publishing can create a new package, from a local session or a granular token, including a stage-only token. "Your first version enters the staged queue." https://blog.github.com/changelog/2026-10-02-npm-staged-publishing-now-supports-creating-new-packages/
  - Since 2026-09-18 there are stage-only tokens. npm is "targeting January 2027" to remove direct publishing with 2FA-bypass tokens. https://blog.github.com/changelog/2026-09-18-stage-only-npm-tokens-for-safer-automation/
- **What setup takes (inference from the above):**
  - One workflow file on a GitHub-hosted runner.
  - Each package created once, by a staged publish or by hand.
  - One trusted-publisher entry per package, so with N platform packages that is N + 1 entries.
  - The repo stays public, for provenance.

---

## 2. A CLI or compiler built to WebAssembly and run in Node

| Package (version) | What it is | Size | Speed against native |
|---|---|---|---|
| `esbuild-wasm` 0.28.2 | One `esbuild.wasm` (14.0 MB) with `lib/main.js` for Node and `lib/browser.js` for browsers | 14.5 MB unpacked | "much, much slower … often … 10x slower", because "node re-compiles the WebAssembly code from scratch on every run". "primarily intended to only be used in the browser." |
| `@swc/wasm`, `@swc/wasm-web` 1.16.30 | swc's compiler as wasm | 18.7 MB each (native linux-x64: 9.7 MB) | No published comparison found. |
| `@biomejs/wasm-web`, `-nodejs`, `-bundler` 2.6.10 | One package per wasm-bindgen target | 66.5 MB each (native linux-x64: 87.4 MB) | Not found. |
| `@rolldown/binding-wasm32-wasi` 1.4.0 | napi-rs build for `wasm32-wasip1-threads` | 17.0 MB (native: 23.4 MB) | Not found. |
| `@rolldown/browser` 1.4.0 | Rolldown running in a browser | 16.9 MB | n/a |
| `oxc-parser` 0.162.0 | Native bindings, plus `parser.wasm32-wasip1.wasm` in the main package | wasm 1.8 MB (native linux-x64: 2.8 MB) | Not found. |
| `quickjs-emscripten` 0.32.0 | QuickJS in wasm | Default (sync) build "500K"; asyncify build "1M"; minimal install 1.3 MB | No QuickJS wasm-against-native benchmark found. |
| TypeScript 7 | Native only (Go). There is no official wasm build; a community `tsgo-wasm` says it is "NOT an official distribution". | n/a | n/a |

Sources:
- esbuild: https://esbuild.github.io/getting-started/ ; file list from https://data.jsdelivr.com/v1/packages/npm/esbuild-wasm@0.28.2
- Sizes: npm registry `unpackedSize`, 2026-12-07.
- napi-rs: https://napi.rs/docs/concepts/webassembly
- quickjs-emscripten README: https://github.com/justjake/quickjs-emscripten
- tsgo-wasm: https://cdn.jsdelivr.net/npm/tsgo-wasm@7.0.2/README.md

How the native-first, wasm-second pattern works (napi-rs):
- The loader "first tries the native binary for the current platform". Then it tries a local `.wasi.cjs`, then the published `-wasm32-wasi` package.
- `NAPI_RS_FORCE_WASI=true` forces wasm, for tests.
- The wasm package sets `cpu: ["wasm32"]` "To avoid increasing every native install". So a user must ask for it, and it is not an automatic fallback.
- In the browser, the threads build needs cross-origin isolation.
- https://napi.rs/docs/concepts/webassembly

QuickJS and rquickjs:
- quickjs-emscripten "Supports browsers, NodeJS, Deno, Bun, Cloudflare Workers". It was tested with Vite 5.0.10 and finds its `.wasm` with `new URL(…, import.meta.url)`. https://github.com/justjake/quickjs-emscripten
- rquickjs (the crate music2 embeds) lists `wasm32-wasip1` among its supported platforms. https://docs.rs/crate/rquickjs/0.12.1
- Javy (Bytecode Alliance) runs JS in WASI with rquickjs as its engine, targeting `wasm32-wasip1`/`wasip2`. Per search results; I couldn't confirm when Javy moved to rquickjs. https://docs.rs/crate/javy/
- Unknown: whether oxc and music2's own crates build cleanly for `wasm32-wasip1` together. That needs a build to find out.

Node's WASI:
- `node:wasi` is "Stability: 1 - Experimental" (Node v26.14.0 docs). `version: 'preview1'` "is mandatory".
- It does not provide sandboxing: "do not rely on it to run untrusted code".
- https://nodejs.org/api/wasi.html

Speed, in general:
- Jangda et al. found code compiled to wasm ran on average 1.55× slower in Chrome on SPEC benchmarks. That was general C code, not QuickJS. https://usenix.org/system/files/login/articles/login_fall19_03_jangda.pdf
- QuickJS is an interpreter, so the wasm cost may differ. Unknown for music2's workload.

Can one wasm module serve both Node (at build time) and the browser? **Yes, with caveats.**
- Evidence:
  - `esbuild-wasm` ships one `esbuild.wasm` with a Node entry and a browser entry.
  - `oxc-parser` uses one `.wasm` for its `browser` export and for its Cloudflare Workers entry.
  - quickjs-emscripten's one module runs in browsers, Node, Deno, Bun and Workers.
  - napi-rs's WASI build has both Node and browser loaders.
- Caveats:
  - wasm-bindgen output differs per target (Biome publishes three packages).
  - WASI code needs a shim in browsers.
  - Threads need COOP/COEP in browsers.

---

## 3. Vite and other bundlers

### 3.1 Shipping a Worker, an AudioWorklet and a `.wasm` in a library

**The `new URL("./x", import.meta.url)` pattern.** It is plain JavaScript, so it works with no bundler. Bundlers that understand it copy the file and rewrite the URL. They only see it when it is written out in place.

| Bundler | Worker | `.wasm` or other file | AudioWorklet |
|---|---|---|---|
| **Vite 8.4.1** | `new Worker(new URL(...), {type:"module"})`. "The worker detection will only work if the `new URL()` constructor is used directly inside the `new Worker()` declaration." "all options parameters must be static values". | `new URL()`: "the URL string must be static so it can be analyzed". Vite 8 also imports `.wasm` directly per the ES Module Integration proposal (needs top-level await), and has `?init`. | No detection. Use `new URL()` as a plain file (copied as-is, not bundled) or the app-side `?url` suffix. |
| **webpack 5** | `new Worker(new URL("./worker.js", import.meta.url))`. "Using a variable in the `Worker` constructor is not supported by webpack". | `new URL('./file.ext', import.meta.url)` makes a file asset, with no rule needed. | `module.parser.javascript.worklet` (since 5.109.0) knows `*context.audioWorklet.addModule()`. It is off unless `experiments.futureDefaults` is on. |
| **Parcel 2** | `new Worker(new URL('worker.js', import.meta.url), {type: 'module'})`. "The first argument must be a string literal". | Same `URL` rule. | "Web audio worklets are not statically analyzable, so for these you can use the `worklet:` scheme" (Parcel-only). |
| **esbuild** | Not supported. Issue #795, "URL assets bundling", open since 2021-02-12; latest comment October 2026. | Not supported. | Not supported. |
| **Rollup** | Not built in. Needs a plugin such as `@web/rollup-plugin-import-meta-assets` 3.0.1. | Same. | Same. |

Sources:
- Vite: https://vite.dev/guide/features (docs v8.4.1), https://vite.dev/guide/assets
- webpack: https://webpack.js.org/guides/web-workers/ , https://webpack.js.org/guides/asset-modules/ , https://webpack.js.org/configuration/module/
- Parcel: https://parceljs.org/languages/javascript/
- esbuild: https://github.com/evanw/esbuild/issues/795

**Pitfalls in Vite:**
- **Pre-bundling broke it in dependencies until Vite 8.** In dev, Vite's dependency optimizer moved a package's code into `node_modules/.vite/deps/`, so relative `new URL()` paths pointed at the wrong place. This is vite#8427, opened 2022-06-01.
  - The workaround was `optimizeDeps.exclude: ["pkg"]`.
  - PR #21434 fixed it on 2026-01-26, and it shipped in Vite 8.0.0 on 2026-03-12.
  - Vite 5, 6 and 7 users still need the workaround.
  - https://github.com/vitejs/vite/issues/8427 ; https://github.com/vitejs/vite/pull/21434
- **Workers inside a pre-bundled library still fail** (vite#21422, opened 2026-01-15, open): "Importing worker from a vite library fails because of dependency optimization". The only workaround is `?worker&inline`, which works only in Vite. https://github.com/vitejs/vite/issues/21422
- `?worker`, `?url`, `?raw`, `?init` and `?inline` are features for the app's own code. A library that uses them works only under Vite.
- `new URL()` file assets "does not work if you are using Vite for Server-Side Rendering". https://vite.dev/guide/assets
- Vite 8 replaced esbuild and Rollup with Rolldown. Pre-bundling "is performed with Rolldown". Node 20.19+ or 22.12+ is required. https://vite.dev/blog/announcing-vite8 ; https://vite.dev/guide/dep-pre-bundling
- Version dates from the npm registry: Vite 6.0.0 on 2024-11-26, 7.0.0 on 2025-06-24, 8.0.0 on 2026-03-12. Latest is 8.4.1.

**What this means for music2's current web package** (from reading this repo, not the web):
- `core/web/js/index.mjs` has `new URL("./engine.wasm", import.meta.url)`. That is the literal pattern, so Vite, webpack and Parcel should find and copy it.
- `core/web/js/player.mjs` defines `const here = (file) => new URL(file, import.meta.url).href;`. It then calls `new Worker(here("./worker.mjs"), { type: "module" })` and `context.audioWorklet.addModule(here("./worklet.mjs"))`. Per the docs above, Vite and webpack won't see these. A production build would probably not emit `worker.mjs` or `worklet.mjs`.
- `worklet.mjs` imports `./ring.mjs`. A bundler that copies it as a plain file wouldn't copy `ring.mjs`, so the import would break.
- Not tested here. It needs a real Vite build to confirm.

**What real audio libraries do:**
- **Tone.js** (15.1.22) keeps the worklet's source as a string. It makes a Blob, calls `URL.createObjectURL`, then `addAudioWorkletModule(blobUrl)`. https://raw.githubusercontent.com/Tonejs/Tone.js/dev/Tone/core/worklet/ToneAudioWorklet.ts
- **Elementary** (`@elemaudio/web-renderer` 4.0.3) ships one 490 KB `dist/index.js`. It loads its worklet with `createObjectURL(blob)` and `addModule(blobUrl)`. Read from https://cdn.jsdelivr.net/npm/@elemaudio/web-renderer@4.0.3/dist/index.js
- **Strudel's superdough** (1.4.0, AGPL; described only, no code copied):
  - Its source imports the worklet as `./worklets.mjs?audioworklet` and builds with `vite-plugin-bundle-audioworklet` 0.1.2.
  - The published `dist/index.mjs` puts the worklet inside the JS as a `data:text/javascript;base64,…` URL.
  - A Strudel PR notes that adding imports to the worklet file broke the deployed build. https://codeberg.org/uzu/strudel/pulls/1114
- **Csound** (`@csound/browser` 7.0.0) ships one 4.9 MB `dist/csound.js`. Build scripts named `inline-webworker.js` and `worklet-concat-files.js` suggest it inlines its worker and worklet code.
- **Not audio, same problem:**
  - pdf.js asks the app to write `GlobalWorkerOptions.workerSrc = new URL('pdfjs-dist/build/pdf.worker.min.mjs', import.meta.url)`, so the URL sits in app code where the bundler sees it (react-pdf docs). https://unpkg.com/react-pdf@7.7.0/README.md
  - ffmpeg.wasm users add `optimizeDeps.exclude: ['@ffmpeg/ffmpeg', '@ffmpeg/util']` and COOP/COEP headers (seen in a Hugging Face Space's `vite.config.ts`; not official docs).
- **Wasm inside an AudioWorklet.** Emscripten notes the worklet scope has no global `onmessage`/`postMessage`, so it passes start-up data through `processorOptions`. Safari has thrown `DataCloneError` when a page sends a `WebAssembly.Module` to a worklet (WebKit bug 220038). https://bugs.webkit.org/show_bug.cgi?id=220038 . I didn't check current Safari behavior.

### 3.2 A Vite plugin that compiles a custom file type at build time

- **Hooks.** `resolveId`, `load` and `transform` "are called on each incoming module request". `transform` can take `filter: { id }` (hook filters).
- **Virtual modules.** Ids use the `virtual:` prefix and resolve to `'\0' + id`, which shows in dev as `/@id/__x00__…`.
- **Plugin options.** `apply: 'build' | 'serve'` limits a plugin to one mode, and `enforce` sets its order. https://vite.dev/guide/api-plugin
- **Emitting a file.**
  - In a build: "call `this.emitFile({ type: 'asset', ... })`". It returns a `referenceId`, because the final hashed name isn't known yet.
  - Output-generation hooks are "not called during dev".
  - In dev, `emitFile` warns "context method emitFile() is not supported in serve mode".
  - https://vite.dev/guide/api-plugin ; https://gist.github.com/cecilemuller/a8ef2715c334dd80286b54a5780fb88d
- **A working example that turns source into binary files: `vite-imagetools` 12.0.2.**
  - `load` builds the image bytes and returns a JS module.
  - In dev, a `configureServer` middleware serves the bytes from memory at a base path.
  - In a build, it calls `this.emitFile({ type: 'asset', source })` and returns a `__VITE_ASSET__<handle>__` placeholder, which Vite rewrites to the hashed URL.
  - An `inline` directive gives a `data:` URI instead.
  - https://raw.githubusercontent.com/JonasKruckenberg/imagetools/main/packages/vite/src/index.ts
- **Other examples.**
  - `@wasm-tool/rollup-plugin-rust` 3.1.6 compiles Rust crates to `.wasm` on import.
  - `vite-plugin-wasm` handles wasm-pack output and switches to a base64 URI under SSR and Vitest. https://github.com/Menci/vite-plugin-wasm/
- **HMR.**
  - `handleHotUpdate` does "custom HMR update handling".
  - `hotUpdate` arrived in Vite 6.0. It runs per environment, also fires on file create and delete, and is meant to replace `handleHotUpdate`, whose deprecation is planned. https://vite.dev/changes/hotupdate-hook
  - It can send a custom event (`this.environment.hot.send({type:'custom', event, data})`) or a `full-reload`.
  - In the page, `import.meta.hot.accept`, `dispose`, `data`, `on` and `invalidate` take the update. https://vite.dev/guide/api-hmr
- **One plugin for many bundlers: `unplugin` 3.7.0.**
  - It supports Vite, Rollup, Rolldown, webpack, Rspack, Rsbuild, esbuild, Farm and Bun.
  - `load` and `transform` work everywhere, but with esbuild "you can only return JavaScript".
  - `this.emitFile` "only supports the `EmittedAsset` variant".
  - esbuild has no `watchChange` and no `this.addWatchFile`.
  - https://unplugin.unjs.io/guide/

### 3.3 COOP/COEP in the Vite dev server

- Vite's docs have `server.headers` ("Specify server response headers") and `preview.headers`. Neither page mentions COOP, COEP or SharedArrayBuffer, and the docs don't say whether `preview.headers` falls back to `server.headers`. https://vite.dev/config/server-options ; https://vite.dev/config/preview-options
- So the dev server needs `server.headers: { "Cross-Origin-Opener-Policy": "same-origin", "Cross-Origin-Embedder-Policy": "require-corp" }`, and `vite preview` needs the same under `preview.headers`. COEP may be `credentialless` instead.
- With `require-corp`, every cross-origin resource needs a CORP header. Isolated iframes need their own COEP. https://developer.mozilla.org/docs/Web/HTTP/Reference/Headers/Cross-Origin-Embedder-Policy ; https://web.dev/articles/cross-origin-isolation-guide
- music2's web engine does not require them. Per `docs/architecture.md` WEB-7 and WEB-10, a page without COOP/COEP plays through a `MessagePort` instead of the `SharedArrayBuffer` ring. `player.mjs` checks `globalThis.crossOriginIsolated`.

---

## 4. Docs that coding agents use well

### 4.1 llms.txt

- **What it is.** Jeremy Howard proposed it on 2024-09-03; the page is now at v2.1.
  - Only an H1 is required. Then a blockquote summary, then H2 sections that list markdown links.
  - Each page should also have a `.md` version at the same URL.
  - The page claims "thousands of sites publish an llms.txt file" and names Mintlify, Lighthouse, and OpenAI's, Anthropic's and Gemini's developer docs.
  - https://llmstxt.org/
- **Spot check, 2026-12-07** (HTTP 200 for `/llms.txt`):
  - Found: vite.dev, threejs.org (it points to `/docs/llms.txt` and `/docs/llms-full.txt`), r3f.docs.pmnd.rs, react.dev, nextjs.org/docs, svelte.dev, bun.com, code.claude.com/docs, docs.anthropic.com, developers.cloudflare.com, docs.stripe.com, vercel.com.
  - Not found (404): tonejs.github.io, howlerjs.com, strudel.cc, itch.io.
- Next.js also serves every docs page as `.md`, and answers `Accept: text/markdown` with Markdown. https://nextjs.org/docs/app/guides/ai-agents
- **Unknown:** how often agents fetch `llms.txt` without being told to. I found no data.

### 4.2 AGENTS.md

- "A simple, open format for guiding coding agents". It is "stewarded by the Agentic AI Foundation under the Linux Foundation" and "used by over 60k open-source projects". https://agents.md/
- **Tools it lists:** Codex, Jules, Factory, Aider, goose, opencode, Zed, Warp, VS Code, Devin, Junie, Amp, Cursor, RooCode, Gemini CLI, Kilo Code, Phoenix, Semgrep, GitHub Copilot's coding agent, Ona, Windsurf, Augment Code.
- **Nested files:** "the closest one takes precedence".
- **Claude Code** (not on that list) reads `AGENTS.md` itself since v2.1.277, when there is no `CLAUDE.md`, `.claude/CLAUDE.md` or `CLAUDE.local.md` in the working directory or above it. https://code.claude.com/docs/en/memory
  - If both exist, the default is `CLAUDE.md` only. A setting, `claude-md-and-agents-md`, reads both.
  - A `CLAUDE.md` containing `@AGENTS.md` still works and never loads it twice.
  - A subdirectory's `AGENTS.md` loads when Claude reads a file there.

### 4.3 Claude Code specifics

**CLAUDE.md and `@path` imports** (https://code.claude.com/docs/en/memory):
- It loads `CLAUDE.md` from the working directory and every directory above, at launch.
- Files in subdirectories load "once Claude reads, writes, or edits another file in that subdirectory".
- "`@path/to/import`": "Relative paths resolve relative to the file containing the import". There is "a maximum depth of four hops".
- An import is "external when its path resolves outside your working directory". External imports need a one-time approval dialog.
- Inference: `@node_modules/<pkg>/AGENTS.md` is inside the project, so it needs no approval. Not tested.
- Size: "target under 200 lines per CLAUDE.md file". Imports "don't reduce its context cost". A `CLAUDE.md` over 4 MiB is skipped. HTML comments are stripped before loading.

**Skills** (https://code.claude.com/docs/en/skills):
- A skill is `SKILL.md`: YAML frontmatter (`description` decides when it is used), then instructions.
- Where Claude Code finds them:
  - `~/.claude/skills/<name>/SKILL.md` (personal).
  - `.claude/skills/` in the start directory and every parent up to the repo root.
  - Nested `.claude/skills/` folders, which load when Claude touches files there.
  - Folders passed with `--add-dir`.
  - Plugins, and the claude.ai account.
- The docs mention no discovery inside `node_modules`.
- Progressive loading: "skill descriptions are loaded into context … full skill content only loads when invoked".
- Limits: keep `SKILL.md` under 500 lines. `description` plus `when_to_use` is cut at 1,536 characters.
- Skills follow the Agent Skills open standard (https://agentskills.io/), "originally developed by Anthropic". Outside Claude Code only `name`, `description`, `license`, `compatibility`, `metadata` and `allowed-tools` are allowed.

**Plugins and marketplaces:**
- A plugin is a directory with `.claude-plugin/plugin.json`, plus `skills/`, `agents/`, `hooks/` and `.mcp.json`. https://code.claude.com/docs/en/plugins
- A marketplace is a repo with `.claude-plugin/marketplace.json`: `name`, `owner`, `plugins[]`. https://code.claude.com/docs/en/plugin-marketplaces
- Users add one with `claude plugin marketplace add <owner>/<repo>` (or `/plugin marketplace add`), then `claude plugin install <plugin>@<marketplace>`. Plugin skills are named `/plugin-name:skill`.
- Plugin sources include `github`, `git-subdir`, `url`, `archive`, `command` and **`npm`**. An `npm` source is "fetched with your npm client and unpacked without running install scripts". An npm *marketplace* source is "not yet implemented". https://code.claude.com/docs/en/plugins/marketplace-reference.md
- Install scope can be per project, through a committed `.claude/settings.json` (`enabledPlugins`, `extraKnownMarketplaces`). Each collaborator still installs the plugin on their own machine.
- An enabled plugin's skill names and descriptions sit in context every turn.
- **Getting a plugin suggested:**
  - Relevance signals: a marketplace entry can declare `manifestDeps`, for example a `package.json` that depends on your package. Claude Code then suggests the plugin. But for any marketplace, suggestions appear only after an admin allowlists it in managed settings (`pluginSuggestionMarketplaces`). That is an organization feature. https://code.claude.com/docs/en/plugins/relevance.md
  - CLI hints: a CLI can print `<claude-code-hint v="1" type="plugin" value="name@claude-plugins-official" />` to stderr when `CLAUDECODE` is set. This works "only if your plugin is listed in `claude-plugins-official`" (or another official name). It prompts once per plugin, in interactive sessions only. https://code.claude.com/docs/en/plugins/cli-hints.md

### 4.4 Context7 and other doc MCP servers

- **Context7** (Upstash):
  - MCP tools `resolve-library-id` and `query-docs`. There is also a `ctx7` CLI, and `npx ctx7 setup --claude` installs a skill instead of MCP.
  - An API key is "Recommended" and free.
  - Libraries are added by submission, with an optional `context7.json` in the repo.
  - Its API, parsing and crawling are private.
  - https://github.com/upstash/context7
- **DeepWiki MCP** (Cognition): `https://mcp.deepwiki.com/mcp`, with tools `read_wiki_structure`, `read_wiki_contents` and `ask_wiki_question`. A "free, remote, no-authentication-required service" for public repos. https://docs.devin.ai/work-with-devin/deepwiki-mcp
- **GitMCP**: `gitmcp.io/<owner>/<repo>` makes an MCP server from a GitHub repo. It reads `llms.txt`, `llms-full.txt` and the README. Pricing isn't stated. https://gitmcp.io/
- **Next.js** runs its own MCP endpoint at `/_next/mcp` in `next dev`. https://nextjs.org/docs/app/guides/ai-agents
- Roundups of doc MCP servers are mostly written by vendors, Context7 included. I didn't use them for rankings.

### 4.5 Libraries that ship agent docs inside their npm package

There is no single standard. Two live conventions:

**Next.js (16.2+)** (https://nextjs.org/docs/app/guides/ai-agents , updated 2026-12-01):
- Version-matched docs live in `node_modules/next/dist/docs/`. The `next@16.5.1` tarball has 752 files there, plus `dist/docs/llms.txt`.
- The tarball's root `AGENTS.md` holds the managed block.
- `create-next-app` writes the agent files. `next dev` "creates or updates the managed instructions" in the project's root `AGENTS.md`, between `<!-- BEGIN:nextjs-agent-rules -->` and `<!-- END:nextjs-agent-rules -->`.
- The block's text begins "This is NOT the Next.js you know … Read the relevant guide in `node_modules/next/dist/docs/` … before writing any code."
- This is on by default in 16.5+; `agentRules: false` turns it off. 16.1 and earlier use `npx @next/codemod agents-md`, which downloads the docs to `.next-docs/`.
- Next.js retired its knowledge skills in 16.3. It keeps workflow skills, installed with `npx skills add vercel/next.js --skill …` (skills.sh).
- Its structured errors list labeled fixes and link to per-error pages "written for agents to read".

**TanStack Intent** (https://tanstack.com/intent/latest/docs/overview):
- "a CLI for shipping and consuming Agent Skills as package artifacts".
- `npx @tanstack/intent list` scans installed dependencies, including Yarn PnP.
- `intent install` writes "lightweight `intent-skills` guidance" into `AGENTS.md` (the default), `CLAUDE.md` or `.cursorrules`. It adds hooks for Claude Code and Codex.
- Proof it ships: `@tanstack/db@1.0.0-rc.1.7` has keyword `tanstack-intent` and files like `skills/db-core/live-queries/SKILL.md` in its tarball.
- The blog post (2026-03-04) argues against version drift but gives no measured results. https://tanstack.com/blog/from-docs-to-agents

**Others:** `three@0.187.0` and `vite@8.4.1` ship no agent files in their tarballs (checked 2026-12-07). Both publish `llms.txt` on their websites instead.

### 4.6 What makes an agent use a library correctly: evidence and guidance

- **Vercel's evals** (Jude Gao, 2026-01-27). https://vercel.com/blog/agents-md-outperforms-skills-in-our-agent-evals
  - The tasks used Next.js 16 APIs that are not in training data.
  - Pass rates: baseline 53%; skill 53%; skill with explicit instructions 79%; **`AGENTS.md` docs index 100%**.
  - "The skill was never invoked in 56% of eval cases."
  - The index was cut from about 40 KB to 8 KB with no loss.
  - Key line: "IMPORTANT: Prefer retrieval-led reasoning over pre-training-led reasoning for any Next.js tasks."
  - Their advice: ship an `AGENTS.md` snippet; compress to an index that points at files; test with evals on APIs outside training data; keep skills for workflows the user triggers.
  - Caveat: these are a vendor's own evals.
- **Anthropic, "Writing effective tools for agents"** (2025-09-11): error responses should "clearly communicate specific and actionable improvements, rather than opaque error codes or tracebacks". Build evaluations and iterate. https://www.anthropic.com/engineering/writing-tools-for-agents
- **Anthropic's skill best practices.** https://platform.claude.com/docs/en/agents-and-tools/agent-skills/best-practices
  - Be concise. Concrete examples: "Examples convey the desired style and level of detail to Claude more clearly than descriptions alone."
  - Give templates, and one default rather than many options.
  - Use feedback loops: "Run validator → fix errors → repeat".
  - Provide utility scripts. Write verbose validation errors that name the valid choices.
  - Keep references one level deep, and put a contents list at the top of files over 100 lines.
  - "Create evaluations BEFORE writing extensive documentation."
- **Research on rarely used APIs.** Jain et al., "On Mitigating Code LLM Hallucinations with API Documentation" (arXiv 2407.09726, ICSE-SEIP 2025):
  - GPT-4o made "only 38.58% valid low frequency API invocations".
  - Retrieved docs raised that to 47.94%, but weak retrieval hurt common APIs by 39.02 points.
  - music2's API is new, so it is "low frequency" (inference).
  - https://arxiv.org/abs/2407.09726
- **Types.** Mündler et al., "Type-Constrained Code Generation with Language Models" (PLDI 2025):
  - Constraining generation by TypeScript types "reduces compilation errors by more than half".
  - 94% of compilation errors were failed type checks.
  - This supports shipping precise `.d.ts` files, which agents check with `tsc` (inference).
  - https://arxiv.org/abs/2504.09246
- **Runnable templates.** Next.js (`create-next-app`) and TanStack scaffold the agent files into new projects. I found no controlled study of templates against reference docs. Unknown.

---

## 5. The typical "vibe coded" Three.js game, 2025–2026

**Starters:**
- The three.js manual recommends Vite: `npm install --save three`, `npm install --save-dev vite`, `npx vite`. https://threejs.org/manual/en/installation (summary from search; the page body didn't load directly)
- React Three Fiber: `npm create vite my-app` (React), then `npm install three @react-three/fiber`. "@react-three/fiber@9 pairs with react@19." https://r3f.docs.pmnd.rs/getting-started/installation
- Weekly npm downloads, 2026-11-30 to 2026-12-06 (https://api.npmjs.org/downloads/point/last-week/<pkg>):

| Package | Downloads per week |
|---|---|
| `three` | 42.1 M |
| `@react-three/fiber` | 9.3 M |
| `@react-three/drei` | 6.1 M |
| `phaser` | 0.81 M |
| `vite` | 308.7 M (all uses) |

- Many community starters pair Vite with three or with R3F (for example Viber3D: R3F, Vite, Koota and Zustand). No single one dominates in what I found.

**How people build them:**
- **EnzeD/vibe-coding** ("Ultimate Guide to Vibe Coding", about 4.8k stars, updated 2026-05-25) uses "Vite + ThreeJS and WebSocket for a multiplayer 3D game" as its example stack. It recommends Claude Code or Codex. It keeps a `memory-bank/` folder of docs (design, tech stack, plan, progress, architecture) that the agent re-reads before each step. https://github.com/EnzeD/vibe-coding
- **Simon Willison** (2026-10-28) built four browser games with Claude or Claude Code, in three.js (sometimes Phaser) and plain HTML/JS, with no build tool mentioned. He hosts them on GitHub Pages or Cloudflare Pages, and the music "came from the model". https://simonwillison.net/2026/oct/28/vibe-game-development
- **Cursor Vibe Jam 2026** (deadline 2026-05-01): "At least 90% of the code has to be written by AI". The game must be on the web "without any login or signup and free-to-play", preferably on "its own domain or subdomain". "NO loading screens and heavy downloads (!!!)". "usually ThreeJS is recommended". https://vibejam.com/2026/

**How they add audio today:**
- Weekly downloads (same week): `howler` 1.50 M, `standardized-audio-context` 786 K (Tone.js depends on it), `tone` 413 K, `@pixi/sound` 50 K, `zzfx` 16 K, `jsfxr` 3.8 K.
- Patterns seen:
  - Howler for music and effects, with three.js `PositionalAudio` for 3D sound (three.js forum; Howler's GitHub discussion #1645).
  - Generated files: the EnzeD guide suggests Suno or ElevenLabs for music and ElevenLabs for effects.
  - Fully procedural Web Audio. A Global Game Jam 2026 entry built with Claude Code, Three.js 0.170, TypeScript and Vite made "every sound … procedurally generated". https://dev.to/furic/building-unmask-the-city-a-solo-game-jam-journey-with-ai-pair-programming-44b4
- A Claude Code-for-games blog says agents leave you at "the asset wall", music and sound included. https://sorceress.games/blog/is-claude-code-vibe-coding-and-what-that-means-for-games
- **Unknown:** what share of these games use each approach. I found no survey.

**Where they host:**
- **GitHub Pages.** It can't set custom headers. A GitHub staff comment says Pages "does not support customizing HTTP headers". The COOP/COEP request (community discussion #13309) has no date. The workaround is `coi-serviceworker` (MIT): it reloads the page on first load, must be its own file on your own origin, and needs HTTPS. https://github.com/orgs/community/discussions/13309 ; https://github.com/gzuidhof/coi-serviceworker
- **itch.io.**
  - Upload a ZIP with `index.html`: at most 1,000 files, 500 MB in total and 200 MB per file.
  - Use relative paths; names are case-sensitive.
  - The CDN gzips `.wasm` and `.js` itself, and `.br` files are served as Brotli.
  - Games run in an iframe.
  - https://itch.io/docs/creators/html5
  - A "SharedArrayBuffer support" checkbox adds COOP/COEP (itch.io's own post; one user reported in 2023 that an origin-trial token had expired; current state unknown). https://itch.io/t/2025776/experimental-sharedarraybuffer-support
- **Vercel** (`vercel.json` headers) and **Netlify** (`_headers`) can set COOP/COEP. https://vercel.com/docs/cdn-security/cross-origin-isolation
- **Bolt.new** publishes to its own hosting by default, with Netlify optional. https://support.bolt.new/building/deploy . Netlify says more than 1 M Bolt sites were deployed in the five months after the integration launched. https://www.netlify.com/press/bolt-netlify-1-million-ai-generated-websites
- Bolt runs the project in WebContainers, where native code can't run (section 1.3).

---

## 6. npm naming

Read-only lookups, 2026-12-07 at about 14:00 UTC:

| Lookup | Result | Meaning |
|---|---|---|
| `GET https://registry.npmjs.org/music2` | 404 `{"error":"Not found"}` | No package named `music2`. |
| `GET https://registry.npmjs.org/@music2%2fweb`, `@music2%2fcli` | 404 | No packages in the scope. |
| `GET https://registry.npmjs.org/-/org/music2/package` | 404 `{"error":"Scope not found"}` | The same answer as for a made-up scope (`zzqqxxnotascope123`). For real scopes, both users and orgs (`esbuild`, `sindresorhus`, `m2`), this endpoint lists packages. So no npm user or org named `music2` appears to exist. |
| `GET https://registry.npmjs.org/-/v1/search?text=scope:music2` | 0 results | Same. |
| `music-2`, `music_2`, `music.2`, `music1`, `music3` | 404 | No punctuation twins. |
| `music` | 200 (exists) | |
| `m2` | 200: "Lightweight Mocha Clone" | Unscoped `m2` is taken. |
| `-/org/m2/package` | `{"myfirstmodule":"write"}` | The **`@m2` scope belongs to the npm user `m2`** (maintainer of `myfirstmodule`, created 2013-09-03). The repo's pack names (`@m2/keys` and others) can't be published to npm under that scope. |
| `music2-gen` | 200 | Exists. Version 0.4.0, first published 2026-09-29, repo `lidge-ai/music2-gen`. Its description: "The music CLI for coding agents: write a song in mini-notation, render it offline, and see it as numbers and pictures." Keywords include `claude-code` and `strudel`. A similar name and a similar pitch. |

The npmjs.com web pages (`/package/music2`, `/org/music2`) returned a Cloudflare challenge (HTTP 403), so I couldn't check them there.

Caveats:
- npm refuses new names that are "too similar" to existing ones. The 2018 rule removes punctuation and compares. https://blog.npmjs.org/post/168978377570/new-package-moniker-rules
- In 2026 npm refused `audio-encode` as "too similar to existing package audio-decode" (npm/cli#9134). `--dry-run` doesn't detect this (npm/cli#9188, open). So a 404 doesn't prove `music2` can be published while `music` exists.
- npm's advice is to publish under your own scope; scoped names aren't checked against unscoped ones.
- Nothing was created, reserved or published.
