// The game preview's card (GAME-60, docs/designs/games/preview.md): the open song played as a game
// plays it. At the timeline's lower right, as the keyboard piano's card is, above it when both are
// open. Music lists the parts (a click moves there on the line chosen), the stinger tracks (a click
// plays one) and the game values (a bar, listening only); Sounds lists the sound effects (a click
// plays one take). Each act is the web's own engine path, on the server.

import clsx from "clsx";
import { Play, X, Zap } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { onFrame } from "../lib/clock";
import { closeGame, type GameInfo, type GamePart, type GameTrack, type GameValue, type MoveAt, moveTo, pageOf, type Page, playSound, playStinger, refreshGame, setValue, type StingAt, useGame } from "../lib/game";
import { position, type GraphState, type Meter } from "../lib/graph";
import { barOf } from "../lib/markers";
import { keyName, mod } from "../lib/native";
import { tones } from "../lib/palette";
import { usePiano } from "../lib/piano";
import { useStore } from "../lib/store";
import { Bar } from "./Bar";
import { useKnobDrag } from "./Knob";
import { Button, keepFocus, Segment } from "./ui";

/** The card's width. */
const WIDTH = 280;

/** A stinger track's mark (GAME-60), wherever tracks are listed: one icon, one meaning. */
export function StingerMark({ name, size = 14 }: { name: string; size?: number }) {
  return (
    <span
      data-testid="stinger-mark"
      className="shrink-0 inline-flex text-fg-muted"
      title={`${name} is a stinger track: its clips play only when a game calls for one, over the music. View ▸ Game Preview plays one.`}
    >
      <Zap size={size} aria-hidden />
      <span className="sr-only">Stinger</span>
    </span>
  );
}

/** Where the card sits: 16 px in from the timeline's lower right, above the keyboard piano's card while it shows. */
function useCorner(session: number) {
  const piano = usePiano((s) => s.on);
  const [at, setAt] = useState<{ right: number; bottom: number; height: number } | null>(null);
  useLayoutEffect(() => {
    const timeline = document.querySelector<HTMLElement>("[data-testid=timeline]");
    if (!timeline) return setAt(null);
    const measure = () => {
      const r = timeline.getBoundingClientRect();
      const card = document.querySelector<HTMLElement>("[data-testid=keyboard-piano]");
      const under = card ? card.getBoundingClientRect().height + 8 : 0;
      setAt({ right: window.innerWidth - r.right + 16, bottom: window.innerHeight - r.bottom + 16 + under, height: Math.max(120, r.height - 32 - under) });
    };
    measure();
    const watch = new ResizeObserver(measure);
    watch.observe(timeline);
    window.addEventListener("resize", measure);
    return () => {
      watch.disconnect();
      window.removeEventListener("resize", measure);
    };
  }, [session, piano]);
  return at;
}

export default function GamePreview() {
  const open = useGame((s) => s.open);
  const graph = useStore((s) => s.graph);
  return graph && open === graph.session ? <Card graph={graph} /> : null;
}

