#!/usr/bin/env node
// ci/reference.mjs: the guide's reference pages made from TypeScript (AGENT-39, AGENT-40).
// docs/guide/web-reference.md holds every export of @music2/web, from its types
// (core/web/js/index.d.ts, core/web/js/vite.d.ts, core/web/client.d.ts); docs/guide/sdk-reference.md
// what a song's code calls, @m2/core (core/script/sdk/core.ts) and std's modules (std/src/*.ts).
// Each export is its signature as TypeScript, then its doc comment; each member of its types the
// same way; a component its call, its id and its values as declared.
//
//   node ci/reference.mjs gen     writes both pages (ci/guide.sh gen runs it)
//   node ci/reference.mjs check   exit 1 when a committed page isn't what the code makes now
//                                 (ci/pr.sh quick's "reference" row)
//
// As a module (ci/reference-test.mjs): typescript(), make(spec, ts, root), fresh(specs, ts, root)
// and pages(root).
//
// In short: read with the TypeScript compiler of the app's code editor, the one Monaco bundles, in
// web/node_modules (run the web build first): no other dependency. Every export and member a page
// shows must have a doc comment, else it fails, naming each by its file and line. Exit 0 when
// good, 1 when not, 2 on a usage error.

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { slug } from "./mdlib.mjs";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
/** Where Monaco keeps its TypeScript, as web/scripts/tsc-monaco.mjs finds it. */
const MONACO = "web/node_modules/monaco-editor/esm/vs/languages/features/typescript/lib";
/** Where the lib files seem to be, for the compiler host: read from Monaco's own copies. */
const LIBS = "/__monaco_lib__";
/** Each TypeScript's lib files, by their names. */
const libsOf = new WeakMap();

/** The TypeScript compiler of the app's code editor (Monaco's), or a throw that says how to get it. */
export async function typescript(root = ROOT) {
  const lib = path.join(root, MONACO);
  if (!fs.existsSync(path.join(lib, "typescriptServices.js"))) {
    throw new Error(`ci/reference.mjs reads TypeScript with the code editor's compiler, in ${MONACO}: run (cd web && npm ci) first`);
  }
  const { typescript: ts } = await import(pathToFileURL(path.join(lib, "typescriptServices.js")).href);
  const { libFileMap } = await import(pathToFileURL(path.join(lib, "lib.js")).href);
  libsOf.set(ts, libFileMap);
  return ts;
}

// ---------------------------------------------------------------- the two pages

/** @m2/core's exports, in groups: a track's own calls first. Any export not named here goes last. */
const CORE_GROUPS = [
  {
    title: "tracks, lanes and time",
    names: ["track", "bus", "stinger", "song", "TrackOptions", "Ctx", "BusCtx", "LaneOptions", "time", "Time", "feed", "key"],
  },
  { title: "game values", names: ["value", "ValueOptions"] },
  {
    title: "signals and units",
    names: [
      "Signal", "Audio", "Control", "Events", "Mask", "Value", "Unit", "AudioKind", "ControlKind", "EventsKind", "Quantity", "Spelling",
      "hz", "khz", "db", "linear", "semis", "secs", "ms", "beats", "frac", "bipolar", "scalar", "bpm",
      "Choice", "ChoiceKind", "Switch", "SwitchKind", "Keyset", "KeysetKind",
    ],
  },
  {
    title: "voices, kernels and plugins",
    names: ["poly", "PolyOptions", "Note", "kernel", "KernelNode", "KernelSettings", "file", "Region", "plugin", "feedback", "Feedback"],
  },
  {
    title: "components",
    names: [
      "component", "Descriptor", "control", "ControlDecl", "port", "PortDecl", "setting", "SettingDecl", "each", "EachDecl",
      "signature", "Signature", "Params", "BodyParams", "CallOptions", "Call", "Kit", "KitTrack", "withUnit", "unitOf", "busOf",
    ],
  },
  {
    title: "views and pictures",
    names: [
      "view", "ViewDecl", "axis", "Axis", "AxisOptions", "live", "Live", "Tone", "Shape", "knob", "KnobMove", "Moves",
      "Painter", "Heard", "Played", "PictureCode", "Pictures", "PictureDecl",
    ],
  },
];

/** The two pages: what each is made from, and its words around what the code says. */
export function pages(root = ROOT) {
  const std = fs
    .readdirSync(path.join(root, "std/src"))
    .filter((f) => f.endsWith(".ts"))
    .sort()
    .map((f) => ({ name: `std/${f.slice(0, -3)}`, file: `std/src/${f}`, package: "std" }));
  return [
    {
      page: "docs/guide/web-reference.md",
      title: "@music2/web reference",
      from: ["core/web/js/index.d.ts", "core/web/js/vite.d.ts", "core/web/client.d.ts"],
      short: [
        "Every export of `@music2/web`, the package that plays music2 songs in a web page or a game: each function and its options, each method, property and event of what it gives, and what it throws.",
        "Each is its TypeScript, then what it does. How to use them, with examples: [A song in your web page](web-page.md) and [Sound and music for a web game](games.md).",
      ],
      intro: [
        "A page imports what it calls from `@music2/web` (`import { gameAudio } from \"@music2/web\"`), a game's `vite.config.ts` the plugin from `@music2/web/vite`, and a game's TypeScript knows a song's import (`?music2`) from `@music2/web/client`. A number is in the unit its words say: beats are quarter notes, from the song's start.",
      ],
      modules: [
        { name: "@music2/web", file: "core/web/js/index.d.ts" },
        { name: "@music2/web/vite", file: "core/web/js/vite.d.ts" },
        { name: "@music2/web/client", file: "core/web/client.d.ts" },
      ],
    },
    {
      page: "docs/guide/sdk-reference.md",
      title: "Song code reference",
      from: ["core/script/sdk/core.ts", "std/src/*.ts"],
      short: [
        "Every function and type a song's code imports: `@m2/core`, the SDK (`track`, `poly`, `component`…), and std's blocks (`std/dsp`, `std/filter`…), each with its arguments.",
        "Each is its TypeScript, then what it does; a block of std also lists its knobs and settings, each with its unit, default and range. How a song is written, with examples: [How a song is written](code.md).",
      ],
      intro: [
        "A song's code imports these, as `import { track } from \"@m2/core\"` and `import { lowpass } from \"std/filter\"`, and its `music2.toml` lists the packages it uses ([How a song is written](code.md)). A number written with a unit is a quantity (`hz(440)`); a plain number fits any unit. A block of std is a component: its call is the first line, and its knobs (controls) and settings are in its table, each declared as its code declares it, its default first and its range after (`control.hz(1000).range(20, 20000)` is 1000 Hz unless given, a knob from 20 Hz to 20 kHz). The instruments and effects of music2's packs, and their sounds, are on [Sounds and effects](sounds.md).",
      ],
      tsconfig: "core/script/sdk/check/tsconfig.json",
      modules: [{ name: "@m2/core", file: "core/script/sdk/core.ts", groups: CORE_GROUPS }, ...std],
    },
  ];
}

