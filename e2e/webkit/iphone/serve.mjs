#!/usr/bin/env node
// In short: serves the iPhone check (e2e/README.md, "The iPhone check"; track `web-browsers`) to a
// phone on the same Wi-Fi, over https: a page that plays a song through @music2/web and shows on
// screen what happened at each step. A phone's Safari runs an AudioWorklet only on a secure page,
// so it is https, with a certificate made here for this computer's address (openssl). Safari warns
// that the certificate isn't trusted: tap "Show Details", then "visit this website".
//
//   m2 export templates/starter --web /tmp/starter-web          a song's web bundle
//   cargo build --locked --release --target wasm32-unknown-unknown -p m2-web   the engine
//   node e2e/webkit/iphone/serve.mjs /tmp/starter-web /tmp/iphone-cert [--port 8443]
//
// It prints the address to open on the phone. `/` is a page without COOP and COEP (a MessagePort,
// as most game hosts give); `/isolated/` the same page cross-origin isolated (the shared ring).
// Nothing is sent anywhere: the phone asks this computer for the files, and the page keeps its
// report on screen (Copy report puts it on the phone's clipboard).
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import https from "node:https";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const REPO = path.resolve(HERE, "../../..");
const usage = (msg) => {
  console.error(`serve: ${msg}\nusage: node e2e/webkit/iphone/serve.mjs <web bundle> <folder for its certificate> [--port N] [--engine FILE]`);
  process.exit(2);
};
const args = process.argv.slice(2);
const pos = [];
let port = 8443;
let engine = path.join(REPO, "target/wasm32-unknown-unknown/release/m2_web.wasm");
for (let i = 0; i < args.length; i++) {
  if (args[i] === "--port") port = Number(args[++i]);
  else if (args[i] === "--engine") engine = path.resolve(args[++i] ?? usage("--engine needs a file"));
  else if (args[i].startsWith("--")) usage(`no option ${args[i]}`);
  else pos.push(path.resolve(args[i]));
}
const [bundle, certs] = pos;
if (pos.length !== 2) usage("it takes a web bundle and a folder for its certificate");
if (!fs.existsSync(path.join(bundle, "m2web.json"))) usage(`no web bundle at ${bundle}: make one with m2 export <song> --web <folder>`);
if (!fs.existsSync(engine)) usage(`no engine at ${engine}: build it with cargo build --locked --release --target wasm32-unknown-unknown -p m2-web`);

// This computer's address on the Wi-Fi: its first private IPv4 address (10/8, 172.16/12,
// 192.168/16). Never a public one: the page is for a phone at home, not for the internet.
const local = (a) => /^(10\.|192\.168\.|172\.(1[6-9]|2[0-9]|3[01])\.)/.test(a);
const ip = Object.values(os.networkInterfaces())
  .flat()
  .find((a) => a && a.family === "IPv4" && !a.internal && local(a.address))?.address;
if (!ip) usage("this computer has no private Wi-Fi address (10.x, 172.16-31.x or 192.168.x): run it on a computer on the same home Wi-Fi as the phone, never on a server on the internet");

// A certificate for that address, made once in <certs>, kept for a week.
fs.mkdirSync(certs, { recursive: true });
const key = path.join(certs, "key.pem");
const cert = path.join(certs, `cert-${ip}.pem`);
if (!fs.existsSync(cert) || !fs.existsSync(key)) {
  execFileSync("openssl", ["req", "-x509", "-newkey", "rsa:2048", "-nodes", "-keyout", key, "-out", cert, "-days", "7", "-subj", "/CN=music2 iPhone check", "-addext", `subjectAltName=IP:${ip}`], { stdio: "ignore" });
}

const TYPES = { ".html": "text/html", ".mjs": "text/javascript", ".js": "text/javascript", ".json": "application/json", ".wasm": "application/wasm", ".css": "text/css" };
const isolated = { "Cross-Origin-Opener-Policy": "same-origin", "Cross-Origin-Embedder-Policy": "require-corp" };
const server = https.createServer({ key: fs.readFileSync(key), cert: fs.readFileSync(cert) }, (req, res) => {
  let url = decodeURIComponent(new URL(req.url, "https://x").pathname);
  if (url.split("/").includes("..")) return res.writeHead(400).end();
  // The same files under /isolated/, with COOP and COEP.
  const iso = url.startsWith("/isolated/");
  if (iso) url = url.slice("/isolated".length);
  const head = { "Cache-Control": "no-store", ...(iso ? isolated : {}) };
  let file = null;
  if (url === "/") file = path.join(HERE, "index.html");
  else if (url === "/check.mjs") file = path.join(HERE, "check.mjs");
  else if (url === "/js/engine.wasm") file = engine;
  else if (url.startsWith("/js/")) file = path.join(REPO, "core/web/js", url.slice(4));
  else if (url.startsWith("/bundle/")) file = path.join(bundle, url.slice(8));
  if (!file || !fs.existsSync(file) || !fs.statSync(file).isFile()) return res.writeHead(404, head).end();
  const body = fs.readFileSync(file);
  res.writeHead(200, { ...head, "Content-Type": TYPES[path.extname(file)] ?? "application/octet-stream", "Content-Length": body.length }).end(body);
});
// Only on that address: the Wi-Fi's, not every network this computer is on.
server.listen(port, ip, () => {
  console.log(`The iPhone check: open https://${ip}:${port}/ on the phone (same Wi-Fi).`);
  console.log(`  Safari warns about the certificate: tap Show Details, then visit this website.`);
  console.log(`  The same page cross-origin isolated: https://${ip}:${port}/isolated/`);
  console.log("Ctrl-C stops it.");
});