function Card({ graph }: { graph: GraphState }) {
  const { info, pages, error } = useGame();
  const at = useCorner(graph.session);
  const page = pageOf(info, graph.dir, pages);
  const markers = JSON.stringify(graph.timeline.markers);
  // What there is to play follows the song: each revision, and each change of the markers.
  useEffect(() => {
    void refreshGame();
  }, [graph.view.revision, markers]);
  const pick = (p: Page) => useGame.setState((g) => ({ pages: { ...g.pages, [graph.dir]: p } }));
  return createPortal(
    <div
      data-testid="game-preview"
      data-page={page}
      role="group"
      aria-label="Game preview"
      className="fixed z-[45] flex flex-col rounded-md border border-line bg-raised shadow-lift animate-rise cursor-default overflow-hidden"
      style={{ width: WIDTH, maxHeight: at?.height ?? 480, right: at?.right ?? 16, bottom: at?.bottom ?? 16 }}
      onKeyDown={(e) => {
        if (e.key === "Escape") {
          e.stopPropagation();
          closeGame();
        }
      }}
    >
      <div className="h-8 shrink-0 pl-3 pr-1 flex items-center gap-2 bg-chrome border-b border-line">
        <span className="flex-1 min-w-0 truncate text-sm font-semibold text-fg">Game preview</span>
        <div role="tablist" aria-label="What the song is to a game" className="shrink-0 h-ctl-sm flex items-center gap-0.5 p-0.5 rounded-sm bg-hover">
          {(["music", "sounds"] as const).map((p) => (
            <Segment
              key={p}
              role="tab"
              aria-selected={page === p}
              data-game-page={p}
              on={page === p}
              title={p === "music" ? "The song as a game's music: its parts, stingers and game values" : "The song as a game's sound bank: each track a sound effect"}
              onClick={() => pick(p)}
            >
              {p === "music" ? "Music" : "Sounds"}
            </Segment>
          ))}
        </div>
        <Button size="sm" aria-label="Close the game preview" title="Close the game preview (Esc)" onClick={closeGame} className="w-ctl-sm !px-0 shrink-0">
          <X size={14} />
        </Button>
      </div>
      <div className="min-h-0 overflow-y-auto py-1">
        {!info ? (
          <p className="px-3 py-2 text-sm text-fg-muted">{error ?? "…"}</p>
        ) : page === "music" ? (
          <Music info={info} meter={graph.timeline.meter} colours={colours(graph)} />
        ) : (
          <Sounds info={info} colours={colours(graph)} />
        )}
      </div>
      {error && info && (
        <p data-testid="game-error" role="alert" className="shrink-0 px-3 py-2 border-t border-line text-xs text-danger-strong">
          {error}
        </p>
      )}
    </div>,
    document.body,
  );
}

/** Each track's colour by its key. */
const colours = (graph: GraphState) => Object.fromEntries(graph.timeline.tracks.map((t) => [t.module, t.colour]));

function Section({ title, tools, children }: { title: string; tools?: React.ReactNode; children: React.ReactNode }) {
  return (
    <section aria-label={title} className="px-1 pb-1">
      <div className="h-7 px-2 flex items-center gap-2">
        <h3 className="flex-1 text-xs font-semibold text-fg-muted">{title}</h3>
        {tools}
      </div>
      {children}
    </section>
  );
}

/** A section's line, as a segmented control: which line a move or a stinger waits for. */
function Lines<T extends string>({ label, value, options, onPick }: { label: string; value: T; options: [T, string, string][]; onPick: (v: T) => void }) {
  return (
    <div role="radiogroup" aria-label={label} className="shrink-0 flex items-center gap-0.5 p-0.5 rounded-sm bg-hover">
      {options.map(([v, words, tip]) => (
        <Segment key={v} role="radio" aria-checked={value === v} data-line={v} on={value === v} title={tip} onClick={() => onPick(v)} className="!h-[18px] !px-1.5 !text-xs">
          {words}
        </Segment>
      ))}
    </div>
  );
}

/** One row: a button, its name, and at its right what it is or what it just did. */
function Row({ testid, name, mark, said, lit, saidTone, title, onClick }: { testid: string; name: string; mark?: React.ReactNode; said: string; lit?: boolean; saidTone?: string; title: string; onClick: () => void }) {
  return (
    <button
      data-testid={testid}
      data-name={name}
      title={title}
      onMouseDown={keepFocus}
      onClick={onClick}
      className="w-full h-7 px-2 flex items-center gap-2 rounded-sm text-left cursor-pointer hover:bg-hover active:bg-press focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent transition-colors duration-80 ease-linear"
    >
      <span className="w-3.5 shrink-0 inline-flex justify-center">{mark}</span>
      <span className={clsx("flex-1 min-w-0 truncate text-sm", lit ? "font-semibold text-fg-strong" : "text-fg")}>{name}</span>
      <span data-said className={clsx("shrink-0 text-xs tabular-nums", saidTone ?? "text-fg-muted")}>
        {said}
      </span>
    </button>
  );
}

