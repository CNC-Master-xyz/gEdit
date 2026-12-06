#!/usr/bin/env python3
# /// gedit
# name = "Heidenhain: summary"
# description = "Writes a short summary of the program (name, blocks, tools, cycles, highest feed) to a new document."
# profiles = ["heidenhain-klartext"]
# input = "document"
# output = "new-document"
# ///
"""HEIDENHAIN SUMMARY - a demo script for gEdit.

This is the demo for a script that makes a NEW DOCUMENT: output =
"new-document" means that whatever the script prints opens in a new tab and
your program stays untouched.

What it does
    Counts a few things in the program and prints them as plain text:
    program name, number of blocks, TOOL CALLs, CYCL DEF, CYCL CALL and the
    highest feed.

Things to try
    1. Add a line for the number of M30 or M99 blocks.
    2. Count "LBL" blocks (labels) the same way CYCL DEF is counted.
    3. Change the wording of the lines at the bottom.

Good enough for a demo, not complete
    A "block" here is a line that starts with a block number; the extra lines
    of a cycle (the ones ending with ~) belong to the block above and are not
    counted. Everything after ; and lines starting with * are comments.
    The highest feed looks at plain F numbers only (not FMAX, F AUTO or FQ).
"""

import json
import os
import re
import sys

# --- 1. Read what gEdit gives us -------------------------------------------
program_text = sys.stdin.read()
lines = program_text.split("\n")

# This script has no parameters; the context is read the same way as in the
# other demos so that you can add a parameter later.
context = {}
context_path = os.environ.get("GEDIT_CONTEXT")
if context_path:
    with open(context_path, encoding="utf-8") as context_file:
        context = json.load(context_file)

# --- 2. Go through the program line by line --------------------------------
feed_word = re.compile(r"(?<![A-Z])F(\d+\.?\d*)")

program_name = "(not found)"
block_count = 0
tool_calls = 0
cycl_def = 0
cycl_call = 0
highest_feed = 0.0

for line in lines:
    # Throw away the comment: everything from ; to the end of the line.
    block = line.split(";")[0].strip()

    # A line that starts with a number is a block. Count it, then throw the
    # number away so that the rest starts with the real command.
    if re.match(r"^\d+(\s|$)", block):
        block_count = block_count + 1
    block = re.sub(r"^\d+\s+", "", block).upper()

    # A line that starts with * is a comment too.
    if block.startswith("*"):
        continue

    if block.startswith("BEGIN PGM"):
        # BEGIN PGM NAME MM  ->  the second word after BEGIN is the name
        words = block.split()
        if len(words) > 2:
            program_name = words[2]
    if block.startswith("TOOL CALL"):
        tool_calls = tool_calls + 1
    if block.startswith("CYCL DEF"):
        cycl_def = cycl_def + 1
    if block.startswith("CYCL CALL"):
        cycl_call = cycl_call + 1

    for text in feed_word.findall(block):
        if float(text) > highest_feed:
            highest_feed = float(text)

# --- 3. Print the summary ---------------------------------------------------
if highest_feed == 0:
    feed_text = "(none)"
else:
    feed_text = "F" + str(highest_feed).rstrip("0").rstrip(".")

print("Program:      " + program_name)
print("Blocks:       " + str(block_count))
print("Tool calls:   " + str(tool_calls))
print("CYCL DEF:     " + str(cycl_def))
print("CYCL CALL:    " + str(cycl_call))
print("Highest feed: " + feed_text)
