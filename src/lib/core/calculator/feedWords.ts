// The feed words that belong to an M function and not to the path (`M128 F1000`, `M140 MB 50 F750`,
// the factor of `M103 F20`). Pure; the reading (`selection.ts`) and the writing (`write.ts`) ask it.

import type { InspectView } from '$lib/core/codes/inspect';
import { isAssignmentWord, lookupCode } from '$lib/core/codes/lookup';
import { isFeedWord, paramOf } from '$lib/core/codes/wordValue';
import type { NcToken } from '$lib/core/nc/types';
import type { ProgramBlock } from './selection';

const upper = (text: string | null | undefined): string => (text ?? '').toUpperCase();

/** An M function of the block that takes a feed word of its own behind it. */
export interface FeedFunction {
  token: NcToken;
  line: number;
  /** The end of what the function has in this line: of the `50` of `M140 MB 50`. */
  end: number;
  /** The feed word is a feed. False for the factor of M103, which is no value of a card. */
  isFeed: boolean;
  /** The first feed behind it in the block. */
  feed: NcToken | null;
  /** Another M function stands between it and that feed. */
  unclear: boolean;
}

// The control reads a feed behind these functions as theirs, not as the feed of the path:
//   M128  "behind M128 you can enter a feed" for the compensating moves, `… RL F125 M128 F1000`
//         (TNC 640 Klartext 340590-05, p. 465-466)
//   M140  the feed of the retract; without one the control retracts at rapid,
//         `L X+0 Y+38.5 F125 M140 MB 50 F750` (TNC 640 Klartext 892903-18, p. 238-239)
//   M103  no feed but the factor for plunging (TNC 128 Klartext 819494-15, p. 158-159)
// The code data has them as `ownWords`. M118 takes positions only (892903-18, p. 236-237), and
// M136 and M137 change the unit of the feed and take no word.

/** M103 is in the code data of DIN/ISO; that of Klartext does not describe it. */
const KLARTEXT_FACTORS: ReadonlySet<string> = new Set(['M103']);

export const isMFunction = (token: NcToken): boolean => token.kind === 'word' && upper(token.address) === 'M' && !isAssignmentWord(token);

/** The feed is given by a name: `FMAX`, `FAUTO`. */
export const isFeedName = (token: NcToken, view: InspectView): boolean => token.kind === 'keyword' && lookupCode(view.db, token.text)?.group === 'feedmode';

/** The M functions of the block with a feed word of their own, in written order. */
export function feedFunctions(block: ProgramBlock, view: InspectView): FeedFunction[] {
  const feedAddress = view.profile.addresses?.feed;
  if (!feedAddress) return [];
  const isFeed = (token: NcToken): boolean => (token.kind === 'word' && isFeedWord(view.profile, upper(token.address))) || isFeedName(token, view);
  const all = [...block.lines].sort(([a], [b]) => a - b).flatMap(([line, { tokens }]) => tokens.filter((token) => !['whitespace', 'comment', 'continuation'].includes(token.kind)).map((token) => ({ line, token })));
  return all.flatMap(({ line, token }, i): FeedFunction[] => {
    if (!isMFunction(token)) return [];
    const code = `M${Number(token.valueText)}`;
    const entry = lookupCode(view.db, token.text);
    const factor = view.profile.grammar === 'klartext' && KLARTEXT_FACTORS.has(code);
    if (!factor && !(entry?.ownWords ?? []).some((address) => upper(address) === upper(feedAddress))) return [];
    // Its other words stand directly behind it: `MB 50`, `MB50`, `MB MAX`.
    const names = new Set((entry?.params ?? []).map((param) => upper(param.address)).filter((address) => address !== upper(feedAddress)));
    const isName = (other: NcToken): boolean => names.has(upper(other.address ?? other.text));
    let last = i;
    while (all[last + 1]?.line === line) {
      const next = all[last + 1].token;
      const isValue = last > i && isName(all[last].token) && (next.address === undefined || next.kind === 'keyword');
      if (!isName(next) && !isValue) break;
      last++;
    }
    const behind = all.slice(i + 1).findIndex((other) => isFeed(other.token));
    const nextFunction = all.slice(i + 1).findIndex((other) => isMFunction(other.token));
    return [
      {
        token,
        line,
        end: all[last].token.end,
        isFeed: !factor && paramOf(entry, feedAddress)?.unit === 'feed',
        feed: behind < 0 ? null : all[i + 1 + behind].token,
        unclear: behind >= 0 && nextFunction >= 0 && nextFunction < behind,
      },
    ];
  });
}

/** The function whose own word the feed word `token` is, though it is no feed: the factor of M103. */
export function factorOwner(token: NcToken, block: ProgramBlock, view: InspectView): FeedFunction | null {
  if (!isFeedWord(view.profile, upper(token.address))) return null;
  return feedFunctions(block, view).find(({ feed, isFeed }) => feed !== null && !isFeed && feed.start === token.start && feed.text === token.text) ?? null;
}

/**
 * Other words for the feed of the path that rule out an F in their block. Sinumerik `FB=`, the feed of
 * this block alone, cannot be programmed together with F (840D sl NC-Programmierung, DE
 * 2019, p. 143). `FZ=`, the feed per tooth: a change between F and FZ deletes the other one (p. 145).
 */
const OTHER_PATH_FEEDS: Readonly<Record<string, readonly string[]>> = { sinumerik: ['FB', 'FZ'], 'sinumerik-mill': ['FB', 'FZ'] };

export const isOtherPathFeed = (token: NcToken, view: InspectView): boolean =>
  token.kind === 'word' && isAssignmentWord(token) && OTHER_PATH_FEEDS[view.db.dialect]?.includes(upper(token.address)) === true;