// ---------------------------------------------------------------- reading the code

/** The program of `spec`'s modules, read as its compiler options say, and their checker. */
function load(spec, ts, root) {
  const libs = libsOf.get(ts);
  if (!libs) throw new Error("ci/reference.mjs: get the compiler from typescript() first");
  const read = (f) => (f.startsWith(`${LIBS}/`) ? libs[path.basename(f)] : fs.existsSync(f) && fs.statSync(f).isFile() ? fs.readFileSync(f, "utf8") : undefined);
  const exists = (f) => read(f) !== undefined;
  let options;
  if (spec.tsconfig) {
    const at = path.join(root, spec.tsconfig);
    const json = ts.parseConfigFileTextToJson(at, fs.readFileSync(at, "utf8"));
    options = ts.parseJsonConfigFileContent(json.config, { useCaseSensitiveFileNames: true, readDirectory: () => [], fileExists: exists, readFile: read }, path.dirname(at), undefined, at).options;
  } else {
    const base = { target: "es2022", module: "esnext", moduleResolution: "bundler", lib: ["es2022", "dom"], strict: true, noEmit: true, skipLibCheck: true, baseUrl: "." };
    options = ts.convertCompilerOptionsFromJson({ ...base, ...(spec.compilerOptions ?? {}) }, root).options;
  }
  const host = {
    getSourceFile: (f, target) => {
      const text = read(f);
      return text === undefined ? undefined : ts.createSourceFile(f, text, target, true);
    },
    getDefaultLibFileName: () => `${LIBS}/lib.d.ts`,
    getDefaultLibLocation: () => LIBS,
    writeFile: () => {},
    getCurrentDirectory: () => root,
    getCanonicalFileName: (f) => f,
    useCaseSensitiveFileNames: () => true,
    getNewLine: () => "\n",
    fileExists: exists,
    readFile: read,
    directoryExists: (d) => d.startsWith(LIBS) || (fs.existsSync(d) && fs.statSync(d).isDirectory()),
    realpath: (f) => (f.startsWith(LIBS) ? f : fs.realpathSync(f)),
  };
  const files = spec.modules.map((m) => path.join(root, m.file));
  for (const f of files) if (!fs.existsSync(f)) throw new Error(`ci/reference.mjs: ${path.relative(root, f)} isn't there`);
  const program = ts.createProgram({ rootNames: files, options, host });
  return { program, checker: program.getTypeChecker() };
}

/**
 * What a page is made of, before it is words: each module's exports, each an entry. An entry is
 * `{ key, name, heading, blocks: [{ code: [lines], doc }], extra: [lines], members: [entries] }`,
 * `doc` its doc comment's words (null when it has none).
 */
function read(spec, ts, root) {
  const { program, checker } = load(spec, ts, root);
  const missing = [];
  const modules = spec.modules.map((m) => readModule(m, ts, root, program, checker, missing));
  if (missing.length) {
    throw new Error(`Every export and member ${spec.page} shows needs a doc comment, which its hover shows too. Write one for each:\n${missing.join("\n")}`);
  }
  return modules;
}

/** One module's entries, in its file's order, grouped as `m.groups` says. */
function readModule(m, ts, root, program, checker, missing) {
  const sf = program.getSourceFile(path.join(root, m.file));
  const r = reader(ts, checker, sf, root, missing, m);
  const entries = [];
  const reexports = [];
  let defaults = [];
  const statements = [...sf.statements];
  // An ambient module (`declare module "*?music2"`) is one entry, whole.
  for (let i = 0; i < statements.length; i++) {
    const s = statements[i];
    if (ts.isModuleDeclaration(s) && ts.isStringLiteral(s.name)) {
      entries.push(r.ambient(s));
      continue;
    }
    if (ts.isExportAssignment(s) && ts.isIdentifier(s.expression)) {
      defaults.push(s.expression.text);
      continue;
    }
    if (ts.isExportDeclaration(s)) {
      if (s.exportClause && ts.isNamedExports(s.exportClause) && s.moduleSpecifier) {
        reexports.push({ names: s.exportClause.elements.map((e) => e.name.text), from: s.moduleSpecifier.text });
      }
      continue;
    }
    if (!exported(ts, s) || r.internal(s)) continue;
    if (ts.isFunctionDeclaration(s)) {
      // Overloads: every declaration of the name, but the implementation when there are overloads.
      const name = s.name.text;
      const all = [s];
      while (i + 1 < statements.length && ts.isFunctionDeclaration(statements[i + 1]) && statements[i + 1].name?.text === name) all.push(statements[++i]);
      const shown = all.length > 1 ? all.filter((d) => !d.body) : all;
      if (name.startsWith("__")) continue;
      entries.push(r.fn(name, shown));
    } else if (ts.isInterfaceDeclaration(s)) {
      entries.push(r.iface(s));
    } else if (ts.isTypeAliasDeclaration(s)) {
      entries.push(r.alias(s));
    } else if (ts.isClassDeclaration(s)) {
      entries.push(r.cls(s));
    } else if (ts.isVariableStatement(s)) {
      for (const d of s.declarationList.declarations) {
        if (ts.isIdentifier(d.name) && !d.name.text.startsWith("__")) entries.push(r.variable(s, d));
      }
    }
  }
  for (const name of defaults) {
    const e = entries.find((x) => x.name === name);
    if (e) e.extra.push(`It is the module's default export too: \`import ${name} from "${m.name}"\`.`);
  }
  // Groups, in the spec's order; whatever no group names, last.
  let groups;
  if (m.groups) {
    const byName = new Map(entries.map((e) => [e.name, e]));
    groups = m.groups.map((g) => ({
      title: `${g.title[0].toUpperCase()}${g.title.slice(1)} (${m.name})`,
      entries: g.names.map((n) => {
        const e = byName.get(n);
        if (!e) throw new Error(`ci/reference.mjs: ${m.name}'s group "${g.title}" names ${n}, which ${m.file} doesn't export (or marks @internal)`);
        byName.delete(n);
        return e;
      }),
    }));
    if (byName.size) groups.push({ title: `More of ${m.name}`, entries: [...byName.values()] });
  } else {
    groups = [{ title: m.name, entries }];
  }
  return { name: m.name, file: m.file, intro: r.intro(), groups, reexports };
}

