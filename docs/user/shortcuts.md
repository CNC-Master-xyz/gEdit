# Keyboard

**Cmd** is written below for macOS and **Ctrl** for Windows and Linux; where the table
says `Cmd/Ctrl`, use the one for your machine. Plain `Ctrl` means the Control key on every
platform, macOS included.

The same list, with the keys as they are on the machine you are sitting at, is in the
program: **View ▸ Keyboard Shortcuts**. That dialog is generated from the commands
themselves, so for every key gEdit assigns — everything on this page except the Editing
table and Quick outline — it is right, and this page is stale if the two ever disagree.
The editing keys come with the editor component: the dialog lists those commands without
a key, and the keys work all the same. The commands that have no key at all are hidden at
first, so the list is the keys; tick **Show commands without a key** to see them too. A line
under the search box says how many are hidden (*N commands without a key are hidden.*), so a
search that finds nothing is not mistaken for a command that does not exist.

The dialog shows the keys in force, so a key you changed
([Your own keys](#your-own-keys)) appears there, marked *changed*. The tables below list the
built-in keys.

**F1** opens the command palette, which finds any command by name — including the many
that have no shortcut at all.

On a Mac laptop the F-keys may need the `fn` key, depending on your keyboard settings.

## In brief

- `F1` is the command palette. It finds every command by name, also the many that have no key.
- **View ▸ Keyboard Shortcuts** lists the keys as they are on your machine. It is generated from the commands, so it wins over this page if the two differ.
- The keys you will use most: `Ctrl+G` go to a line or block, `F7` next tool change, `Cmd/Ctrl+Shift+F` find all, `F9` run a command or script, `Cmd/Ctrl+Alt+C` compare.
- `Cmd` is for macOS, `Ctrl` for Windows and Linux. Plain `Ctrl` means the Control key on every platform.
- Any command can have a key of your own: [Your own keys](#your-own-keys).

| On this page | |
|---|---|
| [Files](#files), [Tabs and panels](#tabs-and-panels) | Open, save, print, switch tabs and panels |
| [Moving around the program](#moving-around-the-program), [Editing](#editing), [Search](#search) | Go to, bookmarks, the editor's own keys, find |
| [NC](#nc), [Channels](#channels), [Scripts](#scripts), [Templates](#templates) | Keys of the NC tab, wait codes, running scripts, templates |
| [Typing, profiles and machines](#typing-profiles-and-machines), [Compare, settings, help](#compare-settings-help) | The rest |
| [Your own keys](#your-own-keys) | Change or add a key |

## Files

| Keys | |
|---|---|
| `Cmd/Ctrl+N` | New |
| `Cmd/Ctrl+O` | Open… |
| `Cmd/Ctrl+S` | Save |
| `Cmd/Ctrl+Shift+S` | Save As… |
| `Cmd/Ctrl+Alt+S` | Save All |
| `Cmd/Ctrl+W` | Close the tab |
| `Cmd/Ctrl+Shift+W` | Close the window |
| `Cmd/Ctrl+P` | Print… — opens the print form (what to print, colours, line numbers, font size) |

**Reload** (read the file again from disk) is on the File tab and in the palette; it has no key.

Close All, Open Recent…, Clear Recent Files, Lock Against Editing, Show Recovered Work,
Manage Machines…, Open Machines File and the four status-bar pickers (dialect, machine,
encoding, line ending) have no shortcut. All of them are in the palette; Open Recent and
Clear Recent Files are also in the File tab's Recent list, and the pickers are in the
status bar. Lock Against Editing has no key on purpose: an accidental one would look like
a broken keyboard.

`Cmd/Ctrl+P` prints the program: **Print** is on the File tab (group *Print*) and in the palette.
It opens a form first, see [Print and Export as HTML](editing.md#print-and-export-as-html).
In a form, a dialog or a text field the key does nothing, so gEdit's own window is never printed.
**Export as HTML**, **Insert File** and **Append File** have no key.

## Tabs and panels

| Keys | |
|---|---|
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Next / previous tab |
| `Cmd/Ctrl+Alt+O` | Switch tab… (pick from a list) |
| `Cmd/Ctrl+Alt+A` | Code Inspector — show or hide the [inspector](inspector.md) on the left |
| `F1` | Command palette |
| `F6` / `Shift+F6` | Focus the next / previous pane — with a split editor or the channel view open (wraps around; the active pane has the accent border) |

On Windows and Linux, `Ctrl+Alt+A` is `AltGr+A` on some keyboard layouts (a Polish layout types
`ą` with it). If the key types a letter on your keyboard, use the **Code Inspector** button on the
View tab (*Panels*) or the palette; they do the same.

**Insert Panel**, the **Backplot** commands and **Dark Mode** have no key; see [The Insert panel](templates.md#the-insert-panel), [The Backplot tab](backplot.md#the-backplot-tab) and [The window](README.md#the-window).

**Split Editor**, **Split Editor Down** and **Close Split** (View tab, *Editor*) have no key; see [Two panes](README.md#two-panes-split-editor). **Channels Side by Side** has none either (NC tab, *Channels*).

The side panel, the bottom panel, the Script Output panel, the display switches and the zoom
are on the View tab, without shortcuts. So are **Motion Colors** (View tab, *Lines*) and
**Edit Value at Cursor…** (palette: *Inspector: Edit Value at Cursor…*), which changes the number
under the cursor; see [Understanding a block](inspector.md).

## Moving around the program

| Keys | |
|---|---|
| `Ctrl+G` | Go to line or block — type `120` for the line, `N120` for the block |
| `F7` / `Shift+F7` | Next / previous tool change |
| `Cmd/Ctrl+F7` | Select the lines of a tool: the segment the cursor is in, or the tool you pick — see [Tool segments](transformations.md#tool-segments) |
| `Cmd/Ctrl+F2` | Set or clear a bookmark |
| `F2` / `Shift+F2` | Next / previous bookmark |
| `Cmd/Ctrl+Shift+O` | Quick outline — jump to a tool call or section |

`Ctrl+G` is the Control key even on a Mac: `Cmd+G` is "find next" there, and `Ctrl+G` is
the editor component's own key for going to a line, which gEdit takes over so that it
finds a block number too. Clear Bookmarks, **Name Bookmark**, **Bookmark All Matches**, **Bookmark Panel**, **Select Block Range** and **Delete Block Range** have no shortcut; see [Editing comfort](editing.md).

**Two editor defaults were taken over:** `F2` and `Cmd/Ctrl+F2` are bookmark keys here,
not *Rename Symbol* and *Change All Occurrences*. Selecting every occurrence of a word is
still `Cmd/Ctrl+Shift+L`.

## Editing

These come from the editor component and are the ones you already know:

| Keys | |
|---|---|
| `Cmd/Ctrl+Z` | Undo — one press undoes a whole transformation or script run |
| `Cmd+Shift+Z` (macOS), `Ctrl+Y` (Windows, Linux) | Redo |
| `Cmd/Ctrl+F` | Find |
| `F3` / `Shift+F3`, or `Cmd+G` / `Cmd+Shift+G` on macOS | Find next / previous |
| `Ctrl+H` (Windows, Linux), `Cmd+Alt+F` (macOS) | Replace |
| `Cmd/Ctrl+A` | Select all |
| `Cmd/Ctrl+Shift+L` | Select every occurrence of the selection |
| `Cmd/Ctrl+/` | Comment or uncomment the line, in the dialect's own comment syntax |
| `Alt+Up` / `Alt+Down` | Move the line up or down |
| `Shift+Alt+Down` (`Ctrl+Shift+Alt+Down` on Linux) | Duplicate the line |
| `Cmd/Ctrl+Shift+K` | Delete the line |

Upper case, lower case, folding and the zoom are buttons on the Edit and View tabs.

## Search

| Keys | |
|---|---|
| `Cmd/Ctrl+Shift+F` | Find All… — every hit of an address, a value or some text, in a list in the Results panel |

**Replace All…** and **Find Whole Address…** have no shortcut; they are on the Edit tab (*Search*)
and in the palette. See [Searching](README.md#searching). `Cmd/Ctrl+F` and the replace keys in
the Editing table are the editor's own find box, which takes a [regular expression](regex.md)
too.

## NC

Only two kinds of command on the NC tab have a key: **Select Tool Segment**, `Cmd/Ctrl+F7`,
listed under [Moving around the program](#moving-around-the-program), and the sync-point
commands of the *Channels* group, listed under [Channels](#channels). Renumbering, the
cleanups and Insert and Remove Block Skip are deliberate, one-at-a-time operations and are
reached from the ribbon or from `F1`. See [transformations.md](transformations.md).

## Channels

For a program of a machine with [channels](channels.md). On any other program these do
nothing and say so.

| Keys | |
|---|---|
| `Alt+F7` | Next sync point: the next wait code of the channel the cursor is in, wrapping around |
| `Shift+Alt+F7` | Previous sync point |
| `Cmd/Ctrl+Alt+P` | Go to the matching mark: from a wait code to the wait that answers it in the other channel, in the other tab when each channel has its own file |

On a Mac, `Cmd+Alt+P` is the editor's own *Preserve Case* key in the find box; gEdit takes it
over there, and the button in the find box still works. On Windows and Linux *Preserve Case*
stays on `Alt+P` and `Ctrl+Alt+P` is only ever Go to the matching mark.

Some Linux desktops (KDE and Xfce, for one) use `Alt+F7` to move a window and take the key
before gEdit sees it. If that is your desktop, use the ribbon (NC tab, **Channels**) or the
palette (`F1`, then *Next Sync Point*); they do the same.

**Check Wait Codes**, **Channels Side by Side**, **Split into Channel Documents**, **Merge Channels Back**, **Channel…** and **Assign to
Channel…** have no key; they are on the ribbon (NC and Tools tabs) and in the palette.

## Scripts

| Keys | |
|---|---|
| `F9` | Pick a command or script and run it |
| `Cmd/Ctrl+F9` | Run the last command or script again, straight away, with the values you used last time — it does not open the parameter form |

**Run Script**, **Stop**, **New Script**, **Edit Script**, **Rescan**, **Add Folder** and
**Add Demo Scripts** are on the Scripts tab and in the palette, with your own scripts; the
built-in commands, **Program checks**, **Extents** and **Address arithmetic** included, are
buttons on the Tools tab and are in the palette. **Copy to My Scripts** is in the palette only,
and copies the script of a package; **Edit Script** on a script of a package offers the same
copy (*Copy and edit*). A built-in command has no script file, so **Edit Script** and **Copy to
My Scripts** on one only say so. See [scripts.md](scripts.md).

## Templates

None of these has a key, on purpose. They are in the Insert panel, on the Insert tab and in the
palette (`F1`); see [Writing with templates](templates.md).

- **Insert Template…** (palette only) lists the templates of the program, favourites first, and
  inserts the one you pick. Each template also has a command of its own, *Insert: <template name>*.
- In completion, `Tab` accepts a template on a line with nothing before the word (`Enter`
  goes to a new line there, as it does for the codes).

## Typing, profiles and machines

None of these has a key; they are on the ribbon or in the palette (`F1`).

- **Upper-Case Typing** (Edit tab, *Typing*) switches [upper case while you type](README.md#typing-forced-upper-case-and-no-accidental-joins)
  off or on for the session.
- **Auto Space** and **Automatic Block Number** (Edit tab, *Typing*) switch the two typing helps of
  [Editing comfort](editing.md) on or off for the session. The automatic number acts on a plain `Enter`
  at the end of a numbered block.
- `Backspace` in column 1 and `Delete` at the end of a line refuse to join two blocks of text
  (the switch above does not change that); select the line break to delete it.
- **Manage Profiles…**, **New Profile From…**, **Open**, **Import** and **Export Profile
  File…** and **Reload Profiles** are in the palette; **Test Profile on Document** is also on
  the Tools tab (*Profiles*). All are described in
  [Your own profiles and code files](profiles.md#the-profiles-page).
- **Import Machines…** and **Export Machines…** are described under
  [Moving machines to another computer](machines.md#moving-machines-to-another-computer).

## Compare, settings, help

| Keys | |
|---|---|
| `Cmd/Ctrl+Alt+C` | Compare with… |
| `Cmd/Ctrl+Alt+Right` | Copy Change to Current Document — while a comparison is open: the other side's version of the difference goes into your document |
| `Cmd/Ctrl+Alt+Left` | Copy Change to Original — while a comparison is open: your version goes into the other side |
| `Cmd/Ctrl+,` | Settings |

Next and previous difference (the arrow buttons), the inline view, the **Raw** and **Review**
buttons (the command is called Review Mode), the **Aligned** button (the command is called Aligned View), the copy buttons ← and → and **Word →** / **← Word** (Copy Word to Current Document, Copy Word to Original), Export Differences… and closing
a comparison are buttons in the comparison itself; **Compare Two Files…** is on the Tools tab. None of them has a key,
and all are in the palette. See [Comparing two programs](README.md#comparing-two-programs).
On Windows and Linux some graphics drivers and desktops take `Ctrl+Alt+Arrow` for
themselves (they rotate the screen, or switch the workspace); if the copy keys do nothing,
that is the reason, and the buttons in the comparison do the same. `About gEdit` and this shortcut list are on the View tab.

## Your own keys

Every command can have a key of your own. Open **Settings ▸ Keyboard** (`Cmd/Ctrl+,`), or
press **Change keys…** in the shortcut list. The page lists every command, scripts included,
with its key now and, when you changed it, the built-in key. A search box finds a command by
name, group or key.

- **Set a key.** Press **Press a key** on the command's row, then press the key. `Esc`
  cancels. The key is saved at once; there is no Save button on this page.
- **Remove a key.** **Remove key** leaves the command with no key.
- **Go back.** **Reset** on a row puts the built-in key back; **Reset all** removes every key
  you set (it asks first).
- **Changed** marks a key you set. **Not available** marks a command that does not exist
  right now, for example a script that was deleted or a [package](scripts.md#script-packages)
  that is switched off. Its key stays in your file and comes back with the command.

**Which keys you may use.** A key needs `Ctrl`, `Cmd` or `Alt`, or it is a function key
(`F1`…`F12`). A bare letter, `Shift+K`, `Enter`, `Tab` or an arrow would take typing away, so
they are refused with the reason. The keys of the clipboard (copy, cut, paste), undo and redo,
Select All and the system's own keys (`Cmd+Q`, `Cmd+H`, `Cmd+M`, `Cmd+Space` on a Mac,
`Alt+F4` on Windows and Linux) are not offered. A key that may type a character on some
keyboards is allowed and carries a notice: `Ctrl+Alt` with a letter, because on Swiss German
and several other layouts that pair is the AltGr key; and `Option` with a letter on a Mac. If
you press a key while AltGr is held, the page refuses it and says why. There are no key
sequences, only one key press.

**When two commands want one key.** Your key wins over a built-in key; the command that loses
its key shows *Lost its key to …* and none. Two keys of your own on the same key give it to
neither until you change one. Everything that clashes is listed under *Keys used twice*, for
Mac and for Windows and Linux both, and nothing is decided silently. Saving still works while
a clash is open.

**Mac and the others.** Keys are kept separately for a Mac and for Windows and Linux, and the
page changes the system you are on; the keys of the other system stay as they are. Editor
commands that belong to the editor itself (clipboard, multiple cursors, the editor's own find)
are not listed and cannot be moved.

### The file

The keys are in `keybindings.json` in your configuration folder ([Where things
are](README.md#where-things-are)). The page writes it for you; you can also edit it as a
document:

```json
{
  "$version": 1,
  "bindings": {
    "file.save": "Mod+Shift+S",
    "view.splitEditor": { "mac": "Mod+Alt+D", "other": "Ctrl+Alt+D" },
    "view.splitEditorDown": null
  }
}
```

Each command name has one of three values: a key written as text, which is used on both
systems (`Mod` means `Cmd` on a Mac and `Ctrl` elsewhere); `null`, which removes the command's
key on both; or a pair `{ "mac": …, "other": … }` where a missing member keeps the built-in key
on that system and `null` removes it there. A script's command is `script.run:` followed by the
script's name. A wrong entry costs that entry (or that one member), never the file; the page
counts the entries it ignored. Such an entry stays in the file until you change that command.
A file written by a newer gEdit is shown but never changed.

Your keys are part of the [configuration you can export and import](configuration.md).

