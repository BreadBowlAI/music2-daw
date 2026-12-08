#!/usr/bin/env node
// In short: the iPhone check (WEB-45; the games guide, "The iPhone check"), served to a phone on the
// same Wi-Fi, over https: a page that plays a song through @music2/web and shows on screen what
// happened at each step. A phone's Safari runs an AudioWorklet only on a secure page, so it is
// https, with a certificate made here for this computer's address (openssl). Safari warns that the
// certificate isn't trusted: tap "Show Details", then "visit this website".
//
// In a game, with @music2/web installed:
//   node node_modules/@music2/web/tools/iphone/serve.mjs audio/music
// In music2's checkout (core/web/tools/iphone/), with the engine built in target/:
//   cargo build --locked --release --target wasm32-unknown-unknown -p m2-web
//   node core/web/tools/iphone/serve.mjs templates/starter --m2 target/release/m2
//
//   serve.mjs <song or web bundle> [--port 8443] [--certs DIR] [--m2 FILE] [--engine FILE]
//
// A song's folder (with music2.toml) is exported with the package's own m2 (or --m2) into a new
// temporary folder; a web bundle (with m2web.json) is served as it is. It prints the address to
// open on the phone. `/` is a page without COOP and COEP (a MessagePort, as most game hosts give);
// `/isolated/` the same page cross-origin isolated (the shared ring). It listens only on this
// computer's private address on the Wi-Fi, never on a public one. Nothing is sent anywhere: the
// phone asks this computer for the files, and the page keeps its report on screen (Copy report puts
// it on the phone's clipboard).
//
// As a module (ci/npm.mjs, ci/npm-test.mjs): privateAddress(interfaces), router(files), PAGE and
// bundleOf(input, m2, env). Node's own modules, and openssl.
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import https from "node:https";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { find } from "../../bin/launch.mjs";

const HERE = path.dirname(fileURLToPath(import.meta.url));
/** @music2/web's folder: the installed package's, or core/web in music2's checkout. */
const WEB = path.resolve(HERE, "../..");

/** The paths the page asks the server for, besides each module of js/ that js/index.mjs imports
 * and the bundle's files: the page, its logic, the engine, and the bundle's manifest. */
export const PAGE = ["/", "/check.mjs", "/js/index.mjs", "/js/engine.wasm", "/bundle/m2web.json"];

/** This computer's address on the Wi-Fi: its first private IPv4 address (10/8, 172.16/12,
 * 192.168/16) among `interfaces` (as `os.networkInterfaces()` gives them), or null. Never a public
 * one, nor this computer's own (127.x): the page is for a phone at home, not for the internet. */
export function privateAddress(interfaces) {
  const private4 = (a) => /^(10\.|192\.168\.|172\.(1[6-9]|2[0-9]|3[01])\.)/.test(a);
  const all = Object.values(interfaces).flat();
  return all.find((a) => a && (a.family === "IPv4" || a.family === 4) && !a.internal && private4(a.address))?.address ?? null;
}

/** The file each path of the page's address names, or null: `files` is { page, check, js, engine,
 * bundle }, the page, its logic, the folder of @music2/web's modules, the engine and the bundle. */
export function router(files) {
  return (url) => {
    if (url.split("/").includes("..")) return null;
    let file = null;
    if (url === "/") file = files.page;
    else if (url === "/check.mjs") file = files.check;
    else if (url === "/js/engine.wasm") file = files.engine;
    else if (url.startsWith("/js/")) file = path.join(files.js, url.slice(4));
    else if (url.startsWith("/bundle/")) file = path.join(files.bundle, url.slice(8));
    return file && fs.existsSync(file) && fs.statSync(file).isFile() ? file : null;
  };
}

/** The web bundle to serve for `input`: a web bundle as it is, or a song's folder exported by `m2`
 * (a program, run with `env`) into a new temporary folder. Throws, in words, for anything else. */
export function bundleOf(input, m2, env = process.env) {
  if (fs.existsSync(path.join(input, "m2web.json"))) return input;
  if (!fs.existsSync(path.join(input, "music2.toml"))) {
    throw new Error(`Give the folder of a music2 song (with music2.toml) or a web bundle (with m2web.json): ${input} is neither.`);
  }
  if (!m2) throw new Error("Give --m2, the m2 to export the song with, or a web bundle: this @music2/web has no m2 of its own installed.");
  const into = path.join(fs.mkdtempSync(path.join(os.tmpdir(), "music2-iphone-")), "bundle");
  execFileSync(m2, ["export", input, "--web", into], { stdio: ["ignore", "ignore", "inherit"], env });
  return into;
}

