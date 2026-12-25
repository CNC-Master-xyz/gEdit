// The results rows for data entries (`core/nc/dataEntry.ts`: Fanuc `G10 L52` … `G11`), shared
// by Renumber and Remove Block Numbers: one row for each data entry, on its first line, which
// says why the `N` words from there on kept their text. A data entry without its end code is a
// warning, because then everything down to the next program (or the end) was left alone.

import { dataEntryOf, type DataEntryRegions } from '$lib/core/nc/dataEntry';
import { t } from '$lib/i18n';
import type { Located } from '$lib/app/types';
import type { TransformContext } from './types';

/** The number of lines, without the empty element a final newline leaves in the array. */
function lengthOf(lines: readonly string[]): number {
  return lines.length > 0 && lines[lines.length - 1] === '' ? lines.length - 1 : lines.length;
}

/** True when nothing of the program stands below `lines`, as far as this run can tell. */
function reachesDocumentEnd(ctx: TransformContext, lines: readonly string[]): boolean {
  const firstLine = Math.trunc(ctx.firstLine);
  if (ctx.document === undefined) return firstLine <= 1;
  return firstLine - 1 + lines.length >= lengthOf(ctx.document);
}

/** One row for each data entry of the run, in line order. */
export function dataEntryRows(regions: DataEntryRegions, lines: readonly string[], ctx: TransformContext): Located[] {
  const rule = dataEntryOf(ctx.cp);
  if (rule === null || regions.list.length === 0) return [];
  const toTheEnd = reachesDocumentEnd(ctx, lines);
  const length = lengthOf(lines);
  return regions.list.map((region) => {
    // A selection that ends inside a data entry cannot tell whether an end code follows.
    const missing = !region.closed && (region.last < length - 1 || toTheEnd);
    const params = { count: region.last - region.first + 1, open: rule.openText, end: rule.endText };
    return {
      line: ctx.firstLine + region.first,
      message: t(missing ? 'ncNumbering.dataEntry.noEndRow' : 'ncNumbering.dataEntry.row', params),
      severity: missing ? 'warning' : 'info',
    };
  });
}