const Chip = ({ colour }: { colour: string | undefined }) => <span aria-hidden className="size-2 rounded-xs" style={{ background: tones(colour).bar }} />;

const takes = (n: number) => (n === 1 ? "1 take" : `${n} takes`);

function Music({ info, meter, colours }: { info: GameInfo; meter: Meter[]; colours: Record<string, string | undefined> }) {
  const { move, sting, said } = useGame();
  const playing = usePart(info.music.parts);
  const waiting = info.waiting;
  const bars = (p: GamePart) => {
    const [a, b] = [barOf(meter, p.start), barOf(meter, p.end - 1e-6)];
    return a === b ? `bar ${a}` : `bars ${a}–${b}`;
  };
  const line = (beat: number) => (barOf(meter, beat + 1e-6) !== barOf(meter, beat - 1e-6) ? `on bar ${barOf(meter, beat + 1e-6)}` : `on ${position(meter, beat)}`);
  return (
    <>
      <Section
        title="Parts"
        tools={
          <Lines<MoveAt>
            label="A move waits for"
            value={move}
            onPick={(v) => useGame.setState({ move: v })}
            options={[
              ["now", "Now", "Move at once"],
              ["beat", "Beat", "Move on the next beat"],
              ["bar", "Bar", "Move on the next bar, as a game's to() does unless told"],
              ["end", "End", "Move at the end of the part that plays"],
            ]}
          />
        }
      >
        {info.music.parts.length === 0 ? (
          <p className="px-2 pb-1 text-xs text-fg-muted">Mark the song's parts with markers on the ruler: each marker names a part, to the next one.</p>
        ) : (
          info.music.parts.map((p, i) => {
            const waits = waiting?.part === p.name;
            return (
              <Row
                key={p.name}
                testid="game-part"
                name={p.name}
                mark={i === playing ? <Play size={12} fill="currentColor" aria-label="Plays now" className="text-fg-muted" /> : undefined}
                lit={i === playing}
                said={waits ? line(waiting.beat) : bars(p)}
                saidTone={waits ? "text-accent" : undefined}
                title={`Move to ${p.name} ${move === "now" ? "now" : move === "end" ? "when the part that plays ends" : `on the next ${move}`}, and loop it`}
                onClick={() => void moveTo(p.name)}
              />
            );
          })
        )}
      </Section>
      <Section
        title="Stingers"
        tools={
          <Lines<StingAt>
            label="A stinger plays on"
            value={sting}
            onPick={(v) => useGame.setState({ sting: v })}
            options={[
              ["beat", "Beat", "Play it on the next beat, as a game's stinger() does unless told"],
              ["bar", "Bar", "Play it on the next bar"],
            ]}
          />
        }
      >
        {info.music.stingers.length === 0 ? (
          <p className="px-2 pb-1 text-xs text-fg-muted">A stinger track's clips play only when a game calls for one: declare one with stinger("win", …) in the song's code.</p>
        ) : (
          info.music.stingers.map((t) => <TrackRow key={t.track} kind="stinger" t={t} colour={colours[t.track]} said={said[`stinger:${t.track}`]} onPlay={playStinger} />)
        )}
      </Section>
      <Section title="Game values">
        {info.values.length === 0 ? (
          <p className="px-2 pb-1 text-xs text-fg-muted">A game value is a number the game sets: declare one with value("danger", 0) in the song's code.</p>
        ) : (
          info.values.map((v) => <ValueRow key={v.name} v={v} />)
        )}
      </Section>
    </>
  );
}

function Sounds({ info, colours }: { info: GameInfo; colours: Record<string, string | undefined> }) {
  const said = useGame((s) => s.said);
  return (
    <Section title="Sound effects">
      {info.sounds.length === 0 ? (
        <p className="px-2 pb-1 text-xs text-fg-muted">Each track with a clip is a sound effect a game plays: add a track and a clip.</p>
      ) : (
        info.sounds.map((t) => <TrackRow key={t.track} kind="sound" t={t} colour={colours[t.track]} said={said[`sound:${t.track}`]} onPlay={playSound} />)
      )}
    </Section>
  );
}

