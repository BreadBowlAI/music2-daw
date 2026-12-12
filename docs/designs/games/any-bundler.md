# @music2/web with any build tool

**In short**
- **The aim.** `@music2/web` plays in a page built with any framework or build tool, and in a page with none. On 2026-12-12 the owner asked: "Make it work with all frameworks", but "I don't want the CI to be too long." One track, `any-bundler`, rules WEB-48 to WEB-53, and WEB-16 and WEB-31 tightened.
- **The package has two special files:** the engine, `engine.wasm`, and its Worker, `worker.mjs`, which imports four modules of its own. A build tool must carry both into the built site. Vite, webpack 5, Next.js and Parcel do (Parcel once the package names a `main`); Rollup and esbuild don't.
- **One way that works anywhere:** copy the two files into the site, `npx @music2/web copy-engine public/music2-web`, and tell the page where they are, `engineFiles("/music2-web/")`, before it opens a song. As pdf.js's `workerSrc`, ffmpeg.wasm's `coreURL` and onnxruntime-web's `wasmPaths` do.
- **A watch command** for setups without the Vite plugin: `npx @music2/web export audio/music --web public/music --watch` makes the bundle again after each change to the song.
- **One browser suite, `web-bundlers`,** builds a tiny page with each tool and plays a song in it. It runs every night, and in the merge queue (or a pull request's whole run) only when the change touches `core/web/` or the suite's own files.
- **Status:** the owner said yes to the goal and the tools on 2026-12-12; this note is the shape the track builds.

## Words used here

| Word | Meaning |
|---|---|
| build tool | a program that gathers a site's code into a few files: Vite, webpack, Parcel, Rollup, esbuild; Next.js runs Turbopack (or webpack) |
| carry | copy a file the code names into the built site, and write its new address into the code |
| the engine's files | `engine.wasm`, and `worker.mjs` with the modules it imports |
| escape hatch | one call that tells the package where its files are, for a tool that doesn't carry them |
| CDN | a site that serves npm packages as files, such as jsDelivr |

## 1. What each tool does today

`@music2/web` names its two files the way build tools look for (WEB-16): `new Worker(new URL("./worker.mjs", import.meta.url), { type: "module" })` and `new URL("./engine.wasm", import.meta.url)`. The worklet comes inside the script, from a Blob, so no tool has to find it. Tried in the track on a tiny page that opens `templates/starter`'s bundle and plays it from a click, built minified, then served without and with the two headers for shared memory:

| Tool | The Worker | `engine.wasm` | Plays |
|---|---|---|---|
| Vite 8 | bundled, with its imports | carried | yes (web-vite) |
| webpack 5.113 | bundled, with its imports | carried | yes, no setting |
| Next.js 16.4, Turbopack (its default) | bundled | carried | yes, in a client component: a static import, or one inside `useEffect` |
| Next.js 16.4, `--webpack` | bundled | carried | yes (by hand, not in the suite) |
| Parcel 2.16 | — | — | no: "Failed to resolve '@music2/web'". Parcel reads a package's `exports` only when a project turns it on (`packageExports`), and the package names no `main` |
| Parcel 2.16, with a `main` | bundled | carried | yes |
| Rollup 4.68 | left as it is: `./worker.mjs` beside the built script, which isn't there | left as it is | no: "The engine's Worker stopped: [object Event]" |
| Rollup 4.68 with `@web/rollup-plugin-import-meta-assets` | copied as it is, so its four imports are missing | carried | no, the same words |
| esbuild 0.28 | left as it is | left as it is | no, the same words |
| no build tool, the package on another site (a CDN) | a Worker from another site, which browsers refuse | fetched with CORS | no |

## 2. The fixes

1. **`main` in `package.json`** (WEB-16, tightened): `"main": "./js/index.mjs"` beside `exports`, so a tool that reads only `main` (Parcel unless told otherwise) finds the package. `exports` still wins wherever it is read. A fix in the package, not a setting for each game.
2. **The escape hatch** (WEB-48): `engineFiles(where)`, exported by `@music2/web`. `where` is the folder that holds the engine's files (`"/music2-web/"`, a `URL`, or an address on another site), or `{ engine, worker }`, each file's own address, for a tool that renames files; `null` goes back to the package's own. Relative addresses are read from the page's address, as `open()`'s are. It holds for every Worker started after it: `open`, `gameAudio`, `load`, and a Worker started again after a stuck sound. The literals of WEB-16 stay, written in place, so tools that carry the files still do; the hatch's addresses are used instead of them when given.
   - A Worker on another site (a CDN) is started from a Blob on the page's own site whose one line imports it: browsers start a Worker only from their own site, but a module Worker may import from another, with CORS.
   - A Worker that doesn't start says why, in words, and the fix: "The engine's Worker didn't start: this build tool didn't carry its file (esbuild and Rollup don't). Copy @music2/web's engine into your site with npx @music2/web copy-engine <folder>, then call engineFiles("<that folder's address>") before open() or gameAudio()." Today it says "[object Event]".
3. **The copy command** (WEB-49): `npx @music2/web copy-engine <folder>` copies the engine's files into `<folder>`, making it if need be, and says what to call. It is the launcher's own (WEB-31), in Node: it needs no `m2`, so it works on Windows too. What it copies is `worker.mjs` and every module it imports, found by reading their imports, never a list kept by hand, and `engine.wasm`.
4. **One file for the Worker? Not now.** It would let Rollup's usual assets plugin carry the Worker as it is, and make a copy two files. But the Worker shares three modules with the page (`bundle.mjs`, `engine.mjs`, `ring.mjs`), so one file means moving them into it and importing the page's parts from it, with no build step (WEB-9). webpack, Parcel, Vite and Turbopack follow the imports already; esbuild carries nothing either way; and the copy command copies six files as easily as two. If Rollup users ask, it is a step of its own.
5. **The watch command** (WEB-50): `m2 export <song> --web <folder> --watch`, in `m2` itself, so it works wherever `m2` does (`npx @music2/web export …` passes it on). It exports once, then again after each change to the song, with the app's own rule for changes from outside (WRITE-19: quiet for 150 ms, each file the same on two looks, git not writing). Each export goes into a new folder beside `<folder>`, which then takes its place, so a page never reads a half-written bundle. A song that doesn't build says `m2`'s words, keeps the last bundle and waits for the next change. `<folder>` must be new, empty, or a bundle `m2` wrote before (so `--watch` started again just goes on). Ctrl-C stops it. The Vite plugin keeps its own watch (WEB-34).

## 3. The suite and its tier

`web-bundlers` (WEB-51), kind `web` (Chrome), builds one tiny page for each setup from the same few lines and plays `templates/starter`'s bundle from a click, as `web-vite` does (vitelib's `playGame`: the play state, the time states moving on, and the Worker's first 2 s the render's bits), without and with the two headers:

| Setup | How it is built | Its setting |
|---|---|---|
| Next.js | `next build` of an App Router page, a client component, `output: "export"` | none |
| webpack | webpack's Node API, `mode: "production"` | none |
| Parcel | `@parcel/core`'s API, from `index.html` | none (the package's `main`) |
| Rollup | Rollup's API with `@rollup/plugin-node-resolve`, then `copy-engine` | `engineFiles` |
| esbuild | esbuild's API, `bundle`, ESM, then `copy-engine` | `engineFiles` |
| no build tool, from a CDN | a plain page on one site importing the package from another, served with CORS as jsDelivr serves it | `engineFiles` with the other site's address |

