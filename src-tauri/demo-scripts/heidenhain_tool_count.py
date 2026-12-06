#!/usr/bin/env python3
# /// gedit
# name = "Heidenhain: tool count"
# description = "Lists every TOOL CALL of the program, how often it is called and where it first appears."
# profiles = ["heidenhain-klartext"]
# input = "document"
# output = "report"
# ///
"""HEIDENHAIN TOOL COUNT - a demo script for gEdit.

What it does
    Looks at every block for TOOL CALL and shows a table in the Results panel:
    the tool, how many times it is called, and the line where it is called
    first. Click a row to jump to that line. A tool called by name
    (TOOL CALL "MILL_D10" Z S5000) is listed under its name.

Things to try
    1. Change the table title ("Tool calls") in the last lines.
    2. Add a column, for example the line of the LAST call.
    3. Also count TOOL DEF: change "TOOL CALL" to "TOOL DEF" and see what happens.

Good enough for a demo, not complete
    Everything after ; is ignored, and so are lines that start with * (both are
    comments in Klartext). The simple cut at ; would go wrong if a semicolon
    stood inside a quoted text. A tool called through a string parameter
    (TOOL CALL QS1) is listed under "QS1", not under the name it holds.
"""

import json
import os
import re
import sys

# --- 1. Read what gEdit gives us -------------------------------------------
program_text = sys.stdin.read()            # the program, one string
lines = program_text.split("\n")           # now a list: one entry per line

# The context file holds the parameter values. This script has no parameters,
# but this is how you would read them (see heidenhain_feed_check.py).
context = {}
context_path = os.environ.get("GEDIT_CONTEXT")
if context_path:
    with open(context_path, encoding="utf-8") as context_file:
        context = json.load(context_file)

# --- 2. Go through the program line by line --------------------------------
# A "regular expression" describes text to find. This one means: the words
# TOOL CALL, then the tool: either a text in quotes or one word (5, 12.1, QS1).
tool_call = re.compile(r'TOOL CALL\s+("[^"]*"|\S+)')

counts = {}        # tool -> how many times it is called
first_line = {}    # tool -> line number of the first call

line_number = 0
for line in lines:
    line_number = line_number + 1          # gEdit counts lines from 1

    # Throw away the comment: everything from ; to the end of the line.
    block = line.split(";")[0].strip()
    # Throw away the block number at the start ("5 TOOL CALL ..." -> "TOOL CALL ...").
    block = re.sub(r"^\d+\s+", "", block)
    # A line that starts with * is a comment too.
    if block.startswith("*"):
        continue

    found = tool_call.match(block.upper())
    if found:
        tool = found.group(1)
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
