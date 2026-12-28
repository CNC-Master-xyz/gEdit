#!/usr/bin/env python3
"""Reads the answers of the random comparison of the position commands.

`src-tauri/crates/gedit-nc/tests/position_compare.rs` writes them; its first lines say how to run it.

    compare_positions.py ANSWERS            the wrong runs of one file, by cause
    compare_positions.py BASE BRANCH        what differs between two trees with the same settings

The second form prints how many runs went from which class to which, then examples: wrong on the
branch and right or refused on the base; right on the base and refused on the branch (the cost); wrong
on both. Standard library only.
"""

import argparse
import re
import sys
from collections import Counter, defaultdict

GOOD = ("right", "left", "unchanged", "warned", "behind", "refused")


class Answers:
    def __init__(self, path):
        self.programs, self.runs, self.short, self.unread = {}, {}, [], 0
        with open(path, encoding="utf-8") as file:
            for row in file:
                kind, *cells = row.rstrip("\n").split("\t")
                if kind == "P":
                    self.programs[cells[0]] = (cells[1], cells[2].split(" | "))
                elif kind == "R":
                    names = ("class", "hash", "cause", "line", "reasons", "note", "text")
                    self.runs[cells[0]] = dict(zip(names, cells[1:]))
                elif kind == "S":
                    self.short.append(cells)
                elif kind == "X":
                    self.unread += 1

    def program(self, run_id):
        return self.programs[":".join(run_id.split(":")[:2])]

    def shown(self, run_id):
        """The program on one line, the selection in brackets."""
        lines = list(self.program(run_id)[1])
        part = run_id.split(":")[3]
        if part != "all":
            first, last = (int(number) for number in part.split("-"))
            lines[first - 1] = "[" + lines[first - 1]
            lines[last - 1] += "]"
        return " | ".join(lines)


def shape(text):
    """The text without its numbers."""
    return re.sub(r"\s+", " ", re.sub(r"[-+]?\d+\.?\d*", "0", text))


def one(answers, dialect, limit):
    keep = [i for i in answers.runs if not dialect or i.split(":")[0] == dialect]
    classes = Counter(answers.runs[i]["class"] for i in keep)
    print(f"{len(keep)} runs, {answers.unread} programs left out:", dict(classes.most_common()))
    names = sorted({i.split(":")[0] for i in keep})
    causes = defaultdict(Counter)
    shapes = defaultdict(Counter)
    for i in keep:
        run = answers.runs[i]
        if run["class"] in ("wrong", "behind", "panic"):
            causes[run["cause"] or "panic"][i.split(":")[0]] += 1
            shapes[run["cause"] or "panic"][answers.program(i)[0]] += 1
    print("\nwrong, by cause and dialect; behind: the selection is right, a move behind it is not")
    print(" " * 18 + "".join(f"{name[:11]:>12}" for name in names) + f"{'all':>8}")
    for cause, counts in sorted(causes.items(), key=lambda item: -sum(item[1].values())):
        cells = "".join(f"{counts[name]:>12}" for name in names)
        print(f"{cause:18}{cells}{sum(counts.values()):>8}")
    print("\nthe shapes they come from")
    for cause, counts in shapes.items():
        print(f"{cause:18}", ", ".join(f"{name} {n}" for name, n in counts.most_common(6)))
    print("\nshort examples")
    seen = Counter()
    for cells in sorted(answers.short, key=lambda cells: (cells[1], len(cells[2]))):
        i, cause, program, text, line, note, reasons = (cells + [""] * 7)[:7]
        command = i.split(":")[2]
        if dialect and i.split(":")[0] != dialect:
            continue
        seen[cause, command] += 1
        if seen[cause, command] <= limit:
            print(f"{cause} {i}\n    {program}\n    -> {text}\n    line {line}: {note} {reasons}")


def group_of(answers, i):
    run = answers.runs[i]
    return (i.split(":")[2], run["cause"] if run["class"] == "wrong" else run["reasons"])


def examples(title, ids, here, there, limit):
    print(f"\n== {title}: {len(ids)}")
    groups = defaultdict(list)
    for i in ids:
        groups[group_of(here, i)].append(i)
    for (command, why), members in sorted(groups.items(), key=lambda item: -len(item[1])):
        dialects = Counter(i.split(":")[0] for i in members)
        print(f"{len(members):6}  {command} {why}  ({', '.join(f'{d} {n}' for d, n in dialects.most_common())})")
        for i in sorted(members, key=lambda i: len(here.shown(i)))[:limit]:
            print(f"        {i}  {here.shown(i)}")
            for name, answers in (("base", there), ("branch", here)):
                run = answers.runs[i]
                if run["text"]:
                    print(f"          {name}: {run['text']}  ({run['note']})")


def two(base, branch, dialect, limit):
    both = [i for i in base.runs if i in branch.runs and (not dialect or i.split(":")[0] == dialect)]
    other = sum(base.programs[p][1] != branch.programs.get(p, ("", None))[1] for p in base.programs)
    if other or len(both) != len(base.runs):
        print(f"not the same settings: {other} programs differ, {len(both)} runs of {len(base.runs)} are in both")
    moves = Counter((base.runs[i]["class"], branch.runs[i]["class"]) for i in both)
    names = [n for n in ("right", "left", "warned", "behind", "unchanged", "refused", "wrong", "panic")
             if any(n in pair for pair in moves)]
    print(f"{len(both)} runs; rows: base, columns: branch")
    print(" " * 11 + "".join(f"{name:>11}" for name in names))
    for row in names:
        print(f"{row:11}" + "".join(f"{moves[row, column] or '-':>11}" for column in names))
    changed = [i for i in both if base.runs[i]["hash"] != branch.runs[i]["hash"]]
    print(f"{len(changed)} runs write another text")

    def pick(here, there):
        return [i for i in both if branch.runs[i]["class"] in here and base.runs[i]["class"] in there]

    bad = ("wrong", "panic")
    examples("wrong on the branch, not on the base", pick(bad, GOOD), branch, base, limit)
    examples("right on the base, refused on the branch", pick(("refused",), ("right", "left", "warned", "behind", "unchanged")), branch, base, limit)
    examples("wrong on both", pick(bad, bad), branch, base, limit)
    examples("a move behind the selection, new", pick(("behind",), ("right", "left", "warned", "unchanged")), branch, base, limit)
    fixed = pick(GOOD, bad)
    print(f"\n== wrong on the base, no longer on the branch: {len(fixed)}")
    for (cause, now), n in Counter((base.runs[i]["cause"], branch.runs[i]["class"]) for i in fixed).most_common():
        print(f"{n:6}  {cause} -> {now}")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("base")
    parser.add_argument("branch", nargs="?")
    parser.add_argument("--dialect", default="")
    parser.add_argument("--limit", type=int, default=1, help="examples of each group")
    args = parser.parse_args()
    if args.branch:
        two(Answers(args.base), Answers(args.branch), args.dialect, args.limit)
    else:
        one(Answers(args.base), args.dialect, args.limit)


if __name__ == "__main__":
    try:
        main()
    except BrokenPipeError:
        sys.exit(0)
