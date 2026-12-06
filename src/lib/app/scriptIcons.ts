// The icons of the scripts that ship with gEdit, for their buttons on the Tools tab
// (`ScriptsMenu.svelte`, `scope="bundled"`).
//
// A script's header has no icon field, and the user's own scripts stay plain text buttons:
// the picture belongs to a command gEdit knows, so it is chosen here by the file name of
// the bundled script, which is also the name the Rust port answers to. A bundled script
// that is not in the table (a new one, before its row is added) gets the generic icon.

import type { Component } from 'svelte';
import Calculator from 'lucide-svelte/icons/calculator';
import Drill from 'lucide-svelte/icons/drill';
import FastForward from 'lucide-svelte/icons/fast-forward';
import FlipHorizontal2 from 'lucide-svelte/icons/flip-horizontal-2';
import Gauge from 'lucide-svelte/icons/gauge';
import ListChecks from 'lucide-svelte/icons/list-checks';
import Move from 'lucide-svelte/icons/move';
import Play from 'lucide-svelte/icons/play';
import RotateCw from 'lucide-svelte/icons/rotate-cw';
import RulerDimensionLine from 'lucide-svelte/icons/ruler-dimension-line';
import Timer from 'lucide-svelte/icons/timer';
import Wrench from 'lucide-svelte/icons/wrench';

import { asIcon } from '$lib/app/icons';

const ICONS: Readonly<Record<string, Component>> = {
  'address_arithmetic.py': asIcon(Calculator),
  'expand_cycles.py': asIcon(Drill),
  'extents.py': asIcon(RulerDimensionLine),
  'mirror.py': asIcon(FlipHorizontal2),
  'program_checks.py': asIcon(ListChecks),
  'rotate.py': asIcon(RotateCw),
  'scale_feed.py': asIcon(FastForward),
  'scale_speed.py': asIcon(Gauge),
  'time_estimate.py': asIcon(Timer),
  'tool_list.py': asIcon(Wrench),
  'translate.py': asIcon(Move),
};

const FALLBACK = asIcon(Play);

/** The file names that have an icon of their own (for the test that holds the table complete). */
export const SCRIPT_ICON_FILES: readonly string[] = Object.keys(ICONS);

/** The icon of the bundled script `fileName`. */
export function bundledScriptIcon(fileName: string): Component {
  return Object.hasOwn(ICONS, fileName) ? ICONS[fileName] : FALLBACK;
}
