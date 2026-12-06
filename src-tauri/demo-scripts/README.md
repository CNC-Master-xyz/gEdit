# gEdit demo scripts

These are small example scripts for Fanuc and Heidenhain programs. They are here to
learn from: open one in any text editor and read it, the comments at the top say what it
does and what you can try changing.

| File | What it does |
|---|---|
| `fanuc_tool_count.py` | Table of the tools (T words) of a Fanuc program |
| `fanuc_feed_check.py` | Lists lines whose F is above a maximum you enter |
| `fanuc_add_header_comment.py` | Inserts a comment with your text and the date after the program number (changes the program) |
| `heidenhain_tool_count.py` | Table of the TOOL CALLs of a Klartext program |
| `heidenhain_feed_check.py` | Lists blocks whose F is above a maximum you enter |
| `heidenhain_summary.py` | Short summary of a Klartext program in a new document |

## Run one

Open a program, go to the **Scripts** tab and choose a script, or press **F9**. A script
is only offered on programs of its own kind: the Fanuc ones on Fanuc programs, the
Heidenhain ones on Klartext programs. Some ask a question first (the maximum feed, your
text). The result appears in the Results panel (click a line there to jump to it), or
replaces the program text, or opens in a new document. Undo works as usual.

## Make your own

1. Copy one of the files and give the copy a new name, ending in `.py`.
2. Change it. The header lines at the top (between `# /// gedit` and `# ///`) tell gEdit
   the script's name, a tooltip, which programs it is for (`profiles`), what it receives
   (`input`) and what its result is (`output`: `report`, `replace`, `new-document` or
   `panel` for plain text). Lines starting with `[[params]]` add a question that is
   asked before the run.
3. Press **Rescan** in the Scripts tab. Your script is now in the list.

## How a script works

gEdit gives the program to the script as text on its standard input, and shows whatever
the script prints. In Python that is `sys.stdin.read()` and `print(...)`. Nothing else is
needed, and these scripts use nothing but what comes with Python.

These files are yours: change them, copy them or delete them whenever you like.