/** Whether statement `s` is exported (`export …`, or inside an ambient module). */
function exported(ts, s) {
  return (ts.getCombinedModifierFlags(ts.isVariableStatement(s) ? s.declarationList.declarations[0] : s) & ts.ModifierFlags.Export) !== 0 ||
    (s.modifiers ?? []).some((x) => x.kind === ts.SyntaxKind.ExportKeyword);
}

/** What reads the entries of one source file. */
function reader(ts, checker, sf, root, missing, mod) {
  const text = sf.text;
  const where = (node) => `${path.relative(root, sf.fileName)}:${sf.getLineAndCharacterOfPosition(node.getStart(sf)).line + 1}`;
  const F = ts.TypeFormatFlags.NoTruncation | ts.TypeFormatFlags.UseAliasDefinedOutsideCurrentScope;

  /** The doc comment just before `node` (its last `/** … *\/`), raw, or null. */
  function rawDoc(node) {
    const docs = ts.getJSDocCommentsAndTags(node).filter((d) => d.kind === ts.SyntaxKind.JSDoc);
    if (docs.length) return docs[docs.length - 1].getText(sf);
    // Nodes the parser hangs no JSDoc on (a mapped type's member): the comment before it.
    const ranges = ts.getLeadingCommentRanges(text, node.pos) ?? [];
    const last = ranges.filter((c) => text.startsWith("/**", c.pos)).pop();
    return last ? text.slice(last.pos, last.end) : null;
  }
  const internal = (node) => /@internal\b/.test(rawDoc(node) ?? "");
  /** The doc comment of `node` in words, or null; a missing one noted as `what`'s. */
  function doc(node, what, { need = true } = {}) {
    const raw = rawDoc(node);
    const w = raw === null ? null : words(raw);
    if (need && !w) missing.push(`${where(node)}: ${what} has no doc comment`);
    return w;
  }

  /** `node`'s source text from `from` to `to`, its comments taken out, its lines' common indent too. */
  function code(node, from = node.getStart(sf), to = node.end, edits = []) {
    // Each comment cut out, and each edit `[start, end, words]` put in place of its text.
    const cut = [...edits];
    const visit = (n) => {
      for (const at of [n.pos, n.end]) {
        for (const c of [...(ts.getLeadingCommentRanges(text, at) ?? []), ...(ts.getTrailingCommentRanges(text, at) ?? [])]) {
          if (c.pos >= from && c.end <= to) cut.push([c.pos, c.end, ""]);
        }
      }
      for (const child of n.getChildren(sf)) visit(child);
    };
    visit(node);
    cut.sort((a, b) => a[0] - b[0]);
    let out = "";
    let at = from;
    for (const [a, b, put] of cut) {
      if (a < at) continue;
      out += text.slice(at, a) + put;
      at = b;
    }
    out += text.slice(at, to);
    const lines = out.split("\n").map((l) => l.trimEnd()).filter((l, i) => i === 0 || l.trim() !== "");
    const indent = Math.min(...lines.slice(1).map((l) => /^ */.exec(l)[0].length), Infinity);
    return lines.map((l, i) => (i === 0 || indent === Infinity ? l : l.slice(indent))).join("\n").trim();
  }
  /** Source text on one line: its line breaks and their indents made one space, as it reads. */
  const oneLine = (s) =>
    s
      .replace(/\s*\n\s*/g, " ")
      .replace(/ \./g, ".")
      .replace(/([([]) /g, "$1")
      .replace(/ ([)\]])/g, "$1")
      .replace(/,([)\]}])/g, "$1")
      .replace(/, ([)\]])/g, "$1");
  /** A declaration's text without `export`, `declare` or `default` in front. */
  const bare = (s) => s.replace(/^((export|declare|default)\s+)+/, "");
  /**
   * A function's or a method's signature as a call sees it, up to its body: a parameter with a
   * default is `name?: Type` (`opts: PolyOptions = {}` is `opts?: PolyOptions`), and a `this`
   * parameter, which no call passes, isn't shown.
   */
  function signature(d) {
    const edits = [];
    const ps = d.parameters ?? [];
    ps.forEach((p, i) => {
      if (ts.isIdentifier(p.name) && p.name.text === "this") {
        edits.push([p.getStart(sf), i + 1 < ps.length ? ps[i + 1].getStart(sf) : p.end, ""]);
      } else if (p.initializer) {
        const type = p.type ? oneLine(code(p.type)) : checker.typeToString(checker.getTypeAtLocation(p), undefined, F);
        edits.push([p.getStart(sf), p.end, `${p.dotDotDotToken ? "..." : ""}${p.name.getText(sf)}?: ${type}`]);
      }
    });
    return `${bare(code(d, d.getStart(sf), d.body ? d.body.getStart(sf) : d.end, edits)).replace(/;$/, "")};`;
  }

  /** Signatures and their doc comments, each doc comment after the signatures it covers. */
  function blocks(decls, what, print) {
    const out = [];
    let pending = [];
    for (const d of decls) {
      const w = doc(d, what, { need: false });
      pending.push(print(d));
      if (w) {
        out.push({ code: pending, doc: w });
        pending = [];
      }
    }
    if (pending.length) {
      if (out.length) out[out.length - 1].code.push(...pending);
      else {
        missing.push(`${where(decls[0])}: ${what} has no doc comment`);
        out.push({ code: pending, doc: null });
      }
    }
    return out;
  }

  const entry = (key, name, heading, b, more = {}) => ({ key, name, heading, blocks: b, extra: [], members: [], ...more });

  /** A function, its overloads together. */
  function fn(name, decls) {
    return entry(`${mod.name}:${name}`, name, `${name}()`, blocks(decls, name, signature));
  }

  /** The members of an interface, a type literal or a class, `owner.name` each, overloads together. */
  function members(owner, list, { cls = false } = {}) {
    const out = [];
    const seen = new Map();
    for (const m of list) {
      if (!m.name || internal(m)) continue;
      if (cls && (ts.isConstructorDeclaration(m) || ts.getCombinedModifierFlags(m) & (ts.ModifierFlags.Private | ts.ModifierFlags.Protected))) continue;
      if (ts.isIndexSignatureDeclaration(m)) continue;
      const name = ts.isComputedPropertyName(m.name) ? null : m.name.text;
      if (name === null || name === undefined || name.startsWith("__")) continue;
      if (cls && (m.modifiers ?? []).some((x) => x.kind === ts.SyntaxKind.DeclareKeyword)) continue;
      const callable = ts.isMethodSignature(m) || ts.isMethodDeclaration(m);
      const group = seen.get(name);
      if (group) {
        group.decls.push(m);
        continue;
      }
      const g = { name, callable, decls: [m] };
      seen.set(name, g);
      out.push(g);
    }
    const print = (m) => (m.parameters ? signature(m) : `${code(m).replace(/;$/, "")};`);
    return out.map((g) => {
      const what = `${owner}.${g.name}`;
      const e = entry(`${mod.name}:${what}`, what, `${what}${g.callable ? "()" : ""}`, blocks(g.decls, what, print));
      // A property whose type is an object of its own, a member of which says what it is: its members too.
      const m = g.decls[0];
      if (!g.callable && m.type && ts.isTypeLiteralNode(m.type) && m.type.members.some((x) => rawDoc(x))) {
        e.blocks[0].code = [`${code(m, m.getStart(sf), m.type.getStart(sf))} { … };`];
        e.members = members(what, m.type.members);
      }
      return e;
    });
  }

  /** The text of a declaration up to its `{`: `interface Song`, `class Signal<K = unknown>`. */
  function head(node) {
    const brace = node.getChildren(sf).find((c) => c.kind === ts.SyntaxKind.OpenBraceToken);
    return bare(code(node, node.getStart(sf), brace ? brace.getStart(sf) : node.end));
  }

  function iface(node) {
    const name = node.name.text;
    const e = entry(`${mod.name}:${name}`, name, name, [{ code: [head(node)], doc: doc(node, name) }]);
    e.members = members(name, node.members);
    return e;
  }

  function cls(node) {
    const name = node.name.text;
    const e = entry(`${mod.name}:${name}`, name, name, [{ code: [head(node)], doc: doc(node, name) }]);
    // Its own members, its constructor's parameters that are properties (`readonly unit`), and
    // those of a base class the page doesn't show (Labelled's label()).
    const ctor = node.members.find((m) => ts.isConstructorDeclaration(m));
    const own = (ctor?.parameters ?? []).filter((p) => ts.getCombinedModifierFlags(p) & (ts.ModifierFlags.Readonly | ts.ModifierFlags.Public));
    const list = [...own, ...node.members];
    for (const h of node.heritageClauses ?? []) {
      for (const t of h.types) {
        let sym = checker.getSymbolAtLocation(t.expression);
        if (sym && sym.flags & ts.SymbolFlags.Alias) sym = checker.getAliasedSymbol(sym);
        const base = sym?.declarations?.find((d) => ts.isClassDeclaration(d));
        if (base && !exported(ts, base)) list.push(...base.members);
      }
    }
    e.members = members(name, list, { cls: true });
    return e;
  }

  function alias(node) {
    const name = node.name.text;
    const literals = [];
    const named = (t) => ts.isTypeLiteralNode(t) && t.members.some((m) => m.name && !ts.isIndexSignatureDeclaration(m));
    if (named(node.type)) literals.push(node.type);
    else if (ts.isIntersectionTypeNode(node.type)) literals.push(...node.type.types.filter(named));
    let shown = bare(code(node)).replace(/;$/, "");
    for (const l of literals) shown = shown.replace(code(l), "{ … }");
    const e = entry(`${mod.name}:${name}`, name, name, [{ code: [`${shown};`], doc: doc(node, name) }]);
    e.members = literals.flatMap((l) => members(name, l.members));
    return e;
  }

  /** A whole ambient module, `declare module "*?music2" { … }`. */
  function ambient(node) {
    const name = node.name.text;
    const inner = node.body && ts.isModuleBlock(node.body) ? node.body.statements : [];
    const said = [doc(node, `declare module "${name}"`, { need: inner.length === 0 }), ...inner.map((s) => doc(s, `${name}'s ${s.getText(sf).split("\n")[0]}`, { need: false }))].filter(Boolean);
    if (!said.length) missing.push(`${where(node)}: declare module "${name}" has no doc comment`);
    return entry(`${mod.name}:${name}`, name, `\`${name}\``, [{ code: [code(node)], doc: said.join("\n\n") }]);
  }

  /** The expression `e` names: an identifier followed to the constant it is, as written. */
  function resolve(e) {
    for (let i = 0; i < 8 && e; i++) {
      while (e && (ts.isParenthesizedExpression(e) || ts.isAsExpression(e) || ts.isSatisfiesExpression?.(e))) e = e.expression;
      if (!ts.isIdentifier(e)) return e;
      let sym = checker.getSymbolAtLocation(e);
      if (sym && sym.flags & ts.SymbolFlags.Alias) sym = checker.getAliasedSymbol(sym);
      const d = sym?.valueDeclaration;
      if (!d || !ts.isVariableDeclaration(d) || !d.initializer) return e;
      e = d.initializer;
    }
    return e;
  }
  /** The properties of an object literal, by name, a spread of a constant's read where it is. */
  function props(obj) {
    const out = new Map();
    for (const p of obj.properties) {
      if (ts.isSpreadAssignment(p)) {
        const o = resolve(p.expression);
        if (ts.isObjectLiteralExpression(o)) for (const [k, v] of props(o)) out.set(k, v);
      } else if (ts.isPropertyAssignment(p) && !ts.isComputedPropertyName(p.name)) out.set(p.name.text, p.initializer);
      else if (ts.isShorthandPropertyAssignment(p)) out.set(p.name.text, p.name);
    }
    return out;
  }
  /** The component `e` declares (`component({ id, … }, body)`), as its descriptor's properties, or null. */
  function componentOf(e) {
    e = resolve(e);
    if (!e || !ts.isCallExpression(e) || !ts.isIdentifier(e.expression) || e.expression.text !== "component") return null;
    const desc = e.arguments[0] && resolve(e.arguments[0]);
    if (!desc || !ts.isObjectLiteralExpression(desc)) return null;
    const p = props(desc);
    return p.has("id") ? p : null;
  }
  /** A string a descriptor writes, or null. */
  const str = (e) => {
    e = e && resolve(e);
    return e && (ts.isStringLiteral(e) || ts.isNoSubstitutionTemplateLiteral(e)) ? e.text : null;
  };

  /** A component: its call, its id, what the editor lists it as, and a row for each value. */
  function component(name, desc, docNode) {
    const id = str(desc.get("id"));
    const sig = desc.get("signature") && resolve(desc.get("signature"));
    const positional = (() => {
      const p = desc.get("positional") && resolve(desc.get("positional"));
      return p && ts.isArrayLiteralExpression(p) ? p.elements.map(str) : [];
    })();
    const section = (k) => {
      const o = desc.get(k) && resolve(desc.get(k));
      return o && ts.isObjectLiteralExpression(o) ? [...props(o)].map(([n, v]) => ({ name: n, expr: resolve(v) })) : [];
    };
    const inputs = section("inputs");
    const controls = section("controls");
    const settings = section("settings");
    // The kind of a value: what its builder is (`port`, `control`, `setting`, `each`).
    const builder = (e) => {
      while (e && (ts.isCallExpression(e) || ts.isPropertyAccessExpression(e))) e = e.expression;
      return e && ts.isIdentifier(e) ? e.text : null;
    };
    const declared = (e) => oneLine(code(e));
    // The call: its signature's, else its leading inputs and then its positional slots.
    let call;
    let first = null;
    let out = null;
    const fnType = sig && ts.isCallExpression(sig) && sig.typeArguments?.[0];
    if (fnType && ts.isFunctionTypeNode(fnType)) {
      const tps = fnType.typeParameters ? `<${fnType.typeParameters.map((t) => oneLine(code(t))).join(", ")}>` : "";
      call = `${name}${tps}(${fnType.parameters.map((p) => oneLine(code(p))).join(", ")}): ${oneLine(code(fnType.type))}`;
      first = fnType.parameters[0]?.type ? oneLine(code(fnType.parameters[0].type)) : null;
      out = oneLine(code(fnType.type));
    } else {
      const lead = inputs.filter((i) => !positional.includes(i.name)).map((i) => i.name);
      call = `${name}(${[...lead, ...positional].join(", ")})`;
      const kind = (e) => (/^port\.audio\b/.test(declared(e)) ? "Audio" : /^port\.notes\b/.test(declared(e)) ? "Events" : null);
      first = inputs[0] ? kind(inputs[0].expr) : null;
      const o = desc.get("output") && resolve(desc.get("output"));
      out = o ? kind(o) : null;
    }
    const e = entry(`${mod.name}:${name}`, name, `${name}()`, [{ code: [call], doc: doc(docNode, name) }]);
    // Its id, and how the editor lists it (PKG-7, PKG-21).
    const editor = desc.get("editor") && resolve(desc.get("editor"));
    const ed = editor && ts.isObjectLiteralExpression(editor) ? props(editor) : new Map();
    const category = str(ed.get("category"));
    const description = str(ed.get("description"));
    let said = `Its id is \`${mod.package ? `${mod.package}:` : ""}${id}\`.`;
    if (ed.has("unlisted")) said += " No list of the editor offers it: code plays it.";
    else if (category) {
      const as = first === "Audio" ? "an effect" : first === "Events" && out === "Events" ? "a note effect" : first === "Events" && out === "Audio" ? "an instrument" : null;
      said += ` The editor lists it${as ? ` as ${as},` : ""} under ${category}${description ? `: "${description}"` : ""}.`;
    }
    e.extra.push(said);
    // The options object a call may end with: when it can be turned off, when a value isn't
    // positional, or when two positional ones may be left out (@m2/core's NeedsOptions).
    const optional = (v) => {
      const t = declared(v.expr);
      if (/\.optional\(\)/.test(t)) return true;
      let base = v.expr;
      while (ts.isCallExpression(base) && ts.isPropertyAccessExpression(base.expression) && ts.isCallExpression(base.expression.expression)) base = base.expression.expression;
      const kind = builder(v.expr);
      const how = ts.isCallExpression(base) && ts.isPropertyAccessExpression(base.expression) ? base.expression.name.text : "";
      const n = ts.isCallExpression(base) ? base.arguments.length : 0;
      if (kind === "setting" && (how === "keymap" || how === "regions")) return true;
      return how === "choice" ? n >= 2 : n >= 1;
    };
    const values = [...controls, ...settings];
    const named = values.map((v) => v.name);
    const bypass = !named.includes("bypass") && first !== null && first === out && (first === "Audio" || first === "Events");
    const loose = named.some((n) => !positional.includes(n));
    const leftOut = values.filter((v) => positional.includes(v.name) && optional(v)).length >= 2;
    if (bypass || loose || leftOut) {
      const list = [...named, ...(bypass ? ["bypass"] : [])].map((n) => `\`${n}\``);
      const listed = list.length === 1 ? list[0] : `any of ${list.slice(0, -1).join(", ")} and ${list[list.length - 1]}`;
      e.extra.push(`A call may end with an options object of ${listed}${bypass ? " (`true` turns it off)" : ""}.`);
    }
    // A row for each input, control and setting; an `each`'s entries by their paths.
    const rows = [];
    const row = (n, v, path0) => {
      const kind = builder(v);
      if (kind === "each" && ts.isCallExpression(v) && v.arguments[0]) {
        const inner = resolve(v.arguments[0]);
        rows.push([`${path0}${n}`, "each", `one entry for each key: \`${path0}${n}.<key>\``]);
        if (ts.isObjectLiteralExpression(inner)) for (const [k, x] of props(inner)) row(k, resolve(x), `${path0}${n}.<key>.`);
        return;
      }
      const is = { port: "input", control: "control", setting: "setting" }[kind] ?? "value";
      rows.push([`${path0}${n}`, is, `\`${declared(v).replace(/\|/g, "\\|")}\``]);
    };
    for (const v of [...inputs, ...controls, ...settings]) row(v.name, v.expr, "");
    if (rows.length) {
      e.extra.push(["| Name | Is | Declared as |", "|---|---|---|", ...rows.map(([n, is, d]) => `| \`${n}\` | ${is} | ${d} |`)].join("\n"));
    }
    return e;
  }

  /** A constant: a component, an object of them or of functions, a function, or a value. */
  function variable(stmt, d) {
    const name = d.name.text;
    const init = d.initializer;
    const c = init && componentOf(init);
    if (c) return component(name, c, stmt);
    const sym = checker.getSymbolAtLocation(d.name);
    const type = checker.getTypeOfSymbolAtLocation(sym, d.name);
    const calls = type.getCallSignatures();
    // An object of components (std's `osc`): each its own entry.
    const obj = init && resolve(init);
    if (obj && ts.isObjectLiteralExpression(obj) && [...props(obj).values()].some((v) => componentOf(v))) {
      const e = entry(`${mod.name}:${name}`, name, name, [{ code: [`const ${name}: { ${[...props(obj).keys()].join(", ")} }`], doc: doc(stmt, name) }]);
      for (const p of obj.properties) {
        if (!ts.isPropertyAssignment(p) || internal(p)) continue;
        const pc = componentOf(p.initializer);
        if (pc) e.members.push(component(`${name}.${p.name.text}`, pc, p));
      }
      return e;
    }
    if (calls.length && !d.type) {
      const sigs = calls.map((g) => `${name}${checker.signatureToString(g, undefined, F)};`);
      return entry(`${mod.name}:${name}`, name, `${name}()`, [{ code: sigs, doc: doc(stmt, name) }]);
    }
    // A type the module exports: its own entry says its members.
    const named = d.type && ts.isTypeReferenceNode(d.type) && ts.isIdentifier(d.type.typeName) ? d.type.typeName.text : null;
    const exportedType = named && sf.statements.some((s) => (ts.isTypeAliasDeclaration(s) || ts.isInterfaceDeclaration(s)) && s.name.text === named && exported(ts, s));
    // Its members as declared, then those a mapped type makes (`control.hz`), by name.
    const all = checker.getPropertiesOfType(type).filter((p) => !p.name.startsWith("__"));
    const props0 = [...all.filter((p) => p.declarations?.length), ...all.filter((p) => !p.declarations?.length).sort((a, b) => (a.name < b.name ? -1 : 1))];
    const literal = init && (ts.isNumericLiteral(init) || ts.isStringLiteral(init) || init.kind === ts.SyntaxKind.TrueKeyword || init.kind === ts.SyntaxKind.FalseKeyword);
    if (exportedType || literal || !props0.length || type.flags & (ts.TypeFlags.NumberLike | ts.TypeFlags.StringLike | ts.TypeFlags.BooleanLike)) {
      const shown = literal ? `const ${name} = ${init.getText(sf)};` : `const ${name}: ${d.type ? oneLine(code(d.type)) : checker.typeToString(type, undefined, F)};`;
      const e = entry(`${mod.name}:${name}`, name, name, [{ code: [shown], doc: doc(stmt, name) }]);
      if (exportedType) e.extra.push(`Its members are [\`${named}\`](#${"\u0000"}${mod.name}:${named}\u0000)'s.`);
      return e;
    }
    // An object of functions and values (`control`, `port`, `setting`): each member, by the checker.
    const e = entry(`${mod.name}:${name}`, name, name, [{ code: [`const ${name}: { ${props0.map((p) => p.name).join(", ")} }`], doc: doc(stmt, name) }]);
    for (const p of props0) {
      const decl = p.declarations?.[0];
      const mapped = !decl && p.links?.mappedType?.declaration;
      const where0 = decl ?? mapped;
      if (decl && internal(decl)) continue;
      const pt = checker.getTypeOfSymbol(p);
      const sigs = pt.getCallSignatures();
      const what = `${name}.${p.name}`;
      const shown = sigs.length ? sigs.map((g) => `${p.name}${checker.signatureToString(g, undefined, F)};`) : [`${p.name}: ${checker.typeToString(pt, undefined, F)};`];
      let w;
      if (mapped) {
        // A member a mapped type makes (`control.hz`): the doc comment inside its braces.
        const brace = mapped.getChildren(sf).find((x) => x.kind === ts.SyntaxKind.OpenBraceToken);
        const ranges = brace ? (ts.getLeadingCommentRanges(text, brace.end) ?? []).filter((r0) => text.startsWith("/**", r0.pos)) : [];
        w = ranges.length ? words(text.slice(ranges[ranges.length - 1].pos, ranges[ranges.length - 1].end)) : null;
        if (!w) missing.push(`${where(mapped)}: ${what} has no doc comment`);
      } else w = where0 ? doc(where0, what) : null;
      e.members.push(entry(`${mod.name}:${what}`, what, `${what}${sigs.length ? "()" : ""}`, [{ code: shown, doc: w }]));
    }
    return e;
  }

  /** The file's own words: its first comment lines, before any code, as paragraphs. */
  function intro() {
    const ranges = ts.getLeadingCommentRanges(text, 0) ?? [];
    const lines = [];
    for (const c of ranges) {
      const t = text.slice(c.pos, c.end);
      if (!t.startsWith("//")) break;
      lines.push(t.replace(/^\/\/ ?/, ""));
    }
    const said = words(lines.join("\n"), { raw: true });
    if (!said) return null;
    const own = said.replace(/^In short: /, "").replace(new RegExp(`^${mod.name.replace(/[/@]/g, "\\$&")}: `), "");
    return `${own[0].toUpperCase()}${own.slice(1)}`;
  }

  return { fn, iface, cls, alias, ambient, variable, intro, internal };
}

