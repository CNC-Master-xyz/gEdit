#!/usr/bin/env python3
# /// gedit
# name = "Fanuc: add header comment"
# description = "Inserts a comment with your text and today's date after the program number."
# profiles = ["fanuc-gcode", "fanuc-lathe"]
# input = "document"
# output = "replace"
#
# [[params]]
# id = "who"
# label = "Text for the comment"
# type = "text"
# default = "PROGRAMMED BY ME"
# help = "For example your name. It is written in capitals."
# ///
"""FANUC ADD HEADER COMMENT - a demo script for gEdit.

This is the demo for a script that CHANGES the program: output = "replace"
means that whatever the script prints becomes the new program text.

What it does
    Finds the program number line (O1234, after a % line if there is one) and
    inserts a new line below it, for example:  (PROGRAMMED BY ME 2026-03-14)
    Every other line stays exactly as it was.

Things to try
    1. Change the date format: "%d.%m.%Y" gives 14.03.2026.
    2. Put the comment BEFORE the program number instead of after it.
    3. Insert two lines: one with the text, one with the date.

Good enough for a demo, not complete
    The program number is the first line that starts with O and a digit. A
    program with no O line gets no comment (the text is printed unchanged).
    Brackets in your text would break the comment, so they are removed.
"""

import datetime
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

params = context.get("params", {})
who = params.get("who", "")

# --- 2. Build the comment line ---------------------------------------------
today = datetime.date.today().strftime("%Y-%m-%d")
who = who.replace("(", "").replace(")", "").upper().strip()
comment = "(" + (who + " " + today).strip() + ")"

# --- 3. Go through the program line by line --------------------------------
# Copy every line to new_lines; after the first O line, add the comment.
new_lines = []
done = False
for line in lines:
    new_lines.append(line)
    # "O" followed by a digit at the start of a line: the program number.
    if not done and re.match(r"\s*O\d", line):
        new_lines.append(comment)
        done = True

# --- 4. Print the new program ----------------------------------------------
# sys.stdout.write (not print) so no extra empty line is added at the end.
sys.stdout.write("\n".join(new_lines))
