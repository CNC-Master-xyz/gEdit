#!/usr/bin/env python3
# /// gedit
# name = "Fanuc: tool count"
# description = "Lists every tool (T word) of the program, how often it is called and where it first appears."
# profiles = ["fanuc-gcode", "fanuc-lathe"]
# input = "document"
# output = "report"
# ///
"""FANUC TOOL COUNT - a demo script for gEdit.

What it does
    Looks at every line of the program for a T word (T5, T0101 ...) and shows a
    table in the Results panel: the tool, how many times it is called, and the
    line where it is called first. Click a row to jump to that line.

Things to try
    1. Change the table title ("Tool calls") in the last lines.
    2. Add a column, for example the line of the LAST call.
    3. Remove the lines that skip T0100, T0300 ... and see them show up as tools.

Good enough for a demo, not complete
    Text in ( ) is ignored. A T inside a macro expression (#100 = [T...]) or a
    tool prepared on one line and changed with M6 on the next (T2, then T2 M6)
    is counted for every T word it finds. On a lathe, T0100 (offset cancel) is
    skipped as "not a tool"; a real tool number ending in 00 would be missed.
"""

import json
import os
import re
import sys

# --- 1. Read what gEdit gives us -------------------------------------------
program_text = sys.stdin.read()            # the program, one string
lines = program_text.split("\n")           # now a list: one entry per line

# The context file holds the parameter values. This script has no parameters,
# but this is how you would read them (see fanuc_feed_check.py).
context = {}
context_path = os.environ.get("GEDIT_CONTEXT")
if context_path:
    with open(context_path, encoding="utf-8") as context_file:
        context = json.load(context_file)

# --- 2. Go through the program line by line --------------------------------
# A "regular expression" describes text to find. This one means: the letter T
# followed by one or more digits. The (?<![A-Z]) part says "not directly after
# another letter", so the T in a word like STOP is not taken for a tool.
tool_word = re.compile(r"(?<![A-Z])T(\d+)")

counts = {}        # tool -> how many times it is called
first_line = {}    # tool -> line number of the first call

line_number = 0
for line in lines:
    line_number = line_number + 1          # gEdit counts lines from 1

    # Throw away comments: everything between ( and ).
    block = re.sub(r"\([^)]*\)", "", line).upper()

    for number in tool_word.findall(block):
        # T0100, T0300 ... on a lathe only cancel the offset: not a tool.
        if len(number) == 4 and number.endswith("00"):
            continue
        tool = "T" + number
        if tool not in counts:
            counts[tool] = 0
            first_line[tool] = line_number
        counts[tool] = counts[tool] + 1

# --- 3. Print the result as a report ---------------------------------------
rows = []
for tool in counts:
    rows.append({"tool": tool, "calls": counts[tool], "line": first_line[tool]})

report = {
    "title": "Tool calls",
    "columns": [
        {"key": "tool", "label": "Tool"},
        {"key": "calls", "label": "Calls"},
        {"key": "line", "label": "First line"},
    ],
    "rows": rows,
    "message": str(len(rows)) + " different tool(s) found",
}
print(json.dumps(report))
