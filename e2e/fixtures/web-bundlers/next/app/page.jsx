"use client";
// A Next.js page (the App Router): @music2/web in a client component, the song opened once the
// page is in the browser (in an effect, never while Next renders it on the server).
import { open } from "@music2/web";
import { useEffect } from "react";
import { start } from "../play.js";

export default function Page() {
  useEffect(() => start(open), []);
  return <button id="go">Play</button>;
}
