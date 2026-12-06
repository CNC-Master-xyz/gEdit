#!/usr/bin/env python3
# /// gedit
# name = "Fanuc: feed check"
# description = "Lists every line whose F value is above a maximum feed you choose."
# profiles = ["fanuc-gcode", "fanuc-lathe"]
# input = "document"
# output = "report"
#
# [[params]]
# id = "max_feed"
# label = "Maximum feed"
# type = "number"
# default = 1000
# min = 1
# help = "Every F above this value is reported."
# ///
"""FANUC FEED CHECK - a demo script for gEdit.

What it does
    Asks for a maximum feed, then lists every line with an F value above it.
    Each finding has its line number: click it to jump there.

Things to try
    1. Change the default maximum feed in the header (default = 1000).
    2. Change "warning" to "error" to see how the finding looks.
    3. Also report feeds BELOW a minimum: add a second parameter in the header
       and a second "if" in the loop.

Good enough for a demo, not complete
    Text in ( ) is ignored. The script does not know whether F is mm/min or
    mm/rev (G94 / G95), it only compares numbers. F in a thread cycle is a
    pitch, not a feed, and F#100 (a variable) is not a number, so it is skipped.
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
# F followed by a number such as 400 or 1500. or 0.25 or .25
feed_word = re.compile(r"(?<![A-Z])F(\d*\.?\d+|\d+\.)")

findings = []
line_number = 0
for line in lines:
    line_number = line_number + 1

    # Throw away comments: everything between ( and ).
    block = re.sub(r"\([^)]*\)", "", line).upper()

    for text in feed_word.findall(block):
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
