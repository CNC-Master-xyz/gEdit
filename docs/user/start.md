# Quick start

A first session with gEdit, in ten short steps. Each step says what to click or press, what you
see, and where the detail is. Nothing here changes a program until you save it.

## In brief

- Open a program with `Cmd/Ctrl+O`. gEdit finds the dialect and the encoding for itself and shows them in the status bar.
- The Program Map on the left, `Ctrl+G` and `F7` take you around the program. **Find All…** finds every use of an address.
- The **NC** tab renumbers and cleans up. The **Tools** tab has the built-in commands, such as the tool list. The **Backplot** tab draws the path.
- Before a save, gEdit copies the old file aside. Unsaved text is kept every half minute. `F1` finds any command.

## 1. Install and start

Download the installer for your system from the [GitHub Releases page](https://github.com/CNC-Master-xyz/gEdit/releases) and install it. The installers are not signed, so macOS and Windows ask you to confirm once: see [Download and install](../../README.md#download-and-install). Python is not needed.

## 2. Open a program

Press `Cmd/Ctrl+O`, or drop the file on the window. It opens in a tab. Several files can be open at once. [Files](README.md#files)

## 3. Look at the window

Across the top is the **ribbon** with eight tabs: **File**, **Edit**, **Insert**, **NC**, **Backplot**, **Tools**, **Scripts**, **View**. On the left is the **Program Map**: the program name, the tool calls, the comments and the program end. A click on an entry jumps to it. In the status bar at the bottom you read the file, the **dialect**, the **machine**, the encoding, the line ending and the cursor position. Click the dialect to change it. [The window](README.md#the-window), [Dialects](dialects.md)

If the dialect shows a question mark, gEdit is guessing. Click it and choose the control. Tell gEdit once which machine a program is for, if you want it to compute values that depend on the control: [Machines](machines.md).

## 4. Go to a line or a block

Press `Ctrl+G` and type `120` for line 120, or `N120` for block N120. `F7` and `Shift+F7` jump to the next and the previous tool change. [Finding your way around a program](README.md#finding-your-way-around-a-program)

## 5. Find a word

Press `Cmd/Ctrl+Shift+F` or choose **Find All…** on the Edit tab. Tick *Whole address* and type `T17` or `S>12000`. Every hit is listed in the Results panel at the bottom. A click on a row jumps to the line. Comments are skipped unless you tick *Also in comments*, and `G1` finds `G01`. [Searching](README.md#searching)

## 6. Renumber

On the **NC** tab choose **Renumber Blocks…**. The dialog offers the start and the step. Press OK. The new numbers are written, the jumps that point at a block are rewritten with them, and the Results panel lists every line gEdit left alone and why. **Undo** takes the whole run back in one step. [Transformations](transformations.md)

## 7. Run a built-in command

On the **Tools** tab, in the **Built-in Commands** group, click **Tool list**. The Results panel shows one row for each tool: its comment, the line of its first call, how many times it is called and the feed and speed range. A click on a row jumps to the call. The other built-in commands (program checks, extents, scaling feeds and speeds) are in the same group and work the same way. They need no Python. [Scripts](scripts.md#the-built-in-commands)

## 8. See the tool path

On the **Backplot** tab click **Backplot**. A panel on the right draws the programmed path as lines: 2D for a lathe program, 3D for a milling program. A click on a line selects its block in the editor. What gEdit cannot place is listed under **Not drawn**. This is not a simulation. [Backplot](backplot.md)

## 9. Compare with the version on disk

Press `Cmd/Ctrl+Alt+C` and choose the version on disk, another tab or any file. The two programs open over the editor, side by side or inline. **Review** leaves out what only looks different after a new post run, such as block numbers and number formatting. **Aligned** lines the two programs up block by block. [Comparing two programs](README.md#comparing-two-programs)

## 10. Save, and how your work is kept

Press `Cmd/Ctrl+S`. gEdit writes the file byte for byte, changing only what you changed. Just before it writes over a file, it copies the old version aside into its own data folder, by default the last five versions. Unsaved text is also written aside every half minute, and your tabs come back when you start again after a crash. [Never losing work](README.md#never-losing-work)

## Where help is

- `F1` opens the command palette. It lists every command by name.
- **View ▸ Keyboard Shortcuts** lists the keys. [Shortcuts](shortcuts.md)
- Rest the pointer on a code and gEdit explains it. [Code help](README.md#code-help)
- The guide: [the user guide](README.md) has a page index and a short summary at the top of every page.

Your control's manual is the authority, not this editor.
