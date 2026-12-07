// In short: WebKit for the web suites (e2e/README.md, "WebKit and Firefox"; track `web-browsers` of
// the games note). WebKitGTK's MiniBrowser, the browser the system's WebKitGTK 4.1 package carries,
// driven as puppeteer drives Chrome: a page's `evaluate`, `goto`, its console's errors, and a
// person's clicks and keys. WebKitGTK has no WebDriver of its own here (its `WebKitWebDriver` is a
// package apart, `webkit2gtk-driver`), so the page drives itself: the page's server puts a script
// first in each page (`tag()`) that asks this driver, over http, for each function to run, runs it
// and posts what it gave back. The script is inline, so what it runs imports from the page's own
// address. Each page is a MiniBrowser of its own, on one invisible Xvfb screen.
//
//   const browser = await launch({ dir, autoplay, shared })
//       dir       a folder of its own: each page's HOME, runtime folder and log
//       autoplay  MiniBrowser's --autoplay-policy: "allow" (sound starts with no click, as the
//                 suites' Chrome), or "allow-without-sound" (WebKit's own rule: Web Audio starts
//                 only from a person's click, key or tap, as Safari's)
//       shared    whether a cross-origin isolated page has the SharedArrayBuffer constructor, as
//                 Safari's has: WebKitGTK hides it (crossOriginIsolated is still true), and
//                 JavaScriptCore's switch JSC_useSharedArrayBuffer shows it (default true)
//   browser.tag()                    the inline <script> a page's server puts first in each page
//   const page = await browser.newPage()
//   await page.goto(url)             the page loaded, its driver ready (url gets #m2wk=<n>)
//   await page.evaluate(f, ...args)  f's value, as JSON carries it; f's throw rejects
//   page.on("console" | "pageerror", f)   the console's errors and uncaught errors, the page's and
//                                    its Workers' (MiniBrowser writes them to its output)
//   await page.click(selector)       a click on the element's middle, a person's (XTest)
//   await page.keyboard.press(key)   a key (puppeteer's names: "KeyA", "Enter")
//   await page.hide(), page.show()   the page's window unmapped and mapped again: hidden, as a
//                                    minimised window's page is, and shown
//   await page.bringToFront()        its window above the others (a click and a key raise it too)
//   await page.close(), browser.close()
//
// What WebKitGTK needs on a server (found on WebKitGTK 2.52.6, 2026-12-07):
//   - no D-Bus session: MiniBrowser is a GtkApplication, and on the user's own session bus a
//     launch may hand its URL to another instance and load nothing. DBUS_SESSION_BUS_ADDRESS is
//     set to "disabled:", and XDG_RUNTIME_DIR to a folder of its own;
//   - an audio sink with no sound card: GStreamer's autoaudiosink, finding none it can open, uses
//     a fake sink that keeps to the clock, so a context runs in real time. Every real sink is put
//     below autoaudiosink's choice (GST_PLUGIN_FEATURE_RANK), so a computer with speakers plays
//     nothing either.
import { execFileSync, spawn } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import { fileURLToPath } from "node:url";

const HERE = path.dirname(fileURLToPath(import.meta.url));

/** WebKitGTK 4.1's MiniBrowser where Debian, Ubuntu and Fedora put it, or MINIBROWSER. */
export const MINIBROWSER =
  process.env.MINIBROWSER ??
  [
    ...(fs.existsSync("/usr/lib") ? fs.readdirSync("/usr/lib").map((d) => path.join("/usr/lib", d, "webkit2gtk-4.1/MiniBrowser")) : []),
    "/usr/libexec/webkit2gtk-4.1/MiniBrowser",
  ].find((p) => fs.existsSync(p)) ??
  null;

/** GStreamer's audio sinks, each below autoaudiosink's choice: it falls back to a fake sink. */
const SINKS = ["pulsesink", "alsasink", "pipewiresink", "jackaudiosink", "osssink", "oss4sink", "openalsink", "directsoundsink", "wasapisink", "osxaudiosink"];
/** How long one evaluate may take, and a page's load: bounds on the waits, not speeds. */
const EVALUATE_MS = 300_000;
const LOAD_MS = 60_000;
/** puppeteer's key names, as X keysyms. */
const KEYS = { Enter: "Return", Escape: "Escape", Space: "space", Tab: "Tab" };

/** The page's side: it asks for each function to run, runs it, and posts what it gave. */
const driver = (base) => `// The WebKit driver's page side (e2e/webkit/minibrowser.mjs).
(() => {
  const at = /[#&]m2wk=(\\d+)/.exec(location.hash);
  if (!at) return;
  const page = Number(at[1]);
  const load = Math.random().toString(36).slice(2);
  const post = (what, body) => fetch(${JSON.stringify(base)} + "/" + what, { method: "POST", body: JSON.stringify({ page, load, ...body }) });
  const run = async ({ id, fn, args }) => {
    let said;
    try {
      const value = await (0, eval)("(" + fn + ")")(...args);
      said = { id, value: value === undefined ? null : value };
      JSON.stringify(said);
    } catch (e) {
      said = { id, error: String((e && (e.stack ? e.message + "\\n" + e.stack : e.message)) || e) };
    }
    for (let i = 0; i < 50; i++) {
      try {
        await post("done", said);
        return;
      } catch {
        await new Promise((r) => setTimeout(r, 100));
      }
    }
  };
  (async () => {
    await post("hello", { href: location.href });
    for (;;) {
      let cmd;
      try {
        cmd = await (await post("next", {})).json();
      } catch {
        await new Promise((r) => setTimeout(r, 100));
        continue;
      }
      if (cmd.id !== undefined) run(cmd);
    }
  })();
})();
`;

