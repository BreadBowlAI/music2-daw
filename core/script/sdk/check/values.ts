// Game values (GAME-1), checked as the app's code editor checks songs: `value(name, default,
// options)` gives a control signal that any input taking a number reads, a quantity's default gives
// it its unit, and a misspelt option, a range that isn't a pair, a unit that isn't one or that
// differs from its quantity's are marked where they are written. A line that should fail carries
// `@ts-expect-error`, so a type that stops refusing it fails the check too.

import { db, hz, khz, value, type Audio, type Control } from "@m2/core";
import { follow, osc, vca } from "std/dsp";
import { lowpass } from "std/filter";
import { duck } from "std/fx";
import { range, scale, xrange } from "std/math";
import { mixer } from "std/mix";

declare const x: Audio, kick: Audio;

const danger = value("danger", 0, { range: [0, 1] });
const cutoff: Control<"hz"> = value("cutoff", hz(800), { range: [200, 4000], log: true });
const level: Control<"db"> = value("level", -6, { unit: "db", range: [-60, 6] });
const bright: Control<"hz"> = value("bright", khz(2));
const plain: Control = value("plain", 0.5);

export const values: Audio[] = [
  // A layer: silent at 0, a quarter at 0.5, full at 1 (danger squared, a curve).
  vca(x, scale(danger, danger)),
  lowpass(x, cutoff),
  lowpass(x, xrange(danger, hz(400), hz(4000))),
  lowpass(osc.saw(110), bright),
  mixer({ x: { in: x, db: level }, y: { in: x, db: range(danger, db(-96), db(0)) }, z: x }),
  duck(x, follow(kick), { depth: range(plain, db(-24), db(0)) }),
];

export const refused = [
  // @ts-expect-error a game value has a default
  value("danger"),
  // @ts-expect-error its default is a number or a quantity, not a string
  value("danger", "0"),
  // @ts-expect-error an option it hasn't got
  value("danger", 0, { rnage: [0, 1] }),
  // @ts-expect-error a range is two numbers
  value("danger", 0, { range: [0] }),
  // @ts-expect-error log is true or false
  value("cutoff", hz(800), { range: [20, 20000], log: "yes" }),
  // @ts-expect-error a unit is one of the units
  value("level", -6, { unit: "volts" }),
  // @ts-expect-error the default's unit is hz, so the value's is hz
  value("cutoff", hz(800), { unit: "db" }),
  // @ts-expect-error the value is in hz, not dB
  ((): Control<"db"> => value("cutoff", hz(800)))(),
];