function main(args) {
  const usage = (msg) => {
    console.error(`serve: ${msg}\nusage: node node_modules/@music2/web/tools/iphone/serve.mjs <song or web bundle> [--port N] [--certs DIR] [--m2 FILE] [--engine FILE]`);
    process.exit(2);
  };
  const pos = [];
  let port = 8443;
  let certs = path.join(os.tmpdir(), "music2-iphone-cert");
  let m2 = null;
  // The package's engine, else the one built in music2's checkout.
  let engine = fs.existsSync(path.join(WEB, "js/engine.wasm")) ? path.join(WEB, "js/engine.wasm") : path.resolve(WEB, "../../target/wasm32-unknown-unknown/release/m2_web.wasm");
  for (let i = 0; i < args.length; i++) {
    const value = () => args[++i] ?? usage(`${args[i - 1]} needs a value`);
    if (args[i] === "--port") port = Number(value());
    else if (args[i] === "--certs") certs = path.resolve(value());
    else if (args[i] === "--m2") m2 = path.resolve(value());
    else if (args[i] === "--engine") engine = path.resolve(value());
    else if (args[i].startsWith("--")) usage(`no option ${args[i]}`);
    else pos.push(path.resolve(args[i]));
  }
  if (pos.length !== 1) usage("it takes a song's folder or a web bundle");
  if (!fs.existsSync(engine)) usage(`no engine at ${engine}: build it with cargo build --locked --release --target wasm32-unknown-unknown -p m2-web, or give --engine`);

  // Only on a private address: refused before anything is made.
  const ip = privateAddress(os.networkInterfaces());
  if (!ip) usage("this computer has no private address on a home network (10.x, 172.16-31.x or 192.168.x): run it on a computer on the same Wi-Fi as the phone, never on a server on the internet");

  let bundle;
  try {
    bundle = bundleOf(pos[0], m2 ?? find().bin);
  } catch (e) {
    usage(e.message);
  }

  // A certificate for that address, made once in <certs>, kept for a week.
  fs.mkdirSync(certs, { recursive: true });
  const key = path.join(certs, "key.pem");
  const cert = path.join(certs, `cert-${ip}.pem`);
  if (!fs.existsSync(cert) || !fs.existsSync(key)) {
    execFileSync("openssl", ["req", "-x509", "-newkey", "rsa:2048", "-nodes", "-keyout", key, "-out", cert, "-days", "7", "-subj", "/CN=music2 iPhone check", "-addext", `subjectAltName=IP:${ip}`], { stdio: "ignore" });
  }

  const route = router({ page: path.join(HERE, "index.html"), check: path.join(HERE, "check.mjs"), js: path.join(WEB, "js"), engine, bundle });
  const TYPES = { ".html": "text/html", ".mjs": "text/javascript", ".js": "text/javascript", ".json": "application/json", ".wasm": "application/wasm", ".css": "text/css" };
  const isolated = { "Cross-Origin-Opener-Policy": "same-origin", "Cross-Origin-Embedder-Policy": "require-corp" };
  const server = https.createServer({ key: fs.readFileSync(key), cert: fs.readFileSync(cert) }, (req, res) => {
    let url = decodeURIComponent(new URL(req.url, "https://x").pathname);
    // The same files under /isolated/, with COOP and COEP.
    const iso = url.startsWith("/isolated/");
    if (iso) url = url.slice("/isolated".length);
    const head = { "Cache-Control": "no-store", ...(iso ? isolated : {}) };
    const file = route(url);
    if (!file) return res.writeHead(404, head).end();
    const body = fs.readFileSync(file);
    res.writeHead(200, { ...head, "Content-Type": TYPES[path.extname(file)] ?? "application/octet-stream", "Content-Length": body.length }).end(body);
  });
  // Only on that address: the Wi-Fi's, not every network this computer is on.
  server.listen(port, ip, () => {
    console.log(`The iPhone check: open https://${ip}:${port}/ on the phone (same Wi-Fi).`);
    console.log("  Safari warns about the certificate: tap Show Details, then visit this website.");
    console.log(`  The same page cross-origin isolated: https://${ip}:${port}/isolated/`);
    console.log("Ctrl-C stops it.");
  });
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main(process.argv.slice(2));