/** A process stopped, with its group when it leads one (MiniBrowser's web and network processes). */
function stop(p) {
  if (p.exitCode !== null || p.signalCode !== null) return;
  try {
    if (p.spawnargs?.[0] === MINIBROWSER) process.kill(-p.pid, "SIGTERM");
    else p.kill();
  } catch {
    p.kill();
  }
}

export async function launch({ dir, autoplay = "allow", shared = true }) {
  if (!MINIBROWSER) throw new Error("no MiniBrowser (WebKitGTK 4.1's): install libwebkit2gtk-4.1-0, or set MINIBROWSER");
  fs.mkdirSync(dir, { recursive: true });
  const pages = new Map();
  const procs = [];
  let next = 0;
  let closed = false;

  // The bridge: the pages' drivers ask it for work and post what they did.
  const bridge = http.createServer((req, res) => {
    const cors = { "Access-Control-Allow-Origin": "*" };
    let body = "";
    req.on("data", (c) => (body += c));
    req.on("end", () => {
      let data;
      try {
        data = JSON.parse(body);
      } catch {
        return res.writeHead(400, cors).end();
      }
      const page = pages.get(data.page);
      if (!page) return res.writeHead(404, cors).end();
      const what = req.url.slice(1);
      if (what === "next") {
        // Held until there is work, or 10 s (then asked again).
        res.writeHead(200, { ...cors, "Content-Type": "application/json" });
        page.ask(data.load, res);
        return;
      }
      res.writeHead(200, cors).end("ok");
      if (what === "hello") page.hello(data.load);
      else if (what === "done") page.done(data);
    });
  });
  await new Promise((r) => bridge.listen(0, "127.0.0.1", r));
  const base = `http://127.0.0.1:${bridge.address().port}`;

  // An invisible screen for the pages, each window at 0, 0 (no window manager places them).
  const xvfb = spawn("Xvfb", ["-displayfd", "3", "-screen", "0", "1280x1024x24", "-nolisten", "tcp"], { stdio: ["ignore", "ignore", "ignore", "pipe"] });
  procs.push(xvfb);
  const display = await Promise.race([
    new Promise((r) => xvfb.stdio[3].once("data", (d) => r(String(d).trim()))),
    new Promise((_, no) => setTimeout(() => no(new Error("Xvfb didn't start in 10 s")), 10_000)),
  ]);
  // However the suite ends (a throw, run.mjs's SIGTERM at its time limit), nothing is left running.
  const stopAll = () => {
    for (const p of procs.reverse()) stop(p);
    procs.length = 0;
  };
  process.on("exit", stopAll);
  for (const sig of ["SIGTERM", "SIGINT"]) if (!process.listenerCount(sig)) process.on(sig, () => process.exit(sig === "SIGINT" ? 130 : 143));
  const x = (...args) => execFileSync("python3", ["-I", path.join(HERE, "xwin.py"), ...args], { env: { ...process.env, DISPLAY: `:${display}` }, encoding: "utf8" }).trim();

  const browser = {
    display,
    tag: () => `<script>${driver(base)}</script>`,
    async newPage() {
      const n = ++next;
      const own = path.join(dir, `page-${n}`);
      const home = path.join(own, "home");
      const run = path.join(own, "run");
      fs.mkdirSync(home, { recursive: true });
      fs.mkdirSync(run, { recursive: true, mode: 0o700 });
      const listeners = { console: [], pageerror: [] };
      let proc = null;
      let load = null;
      let loaded = null;
      let gone = null;
      const queue = [];
      const asking = [];
      const pending = new Map();
      let ids = 0;
      let offset = null;
      let hidden = [];
      let at = "about:blank";
      const fail = (e) => {
        gone = e;
        for (const p of pending.values()) p.no(e);
        pending.clear();
        loaded?.no(e);
      };
      const give = () => {
        while (queue.length && asking.length) {
          const { res, at } = asking.shift();
          if (at !== load || res.destroyed) continue;
          clearTimeout(res.timer);
          res.end(JSON.stringify(queue.shift()));
        }
      };
      const page = {
        ask(at, res) {
          res.timer = setTimeout(() => {
            const i = asking.findIndex((a) => a.res === res);
            if (i >= 0) asking.splice(i, 1);
            res.end("{}");
          }, 10_000);
          res.on("close", () => clearTimeout(res.timer));
          asking.push({ res, at });
          give();
        },
        hello(at) {
          load = at;
          loaded?.yes();
        },
        done({ id, value, error }) {
          const p = pending.get(id);
          if (!p) return;
          pending.delete(id);
          if (error !== undefined) p.no(new Error(error));
          else p.yes(value);
        },
        on(type, f) {
          listeners[type]?.push(f);
          return page;
        },
        url: () => at,
        async goto(url) {
          if (gone) throw gone;
          at = url;
          const to = `${url}#m2wk=${n}`;
          const ready = new Promise((yes, no) => (loaded = { yes, no }));
          if (!proc) {
            const log = fs.openSync(path.join(own, "minibrowser.log"), "w");
            proc = spawn(MINIBROWSER, [`--autoplay-policy=${autoplay}`, "--enable-write-console-messages-to-stdout=true", to], {
              env: {
                ...process.env,
                DISPLAY: `:${display}`,
                HOME: home,
                XDG_RUNTIME_DIR: run,
                DBUS_SESSION_BUS_ADDRESS: "disabled:",
                GST_PLUGIN_FEATURE_RANK: SINKS.map((s) => `${s}:NONE`).join(","),
                ...(shared ? { JSC_useSharedArrayBuffer: "true" } : {}),
              },
              stdio: ["ignore", "pipe", "pipe"],
              // A group of its own, so its web and network processes stop with it.
              detached: true,
            });
            procs.push(proc);
            let rest = "";
            const read = (d) => {
              fs.writeSync(log, d);
              rest += d;
              const lines = rest.split("\n");
              rest = lines.pop();
              for (const line of lines) {
                const m = / CONSOLE (JS )?ERROR (.*)$/.exec(line) ?? /^CONSOLE (JS )?ERROR (.*)$/.exec(line);
                if (!m) continue;
                if (m[1]) for (const f of listeners.pageerror) f(new Error(m[2]));
                else for (const f of listeners.console) f({ type: () => "error", text: () => m[2] });
              }
            };
            proc.stdout.on("data", read);
            proc.stderr.on("data", read);
            proc.on("exit", (code, sig) => fail(new Error(`MiniBrowser ended (${sig ?? code}); see ${path.join(own, "minibrowser.log")}`)));
          } else await page.evaluate((u) => setTimeout(() => location.assign(u), 0), to);
          let timer;
          await Promise.race([ready, new Promise((_, no) => (timer = setTimeout(() => no(new Error(`${url} didn't load in ${LOAD_MS / 1000} s`)), LOAD_MS)))]);
          clearTimeout(timer);
        },
        evaluate(f, ...args) {
          if (gone) return Promise.reject(gone);
          const id = ++ids;
          return new Promise((yes, no) => {
            const timer = setTimeout(() => {
              pending.delete(id);
              no(new Error(`evaluate took over ${EVALUATE_MS / 1000} s`));
            }, EVALUATE_MS);
            pending.set(id, { yes: (v) => (clearTimeout(timer), yes(v)), no: (e) => (clearTimeout(timer), no(e)) });
            queue.push({ id, fn: f.toString(), args });
            give();
          });
        },
        /** Screen px from the page's px: found once, by where a move of the pointer lands. Its
         * window is raised first, so the pointer is over it. */
        async offset() {
          await page.bringToFront();
          if (offset) return offset;
          const seen = page.evaluate(
            () =>
              new Promise((r, no) => {
                addEventListener("mousemove", (e) => r({ x: e.clientX, y: e.clientY }), { once: true });
                setTimeout(() => no(new Error("no mousemove reached the page")), 5000);
              }),
          );
          await new Promise((r) => setTimeout(r, 100));
          x("move", "300", "300");
          x("move", "301", "301");
          const at = await seen;
          offset = { x: 301 - at.x, y: 301 - at.y };
          if (Math.abs(offset.x) > 1) offset = { x: 300 - at.x, y: 300 - at.y };
          return offset;
        },
        async click(selector) {
          const o = await page.offset();
          const at = await page.evaluate((s) => {
            const r = document.querySelector(s).getBoundingClientRect();
            return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
          }, selector);
          x("click", String(Math.round(at.x + o.x)), String(Math.round(at.y + o.y)));
        },
        keyboard: {
          async press(key) {
            await page.offset();
            x("key", KEYS[key] ?? (/^Key[A-Z]$/.test(key) ? key.slice(3).toLowerCase() : key));
          },
        },
        /** Its window above the others' (each page's is shown, so none is hidden by it). */
        async bringToFront() {
          if (proc) x("raise", String(proc.pid));
        },
        async hide() {
          hidden = x("hide", String(proc.pid)).split(/\s+/).filter(Boolean);
          if (!hidden.length) throw new Error("the page's window wasn't found to hide");
        },
        async show() {
          x("show", ...hidden);
          hidden = [];
        },
        async close() {
          if (proc) stop(proc);
        },
      };
      pages.set(n, page);
      return page;
    },
    async close() {
      if (closed) return;
      closed = true;
      stopAll();
      await new Promise((r) => {
        bridge.close(r);
        bridge.closeAllConnections();
      });
    },
  };
  return browser;
}
