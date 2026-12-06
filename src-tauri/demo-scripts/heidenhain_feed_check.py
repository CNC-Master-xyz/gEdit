#!/usr/bin/env python3
# /// gedit
# name = "Heidenhain: feed check"
# description = "Lists every block whose F value is above a maximum feed you choose."
# profiles = ["heidenhain-klartext"]
# input = "document"
# output = "report"
#
# [[params]]
# id = "max_feed"
# label = "Maximum feed (mm/min)"
# type = "number"
# default = 1000
# min = 1
# help = "Every F above this value is reported."
# ///
"""HEIDENHAIN FEED CHECK - a demo script for gEdit.

What it does
    Asks for a maximum feed, then lists every block with an F value above it
    (L X+60 R0 F800, TOOL CALL 1 Z S3000 F800 ...). Each finding has its line
    number: click it to jump there.

Things to try
    1. Change the default maximum feed in the header (default = 1000).
    2. Change "warning" to "error" to see how the finding looks.
    3. Also report feeds BELOW a minimum: add a second parameter in the header
       and a second "if" in the loop.

Good enough for a demo, not complete
    Only a plain number after F counts. These are skipped on purpose, because
    they are not a number the script can compare: FMAX (rapid traverse),
    F AUTO (the feed of the tool table), and FQ... / F Q... (a feed taken
    from a Q parameter). The feeds inside cycles (Q206=150) are not checked
    either. Everything after ; and lines starting with * are comments.
"""

import json
import os
import re
import sys

# --- 1. Read what gEdit gives us -------------------------------------------
program_text = sys.stdin.read()
lines = program_text.split("\n")

context = {}
context_path = os.environ.get("GEDIT_CONTEXT")
if context_path:
    with open(context_path, encoding="utf-8") as context_file:
        context = json.load(context_file)

# The form value. "max_feed" is the id from the header. If it is missing
# (an empty field), use 1000.
params = context.get("params", {})
max_feed = params.get("max_feed", 1000)

# --- 2. Go through the program line by line --------------------------------
# The letter F directly followed by a number (F250, F0.5). Because a digit
# must follow, FMAX, "F AUTO", FQ and "F Q" do not match: that is how they
# are skipped. (?<![A-Z]) means "not directly after another letter".
feed_word = re.compile(r"(?<![A-Z])F(\d+\.?\d*)")

findings = []
line_number = 0
for line in lines:
    line_number = line_number + 1

    # Throw away the comment: everything from ; to the end of the line.
    block = line.split(";")[0].strip()
    # Throw away the block number at the start.
    block = re.sub(r"^\d+\s+", "", block)
    # A line that starts with * is a comment too.
    if block.startswith("*"):
        continue

    for text in feed_word.findall(block.upper()):
        feed = float(text)
        if feed > max_feed:
            findings.append({
                "line": line_number,
                "severity": "warning",
                "message": "F" + text + " is above the maximum of " + str(max_feed),
            })

# --- 3. Print the result as a report ---------------------------------------
report = {
    "title": "Feed check",
    "columns": [],
    "rows": [],
    "message": str(len(findings)) + " feed(s) above " + str(max_feed),
    "findings": findings,
}
print(json.dumps(report))
