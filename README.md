# gEdit

A desktop editor for CNC programs, for the people who run the machines. It is the tool you open
after the post-processor has run: read the program, find your way around it, check it, clean it
up, renumber it, compare it with the last version, and save it without changing a byte you did
not ask to change. It works offline, and it reads Fanuc, Heidenhain Klartext and DIN/ISO, Okuma
OSP, Sinumerik 840D and Fagor CNC 8065/8070 programs.

![The gEdit main window](docs/screenshots/main-window.png)

*The gEdit window: the ribbon with its eight tabs, the tab bar, the Program Map on the left, the
editor and the status bar with the dialect and the machine.*

## Download and install

Installers for macOS, Windows and Linux are on the
[GitHub Releases page](https://github.com/CNC-Master-xyz/gEdit/releases): a `.dmg` for macOS
(Apple Silicon and Intel), an `.msi` and a setup `.exe` for Windows, and a `.deb`, an `.rpm`
and an `.AppImage` for Linux, with a `SHA256SUMS` file to check them against.

**The installers are not signed.** Each system asks you to confirm once:

- **macOS:** drag gEdit to Applications and try to open it. Then open **System Settings >
  Privacy & Security**, scroll to the message about gEdit, click **Open Anyway** and confirm.
- **Windows:** when SmartScreen says "Windows protected your PC", click **More info**, then
  **Run anyway**. With Smart App Control on (Windows 11), Windows blocks unsigned installers
  and offers no such button.
- **Linux:** install the `.deb` or `.rpm` with your package manager, or make the `.AppImage`
  executable and run it (it needs FUSE 2: `libfuse2`). The installed program is called
  `gedit-nc`, so it does not clash with the GNOME editor `gedit`.

Then follow the [quick start](docs/user/start.md).

## What it does

- **Dialects and machines.** Thirteen dialects, Haas, Mazak EIA/ISO for milling and for turning,
  Brother, the Okuma machining centre, Heidenhain DIN/ISO and Fagor CNC 8065/8070 milling (two first
  versions that read the program but not its positions) among them, detected from the extension and the content. You
  tell gEdit once what your control does with a number without a decimal point; without that
  it refuses to guess. [Dialects](docs/user/dialects.md), [machines](docs/user/machines.md).
- **Work you cannot lose.** A file you open and save unchanged is byte for byte the same. A
  copy is made before a save, unsaved text is kept every half minute, and your tabs come back
  after a crash. [Never losing work](docs/user/README.md#never-losing-work).
- **Finding your way.** The Program Map, go to a line or a block, the next tool change,
  bookmarks, and search by address and value (`T1` but not `T10`, `S>2000`).
  [Navigation and search](docs/user/README.md#finding-your-way-around-a-program).
- **Code help and the inspector.** Hover and completion for the codes CAM systems write, and a
  panel that says what each word of a block means on your machine and what is in force.
  [Understanding a block](docs/user/inspector.md).
- **Transformations and built-in commands.** Renumber, clean up, scale feeds and speeds, list
  the tools, check a program, find the extents, translate, rotate and mirror the path. They are
  part of gEdit and need no Python. [Transformations](docs/user/transformations.md),
  [built-in commands](docs/user/scripts.md#the-built-in-commands).
- **Backplot.** The tool path of the program as lines, 2D for turning and 3D for milling.
  [Backplot](docs/user/backplot.md).
- **Channels.** Twin-turret and multi-path programs, side by side and lined up at the wait
  codes, with a check that the waits fit. [Channels](docs/user/channels.md).
- **Compare.** The version on disk, another tab or any file, with an aligned view that ignores
  the noise of a re-posted program, and merging in both directions.
  [Comparing two programs](docs/user/README.md#comparing-two-programs).
- **Templates.** Program starts, tool changes and cycles from a form, and Edit Cycle.
  [Templates](docs/user/templates.md).
- **Your own Python scripts.** Over the program or the selection, with six demo scripts to
  start from. [Scripts](docs/user/scripts.md#your-own-scripts).
- **Folders and settings.** Find in Folder, profiles and code files for your shop, and your
  whole setup in one file. [Folders](docs/user/folders.md),
  [profiles](docs/user/profiles.md), [settings](docs/user/configuration.md).

![Hover help on a G code](docs/screenshots/hover.png)

*Rest the pointer on `G81`: what the code does, that it is a modal cycle, the words it needs and
the values this block writes.*

![The result of a built-in command in the Results panel](docs/screenshots/script-run.png)

*The result of a built-in command, here the tool list, in the Results panel. A click on a row
jumps to the line.*

## What gEdit is not

No simulation: the Backplot draws the programmed path and nothing more. No DNC or machine
communication. No program management. Every text in the program is English. The [limits](docs/user/README.md#what-gedit-does-not-do) are
listed in the guide.

**Only run scripts you trust.** A script is an ordinary program with your rights, and gEdit
cannot sandbox it. [Security](docs/user/scripts.md#security).

## Requirements and documentation

Nothing but gEdit. Python 3.9 or newer is needed only to run scripts of your own; the
built-in commands and everything else work without it
([how gEdit finds Python](docs/user/scripts.md#what-you-need)).

The [user guide](docs/user/README.md) starts with the [quick start](docs/user/start.md), and every
page begins with a short summary. [CHANGELOG.md](CHANGELOG.md) says what each release contains,
and the [planning notes](docs/planning/README.md) what comes next.

## Building from source

You need [Node.js](https://nodejs.org/), [Rust](https://www.rust-lang.org/tools/install) and the
[Tauri prerequisites](https://tauri.app/start/prerequisites/) for your platform.

```bash
npm ci
npm run tauri dev     # run it
npm run tauri build   # installers in src-tauri/target/release/bundle/
```

Setup, conventions and the checks are in [CONTRIBUTING.md](CONTRIBUTING.md). Contributions are
welcome; please read it before you open a pull request.

## Licence

MIT, see [LICENSE](LICENSE). Third-party notices are shown in the About dialog.
