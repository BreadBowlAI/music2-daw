// The game preview (GAME-60 to GAME-65; docs/designs/games/preview.md): the open song played as a
// game plays it. What the song gives a game is the server's (`GET /api/game`); each act is a route
// of its own, the web's own engine path on the server. This window keeps whether the card is open,
// which page it shows for each song, the lines it moves and plays on, and what each row last did.

import { create } from "zustand";
import { readJson } from "./graph";
import { http } from "./http";
import { token } from "./native";
import { useStore } from "./store";

/** A part of the song (GAME-10), in beats. */
export interface GamePart {
  name: string;
  start: number;
  end: number;
}

/** A stinger track, or a sound effect: its key, label and takes. */
export interface GameTrack {
  track: string;
  label: string;
  takes: number;
}

/** A game value (GAME-64): what plays, what the code says, and whether it is set here, listening only. */
export interface GameValue {
  name: string;
  value: number;
  song: number;
  set: boolean;
  unit: string | null;
  range: [number, number] | null;
  log: boolean;
}

/** What `GET /api/game` answers (GAME-65). */
export interface GameInfo {
  music: { parts: GamePart[]; stingers: GameTrack[] };
  sounds: GameTrack[];
  values: GameValue[];
  waiting: { part: string; at: string; beat: number } | null;
}

export type MoveAt = "now" | "beat" | "bar" | "end";
export type StingAt = "beat" | "bar";
export type Page = "music" | "sounds";

interface Game {
  /** The card shows, for the song with this session (GAME-60): closed until opened. */
  open: number | null;
  info: GameInfo | null;
  /** The page the card shows, chosen by hand, for each song by its folder. */
  pages: Record<string, Page>;
  move: MoveAt;
  sting: StingAt;
  /** What each row did last: "take 2 of 3", by `part:`, `stinger:` or `sound:` and its name. */
  said: Record<string, string>;
  /** Why the last act was refused, in the server's words. */
  error: string | null;
}

export const useGame = create<Game>(() => ({ open: null, info: null, pages: {}, move: "bar", sting: "beat", said: {}, error: null }));

const auth: Record<string, string> = token ? { "x-m2-token": token } : {};

async function request<T>(path: string, body?: unknown): Promise<T> {
  const res = await http(path, {
    method: body === undefined ? "GET" : "POST",
    headers: { "content-type": "application/json", ...auth },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const data = await readJson(res);
  if (!res.ok) throw new Error(data.error ?? `HTTP ${res.status}`);
  return data as T;
}

const session = () => useStore.getState().graph?.session ?? null;

/** Open or close the card (View ▸ Game Preview, the command palette). */
export function toggleGame() {
  const s = session();
  const open = useGame.getState().open;
  useGame.setState({ open: open !== null && open === s ? null : s, error: null });
  if (s !== null && open !== s) void refreshGame();
}

export const closeGame = () => useGame.setState({ open: null, error: null });

/** Ask again what the song gives a game. */
export async function refreshGame() {
  try {
    const info = await request<GameInfo>("/api/game");
    useGame.setState({ info });
    return info;
  } catch (e) {
    useGame.setState({ info: null, error: e instanceof Error ? e.message : String(e) });
    return null;
  }
}

/** The page the card opens on (GAME-60): Music when the song has a part, a stinger track or a game value, else Sounds; or the one chosen for this song. */
export function pageOf(info: GameInfo | null, dir: string | undefined, pages: Record<string, Page>): Page {
  if (dir && pages[dir]) return pages[dir];
  if (!info) return "music";
  return info.music.parts.length || info.music.stingers.length || info.values.length ? "music" : "sounds";
}

const say = (key: string, words: string) => useGame.setState((g) => ({ said: { ...g.said, [key]: words }, error: null }));
const refused = (e: unknown) => useGame.setState({ error: e instanceof Error ? e.message : String(e) });

/** Each poll's wait while a move waits for its line, and the most it polls for. */
const POLL_MS = 150;
const POLL_FOR_MS = 120_000;
let polling = 0;

/** Ask again until no move waits: the card says where one waits, then the part it landed in. */
async function follow() {
  const mine = ++polling;
  const until = performance.now() + POLL_FOR_MS;
  while (mine === polling && useGame.getState().open !== null && performance.now() < until) {
    const info = await refreshGame();
    if (!info?.waiting) return;
    await new Promise((r) => setTimeout(r, POLL_MS));
  }
}

/** Move to part `part` on the next line chosen (GAME-61), as a game's `to()` does. */
export async function moveTo(part: string) {
  try {
    const r = await request<{ waiting: number | null }>("/api/game/to", { session: session(), part, at: useGame.getState().move });
    useGame.setState({ error: null });
    if (r.waiting !== null) await refreshGame().then(() => follow());
    else await refreshGame();
  } catch (e) {
    refused(e);
  }
}

/** A marker's Move here on the next bar (GAME-60): the part it starts, as `to(part)` with no line given. Answers why not, in words, or null. */
export async function moveHere(part: string): Promise<string | null> {
  try {
    const r = await request<{ waiting: number | null }>("/api/game/to", { session: session(), part, at: "bar" });
    if (useGame.getState().open !== null) {
      if (r.waiting !== null) void refreshGame().then(() => follow());
      else void refreshGame();
    }
    return null;
  } catch (e) {
    return e instanceof Error ? e.message : String(e);
  }
}

/** Play a stinger on the next line chosen (GAME-62). */
export async function playStinger(track: string) {
  try {
    const r = await request<{ take: number | null; takes: number }>("/api/game/stinger", { session: session(), track, at: useGame.getState().sting });
    say(`stinger:${track}`, r.take === null ? "no take" : `take ${r.take} of ${r.takes}`);
  } catch (e) {
    refused(e);
  }
}

/** Play one take of a sound effect now (GAME-63). */
export async function playSound(sound: string) {
  try {
    const r = await request<{ take: number; takes: number }>("/api/game/play", { session: session(), sound });
    say(`sound:${sound}`, `take ${r.take} of ${r.takes}`);
  } catch (e) {
    refused(e);
  }
}

/** The newest value asked for each game value, sent one at a time: a drag sends many. */
const wanted = new Map<string, number | null>();
const sending = new Set<string>();

/** Set game value `name` listening only (GAME-64); null puts back the song's own. */
export async function setValue(name: string, value: number | null) {
  wanted.set(name, value);
  // What plays shows at once; the server's answer confirms it.
  useGame.setState((g) => ({
    info: g.info && { ...g.info, values: g.info.values.map((v) => (v.name === name ? { ...v, value: value ?? v.song, set: value !== null } : v)) },
  }));
  if (sending.has(name)) return;
  sending.add(name);
  try {
    while (wanted.has(name)) {
      const v = wanted.get(name)!;
      wanted.delete(name);
      await request("/api/game/value", { session: session(), name, value: v });
    }
  } catch (e) {
    refused(e);
  } finally {
    sending.delete(name);
  }
}

// A song opened in place of another closes the card: it is that song's.
useStore.subscribe((s, before) => {
  if (s.graph?.session !== before.graph?.session && useGame.getState().open !== null) useGame.setState({ open: null, info: null, said: {}, error: null });
});