/** A doc comment's words as Markdown: its lines joined into paragraphs, its list items kept. */
function words(raw, { raw: plain = false } = {}) {
  let lines = plain
    ? raw.split("\n")
    : raw
        .replace(/^\/\*\*/, "")
        .replace(/\*\/$/, "")
        .split("\n")
        .map((l, i) => (i === 0 ? l.replace(/^\s+/, "") : l.replace(/^\s*\* ?/, "")));
  // Tags: @internal says nothing here; any other is said in words.
  const out = [];
  let cur = null;
  let fence = false;
  const close = () => {
    if (cur) out.push(cur);
    cur = null;
  };
  for (let line of lines) {
    if (/^\s*```/.test(line)) {
      close();
      fence = !fence;
      out.push({ verbatim: line.trimEnd() });
      continue;
    }
    if (fence) {
      out.push({ verbatim: line.trimEnd() });
      continue;
    }
    const tag = plain ? null : /^\s*@(\w+)\s*(.*)$/.exec(line);
    if (tag) {
      close();
      if (tag[1] === "internal") continue;
      const [, t, rest] = tag;
      if (t === "param") {
        const m = /^(\S+)\s*(.*)$/.exec(rest);
        cur = { li: `\`${m?.[1] ?? ""}\`: ${m?.[2] ?? ""}`.trim() };
      } else cur = { p: `${t[0].toUpperCase()}${t.slice(1)}: ${rest}`.trim() };
      continue;
    }
    if (line.trim() === "") {
      close();
      continue;
    }
    // A table's row stays a line of its own.
    if (/^\s*\|/.test(line)) {
      close();
      out.push({ verbatim: line.trim() });
      continue;
    }
    if (/^\s*- /.test(line)) {
      close();
      cur = { li: line.trim().slice(2) };
      continue;
    }
    if (cur && cur.li !== undefined) cur.li += ` ${line.trim()}`;
    else if (cur) cur.p += ` ${line.trim()}`;
    else cur = { p: line.trim() };
  }
  close();
  const text = [];
  let prev = null;
  for (const b of out) {
    const kind = b.verbatim !== undefined ? "v" : b.li !== undefined ? "li" : "p";
    if (prev && !(prev === kind && kind !== "p")) text.push("");
    text.push(kind === "v" ? b.verbatim : kind === "li" ? `- ${b.li}` : b.p);
    prev = kind;
  }
  const said = text.join("\n").trim();
  return said === "" ? null : said;
}

