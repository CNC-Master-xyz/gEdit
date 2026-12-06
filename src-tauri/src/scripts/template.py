#!/usr/bin/env python3
# /// gedit
# name = "{{name}}"
# description = "What this script does, shown as the tooltip."
#
# # Which profiles offer it. Remove the line to offer it for every profile.
# # profiles = ["fanuc-gcode", "heidenhain-klartext"]
#
# # Where stdin comes from: document | selection | selection-or-document | none
# input = "selection-or-document"
#
# # What stdout means: panel | replace | new-document | report
# #   panel        anything; shown as raw output
# #   replace      the new text for the input range, applied as one undo step
# #   new-document the text for a new untitled tab
# #   report       a JSON report for the results panel
# output = "panel"
#
# # Seconds. Remove the line to use the timeout from the settings.
# # timeout = 60
#
# # A form is shown before the script runs, and the values arrive in
# # context["params"]. Types: number, integer, text, bool, choice, file,
# # folder, address-list.
# # [[params]]
# # id = "percent"
# # label = "Percentage"
# # type = "number"
# # default = 100
# # min = 1
# # max = 500
# ///
"""A gEdit script.

What this template does
    Counts the lines of the text it gets and prints the count and the number of
    form values. With output = "panel" the printed text appears in the Script
    Output panel. Replace section 2 with your own work.

How a script works
    gEdit gives the script the text on its standard input, as UTF-8 with LF line
    endings (the document keeps its own encoding and line ending when it is
    saved). Whatever the script prints becomes its result. Everything else is in
    a JSON file whose path is in the environment variable GEDIT_CONTEXT: the
    form values ("params"), the lines the text covers ("input"), the dialect
    ("profile"), what each code means ("codes") and the machine ("machine").
    Nothing is imported from gEdit and nothing has to be installed: this script
    uses only what comes with Python, and it has to run on Python 3.9 as well
    as on the newest release.

Five rules for a script that changes the program
    1. Counting and listing is safe: a wrong pattern gives a wrong list. Changing
       numbers is not. For that, the built-in commands (Scale feed rates, Address
       arithmetic, Translate ...) know comments, strings, variables and the modal
       state; a script of your own does not.
    2. A pattern over a raw line does not know what a comment is. Cut the
       comments away before you look, and keep every other character as it is.
    3. A selection is a fragment of a modal language: a G95 far above it still
       decides what every F in it means. context["input"]["precedingLines"] has
       the lines above the selection when they are not too many.
    4. Never write a value back through a float: 10. is not 10 on every control.
       Change only the characters of the number and keep its decimals.
    5. When you are not sure, leave the value alone and say so. Test on a copy.
"""

import json
import os
import sys

# --- 1. Read what gEdit gives us -------------------------------------------
program_text = sys.stdin.read()            # the text, one string
lines = program_text.split("\n")           # now a list: one entry per line

context = {}
context_path = os.environ.get("GEDIT_CONTEXT")
if context_path:                           # not set when run by hand
    with open(context_path, encoding="utf-8") as context_file:
        context = json.load(context_file)

# The values of the form (see [[params]] in the header). A number field that was
# left empty is not in the list at all, so ask with .get().
params = context.get("params", {})

# gEdit counts lines from 1. On a selection the first line of the text is not
# line 1 of the program: the context says which line it is.
first_line = context.get("input", {}).get("startLine", 1)

# --- 2. Your work goes here -------------------------------------------------
line_number = first_line
for line in lines:
    # Look at `line` here. This template does nothing with it.
    line_number = line_number + 1

# --- 3. Print the result ----------------------------------------------------
print(str(len(lines)) + " line(s), " + str(len(params)) + " parameter(s)")
print("The first line is line " + str(first_line) + " of the program.")