function TrackRow({ kind, t, colour, said, onPlay }: { kind: "stinger" | "sound"; t: GameTrack; colour: string | undefined; said: string | undefined; onPlay: (track: string) => Promise<void> }) {
  const sting = useGame((s) => s.sting);
  return (
    <Row
      testid={kind === "stinger" ? "game-stinger" : "game-sound"}
      name={t.label}
      mark={kind === "stinger" ? <Zap size={14} aria-hidden className="text-fg-muted" /> : <Chip colour={colour} />}
      said={said ?? takes(t.takes)}
      title={
        kind === "stinger"
          ? `Play ${t.label} over the music on the next ${sting}: one of its takes, never the one before`
          : `Play ${t.label} as a game plays it: one of its takes, alone, never the one before`
      }
      onClick={() => void onPlay(t.track)}
    />
  );
}

/** A value's place along its range, 0..1, and back: on a log curve when it says so. */
function curve(v: GameValue) {
  const [lo, hi] = v.range ?? [0, 1];
  const log = v.log && lo > 0 && hi > 0;
  const to = (x: number) => (log ? Math.log(x / lo) / Math.log(hi / lo) : (x - lo) / (hi - lo || 1));
  const from = (u: number) => (log ? lo * Math.pow(hi / lo, u) : lo + u * (hi - lo));
  return { to: (x: number) => Math.min(1, Math.max(0, to(x))), from };
}

const words = (x: number, unit: string | null) => `${Math.abs(x) >= 100 ? x.toFixed(0) : x.toFixed(2)}${unit ? ` ${unit}` : ""}`.replace("-", "−");

/** A game value's bar (GAME-64): listening only. Dragged, it plays as a game sets it; ⌥-click or ⌫ puts back the song's own. */
function ValueRow({ v }: { v: GameValue }) {
  const c = curve(v);
  const at = c.to(v.value);
  const bar = useRef<HTMLDivElement>(null);
  const { pointer, handlers } = useKnobDrag({
    value: at,
    reset: c.to(v.song),
    disabled: false,
    onChange: (u) => void setValue(v.name, Math.abs(u - c.to(v.song)) < 1e-9 ? null : c.from(u)),
    onStart: () => {},
    onEnd: () => {},
    onCancel: () => {},
    focus: () => bar.current?.focus(),
  });
  const readout = words(v.value, v.unit);
  return (
    <div
      data-testid="game-value"
      data-name={v.name}
      data-set={v.set || undefined}
      title={`${v.name}: a game value. Drag up or down to hear it as a game sets it, listening only: the song's code says ${words(v.song, v.unit)}. ${mod.alt}-click or ${keyName("Backspace")} to hear the song's own.`}
      className="group/knob h-7 px-2 flex items-center gap-2"
      {...handlers}
    >
      <span className="w-3.5 shrink-0" />
      <Bar
        bar={bar}
        value={at}
        bipolar={false}
        disabled={false}
        readout={readout}
        label={v.name}
        reset={c.to(v.song)}
        pointer={pointer}
        dragging={!!pointer}
        onChange={(u) => void setValue(v.name, Math.abs(u - c.to(v.song)) < 1e-9 ? null : c.from(u))}
        onStep={(n) => void setValue(v.name, c.from(Math.min(1, Math.max(0, at + n / 100))))}
        onType={() => {}}
      >
        <span className="flex-1 min-w-0 truncate text-fg">{v.name}</span>
        <span data-value className={clsx("shrink-0 tabular-nums", v.set ? "text-accent font-medium" : "text-fg-muted")}>
          {readout}
        </span>
      </Bar>
    </div>
  );
}

/** The part the playhead is in, by its place: drawn again only when that changes, never each frame. */
function usePart(parts: GamePart[]) {
  const [at, setAt] = useState(-1);
  useEffect(() => onFrame((beat) => setAt(parts.findIndex((p) => beat >= p.start - 1e-6 && beat < p.end - 1e-6))), [parts]);
  return at;
}