// ---------------------------------------------------------------- writing the page

/** `a`, `a and b`, `a, b and c`. */
const and = (xs) => (xs.length < 2 ? xs.join("") : `${xs.slice(0, -1).join(", ")} and ${xs[xs.length - 1]}`);

/** The page `spec` makes from the code under `root`, as Markdown. */
export function make(spec, ts, root = ROOT) {
  const modules = read(spec, ts, root);
  // Every heading, in the page's order, and the id mdBook gives it (mdlib's slug, -1 for a second).
  const headings = [];
  const seen = new Map();
  const id = (text) => {
    const base = slug(text);
    const n = seen.get(base) ?? 0;
    seen.set(base, n + 1);
    return n === 0 ? base : `${base}-${n}`;
  };
  const anchors = new Map();
  const head = (level, text, key) => {
    const a = id(text);
    headings.push(a);
    if (key) anchors.set(key, a);
    return `${"#".repeat(level)} ${text}`;
  };
  id(spec.title);
  const contentsHeading = head(2, "Contents");
  // First every heading, so the contents and the links know their ids; then the words.
  const plan = [];
  const visit = (e, level) => {
    e.at = head(level, e.heading, e.key);
    for (const x of e.members) visit(x, level + 1);
  };
  for (const m of modules) {
    // A module of groups: its own heading and words, then each group under a heading of its own.
    // A module of one: that group's heading is the module's.
    if (m.groups.length > 1) plan.push({ module: m, group: null, lines: [head(2, m.name, `module:${m.name}`)] });
    for (const [gi, g] of m.groups.entries()) {
      plan.push({ module: m, group: g, gi, lines: [head(2, g.title, `group:${m.name}:${gi}`)] });
      for (const e of g.entries) visit(e, 3);
    }
  }
  const byName = new Map();
  for (const m of modules) for (const g of m.groups) for (const e of g.entries) if (!byName.has(e.name)) byName.set(e.name, e.key);
  // `{@link X}` and the links an entry's words make: to X's heading on this page.
  // A type the page shows, named in backticks (`State`, `Ctx`), links to it too.
  const types = new Set([...byName.keys()].filter((n) => /^[A-Z]\w*$/.test(n)));
  const linked = (s) =>
    s
      .replace(/\{@link\s+([^}\s]+)\s*\}/g, (_, n) => (byName.has(n) ? `[\`${n}\`](#${anchors.get(byName.get(n))})` : `\`${n}\``))
      .replace(/#\u0000([^\u0000]+)\u0000/g, (_, k) => `#${anchors.get(k)}`)
      .replace(/(?<![[`])`([A-Z]\w*)`(?!`)/g, (m, n) => (types.has(n) ? `[\`${n}\`](#${anchors.get(byName.get(n))})` : m));

  const files = and(spec.from);
  const out = [
    `<!-- Made by ci/reference.mjs from ${files}: change their doc comments there, then run ci/guide.sh gen. -->`,
    `# ${spec.title}`,
    "",
    "**In short**",
    ...spec.short.map((s) => `- ${s}`),
    `- This page is made from ${and(spec.from.map((f) => `\`${f}\``))}, their TypeScript and doc comments, by \`ci/guide.sh gen\`: it says what this version of music2 takes.`,
    "",
  ];
  for (const p of spec.intro ?? []) out.push(p, "");
  out.push(contentsHeading, "");
  for (const step of plan) {
    if (!step.group) continue;
    const list = step.group.entries.map((e) => `[${e.heading.startsWith("`") ? e.heading : `\`${e.heading}\``}](#${anchors.get(e.key)})`).join(", ");
    const title = step.group.title;
    out.push(`- [${title}](#${anchors.get(`group:${step.module.name}:${step.gi}`)}): ${list}`);
  }
  out.push("");
  const render = (e) => {
    out.push(e.at, "");
    for (const b of e.blocks) {
      out.push("```ts", ...b.code, "```", "");
      if (b.doc) out.push(linked(b.doc), "");
    }
    for (const x of e.extra) out.push(linked(x), "");
    for (const m of e.members) render(m);
  };
  for (const step of plan) {
    out.push(...step.lines, "");
    if (!step.group) {
      if (step.module.intro) out.push(step.module.intro, "");
      continue;
    }
    if (step.gi === 0 && step.module.intro && step.module.groups.length === 1) out.push(step.module.intro, "");
    for (const e of step.group.entries) render(e);
    if (step.gi === step.module.groups.length - 1) {
      for (const r of step.module.reexports) {
        const from = r.from.startsWith("./") ? `${step.module.name.replace(/\/[^/]*$/, "")}/${r.from.slice(2)}` : r.from;
        const names = r.names.map((n) => {
          const k = `${from}:${n}`;
          return anchors.has(k) ? `[\`${n}\`](#${anchors.get(k)})` : `\`${n}\``;
        });
        out.push(`It exports ${and(names)} of \`${from}\` too.`, "");
      }
    }
  }
  const page = `${out.join("\n").replace(/\n{3,}/g, "\n\n").trimEnd()}\n`;
  // Words mdBook would read as HTML and hide (`<song>` outside backticks): refused, as the comment's to fix.
  const html = [];
  let fence = false;
  for (const line of page.split("\n").slice(1)) {
    if (line.startsWith("```")) fence = !fence;
    else if (!fence && /<[A-Za-z/!]/.test(line.replace(/(`+)(?:(?!\1)[\s\S])*?\1/g, ""))) html.push(line);
  }
  if (html.length) {
    throw new Error(`${spec.page} would show these words as HTML: write it in backticks, in the doc comment that says it:\n${html.join("\n")}`);
  }
  return page;
}

/** What is wrong with the committed pages of `specs`: each one that isn't what the code makes now. */
export function fresh(specs, ts, root = ROOT) {
  const out = [];
  for (const spec of specs) {
    const at = path.join(root, spec.page);
    const made = make(spec, ts, root);
    if (!fs.existsSync(at)) out.push(`${spec.page} isn't there: run ci/guide.sh gen, and commit it`);
    else if (fs.readFileSync(at, "utf8") !== made) out.push(`${spec.page} isn't what ci/reference.mjs makes from ${and(spec.from)} now: run ci/guide.sh gen, and commit it`);
  }
  return out;
}

// ---------------------------------------------------------------- the command

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [what, ...rest] = process.argv.slice(2);
  if (!["gen", "check"].includes(what) || rest.length) {
    console.error("usage: node ci/reference.mjs gen | check");
    process.exit(2);
  }
  try {
    const ts = await typescript();
    if (what === "gen") {
      // Every page made first: one that can't be made writes none.
      const made = pages().map((spec) => [spec, make(spec, ts)]);
      for (const [spec, text] of made) {
        const at = path.join(ROOT, spec.page);
        fs.writeFileSync(`${at}.part`, text);
        fs.renameSync(`${at}.part`, at);
        console.log(`wrote ${spec.page}`);
      }
    } else {
      const bad = fresh(pages(), ts);
      for (const b of bad) console.log(b);
      if (bad.length) process.exit(1);
      console.log(`the reference pages are what the code makes: ${pages().map((s) => s.page).join(", ")}`);
    }
  } catch (e) {
    console.log(e.message);
    process.exit(1);
  }
}