The tools are in `e2e/package.json`, installed once with the rest; Next.js, which must find its packages in the page's own folder, gets them as hard links. About 30 s in all here.

**Its tier** (WEB-52): every night, and on a pull request or in the merge queue only when the change touches one of the files its entry's `paths` names: `core/web/`, its own `.mjs`, its fixtures, `e2e/package.json` and `e2e/package-lock.json`. `e2e/run.mjs` takes the change as `--changed <file>`, a list of paths; without it, nothing is left out. `ci/pr.sh changes` already finds the change (as `ci/docs-only.sh` does, from the merge base); it now also writes the list as an output, which the suites jobs pass on (`M2_CHANGED`), and `ci/pr.sh suites` finds it itself when run by hand. A run the gate leaves out is named at the start and at the end, with why, as PART runs are; it counts as neither ok nor failed.

## 4. What the guide will say

`web-page.md` and `games.md` lead with the way that works anywhere: export the song into the site's public folder, give the player its address, and, when the build tool doesn't carry the engine's files, copy them and call `engineFiles`. Vite's plugin comes after it, as the shortcut it is. A short table names each tool, whether a suite tries it, and the one setting it needs, with a line for React (open in an effect, close when the component goes) and Next.js (the same, in a client component). The package carries both pages (WEB-37); `web-reference.md` is made again from `index.d.ts` (WEB-53).
