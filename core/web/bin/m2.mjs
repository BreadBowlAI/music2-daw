#!/usr/bin/env node
// In short: `m2`, music2's command line, from npm: @music2/web's bin (WEB-31). It runs the m2 of
// this computer's platform package; launch.mjs says how, and what it says when it can't.
import { main } from "./launch.mjs";

main(process.argv.slice(2));
