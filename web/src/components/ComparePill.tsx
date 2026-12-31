import clsx from "clsx";
import { ArrowLeftRight } from "lucide-react";
import { compare, switchMatch, useCompare, type Match } from "../lib/compare";
import { keepFocus } from "./ui";

/**
 * The Compare pill (D2): "Before: Claude: brighter hats" while the song plays without the newest
 * change made elsewhere, "After: …" while it plays as it is. It shows what the server says. V (or a
 * click on it) flips it; Esc closes it and keeps what plays (on Before, that undoes the change);
 * anything else you do closes it at After. Compare never writes the song. While it shows, agents
 * wait.
 *
 * Beside the name, how the two are matched in loudness (AGENT-50), in the server's words: a click
 * there switches the match off and on, and moves neither side. The pill keeps one width whatever it
 * says (less in a bar too full for it), so nothing beside it moves as the words change.
 */
export default function ComparePill({ session }: { session: number }) {
  const pill = useCompare((s) => (s.pill?.session === session ? s.pill : null));
  if (!pill) return null;
  const side = pill.after ? "After" : "Before";
  const { match } = pill;
  const words = match.words[pill.after ? 1 : 0];
  // Nothing to switch: they aren't matched, or neither is turned down.
  const idle = match.state !== "matching" && !match.match?.gains.some((g) => g < 0);
  return (
    <div
      role="group"
      aria-label="Compare"
      data-testid="compare-pill"
      data-side={side.toLowerCase()}
      onMouseDown={keepFocus}
      onClick={() => void compare()}
      title={`${side}: ${pill.name}. V flips between before and after. Esc keeps what you hear: on Before, that undoes the change. Anything else goes back to the song as it is. Agents wait meanwhile.`}
      className="ml-2 h-ctl-sm px-2 w-[380px] min-w-[248px] shrink-[999] rounded-sm inline-flex items-center gap-1.5 text-sm font-medium whitespace-nowrap cursor-pointer bg-accent-soft text-accent-strong hover:bg-[color-mix(in_oklab,var(--color-accent-soft)_88%,var(--color-accent-strong))] transition-colors duration-80 ease-linear"
    >
      {/* For the keyboard: its click is the pill's, as a press anywhere on the pill is. */}
      <button data-testid="compare-flip" className="flex-1 min-w-[72px] rounded-sm inline-flex items-center gap-1.5 cursor-pointer">
        <ArrowLeftRight size={14} className="shrink-0" aria-hidden />
        <span className="min-w-0 truncate">
          {side}: <span className="font-normal">{pill.name}</span>
        </span>
      </button>
      <button
        data-testid="compare-match"
        data-state={match.state}
        aria-pressed={match.on}
        aria-disabled={idle || undefined}
        onClick={(e) => {
          e.stopPropagation();
          if (!idle) void switchMatch();
        }}
        title={about(match, idle)}
        className={clsx(
          "h-ctl-xs px-1.5 min-w-[132px] max-w-[256px] rounded-sm text-left font-normal truncate transition-colors duration-80 ease-linear",
          idle ? "cursor-default" : "cursor-pointer hover:bg-hover active:bg-press",
          !match.on && "text-fg",
        )}
      >
        {words}
      </button>
      <span aria-hidden className="shrink-0 px-1 rounded-xs border border-current/30 text-xs font-medium leading-4">
        V
      </span>
      {/* Said aloud as it changes, wherever the keyboard is. */}
      <span role="status" className="sr-only">
        {side}. {words}
      </span>
    </div>
  );
}

/** The match in full, for its hover: what it was made by, over which bars, and what a click does. */
function about({ state, on, bars: [first, last], why, says }: Match, idle: boolean) {
  const over = first === last ? `bar ${first}` : `bars ${first}–${last}`;
  const also = (says ?? []).map((s) => ` ${s}.`).join("");
  if (state === "matching") return `Measuring how loud Before and After are, over ${over}. V works meanwhile. Click to ${on ? "hear both as they are" : "match them"}.`;
  if (state === "not matched") return `Not matched: ${why}. Both play as they are.${also}`;
  if (idle) return `By the meter, over ${over}. Neither is turned down.${also}`;
  if (!on) return `By the meter, over ${over}. Both play as they are. Click to turn the louder one down while you compare.${also}`;
  return `Matched by the meter, over ${over}: the louder one is turned down while you compare, so it doesn't seem better only for being louder. The song and its export don't change. Click to hear both as they are.${also}`;
}
