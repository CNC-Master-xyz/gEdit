# Owner review pages

The things in [the roadmap](../roadmap.md#waiting-on-a-fact-not-open-work) under "Waiting on a fact" (until 2026-12-28 in `TODO.md`, under "Waiting on the owner or a control expert, after the tag") no longer hold the v1.2.0 tag (the owner's decision of 2026-12-06; see [the finish plan](../archive/v1.2-finish.md#c-kept-marked-after-the-tag-no-longer-holds-the-tag)): until they are answered, gEdit shows them marked. These pages turn them into checklists, so you can work through them at your own pace, in the repository, and tick the boxes (`[ ]` becomes `[x]`) as you go. Commit the ticks as you like; nothing depends on the order.

How to use a page:

1. Pick a page below and work through it top to bottom, or take one group of rows.
2. Do what the row says on your control or in the app. A row you cannot answer yet stays unticked.
3. Where something is wrong, write it beside the row (a few words are enough) and leave the box empty.
4. When a review page is fully ticked ([templates](templates.md), [code data](code-data.md) and [the P4a flags](p4a-flags.md)), a later batch removes the "review pending" marks of those entries. Ticking the box does not change the program by itself.

| Page | What it covers | Rows |
|---|---|---|
| [templates.md](templates.md) | The built-in templates, by set: read the inserted text against your control | 257 |
| [code-data.md](code-data.md) | Code entries filled in from the manuals in bug-fix round 1 and the v1.2.0 NC fix round, marked for your review (also P4b and the control help round), with the rows the earlier counts missed, and the Okuma machining centre, Haas, Mazak, Brother, Heidenhain DIN/ISO and Fagor as sets (the Heidenhain DIN/ISO and Fagor entries await your review; these dialects have no templates) | 374 (373 open) |
| [machine-facts.md](machine-facts.md) | What only your machines can say, per control, and where each fact is set in gEdit | 47 (57 open boxes on 2026-12-06) |
| [manual-checks.md](manual-checks.md) | Checks on a real machine: macOS, Windows and Linux bundles, then features, including the renumber and review round X checks | 103 |
| [exit-goldens.md](exit-goldens.md) | The exit-criteria goldens of Phase 1 and 2 and the translate, rotate and mirror goldens (P4a), none of them reviewed yet | 132 |
| [owner-public-goldens.md](owner-public-goldens.md) | The goldens of your published programs (profile and program map), marked `ownerReviewed: false` | 23 |
| [p4a-flags.md](p4a-flags.md) | The arc direction and compensation side flags (`G2`/`G3`, `G41`/`G42`, `RL`/`RR`, `DR+`/`DR-`) per dialect | 19 |

The release build's own test is part B of [the finish plan](../archive/v1.2-finish.md#b-the-owners-test-of-v120-holds-the-tag); the rows of [machine-facts.md](machine-facts.md) and of [manual-checks.md](manual-checks.md) do not hold the tag. The multi-channel presets (D64 in [the roadmap](../roadmap.md#machine-facts-per-control)) and the private programs in `tests/real/` are not on these pages; they are answered by checking presets and by adding programs, not by ticking.
