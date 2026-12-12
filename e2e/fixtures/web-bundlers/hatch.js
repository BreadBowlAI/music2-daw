// A page built by a tool that doesn't carry @music2/web's engine (Rollup, esbuild): its files
// copied beside the page by `npx @music2/web copy-engine dist/music2-web`, and named here.
import { engineFiles, open } from "@music2/web";
import { start } from "./play.js";

engineFiles("./music2-web/");
start(open);
