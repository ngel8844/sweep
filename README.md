<p align="center">
  <img src="macos/Resources/AppIcon.png" width="128" alt="">
</p>

<h1 align="center">Sweep</h1>

<p align="center">
  Empty a folder from the right-click menu.<br>
  Everything inside goes to the Recycle Bin or Trash. The folder stays. One undo brings it all back.
</p>

<p align="center">
  <a href="https://github.com/ngel8844/sweep/actions/workflows/ci.yml"><img src="https://github.com/ngel8844/sweep/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/ngel8844/sweep/releases/latest"><img src="https://img.shields.io/github/v/release/ngel8844/sweep" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="MIT license"></a>
</p>

<p align="center">
  <img src="docs/windows-menu.png" width="680" alt="Two folders selected in File Explorer, with Move contents to Recycle Bin highlighted in the right-click menu">
</p>

<p align="center">
  <img src="docs/macos-menu.png" width="680" alt="Two folders selected in Finder, with Move Contents to Trash highlighted under Services in the right-click menu">
</p>

Clearing out a folder usually means opening it, selecting everything, deleting,
and going back. Sweep makes that one click, on one folder or twenty at once.

It can also take out just the repeats. Select files or folders, and every extra
copy of the same file goes to the bin while one stays.

|                  | Windows                            | macOS                                       |
| ---------------- | ---------------------------------- | ------------------------------------------- |
| Empty folders    | **Move contents to Recycle Bin**   | **Move Contents to Trash**                  |
| Clear out copies | **Move duplicates to Recycle Bin** | **Move Duplicates to Trash**                |
| Where            | Right-click the selection          | Right-click the selection                   |
| Undo             | Ctrl+Z in File Explorer            | ⌘Z in Finder                                |
| Runs on          | Windows 10 and 11, x64 and ARM     | macOS 11 and later, Apple silicon and Intel |

## Install

### Windows

1. Download `Sweep-x64.exe` from the [latest release](https://github.com/ngel8844/sweep/releases/latest)
   (`Sweep-arm64.exe` for ARM devices).
2. Open it and choose **Install**.

<p align="center">
  <img src="docs/windows-install.png" width="330" alt="The installer asks one question: add Move contents to Recycle Bin to the right-click menu?">
  <img src="docs/windows-ready.png" width="330" alt="Sweep is ready">
</p>

That is the whole installer. It needs no administrator rights and leaves
nothing running in the background. To remove it, use **Settings ▸ Apps**, or
open the exe again and choose **Remove**.

### macOS

```sh
curl -fsSL https://raw.githubusercontent.com/ngel8844/sweep/main/install.sh | sh
```

Or download `Sweep.dmg` from the [latest release](https://github.com/ngel8844/sweep/releases/latest),
drag Sweep to Applications, and open it once.

<p align="center">
  <img src="docs/macos-ready.png" width="392" alt="Sweep is ready">
</p>

The first time you use it, macOS asks whether Sweep may control Finder. Say
yes: Sweep asks Finder to do the move, which is what makes ⌘Z work.

To remove it, drag Sweep from Applications to the Trash.

> Sweep is not code signed yet, so Windows SmartScreen and macOS Gatekeeper
> warn about a copy downloaded in a browser. On Windows choose **More info ▸
> Run anyway**. On macOS use the `curl` line above, or allow the app under
> **System Settings ▸ Privacy & Security**.

## What it takes care of

- **Many folders, one action.** Select any number of folders. They are swept
  together and a single undo restores all of them.
- **From inside a folder too.** On Windows, right-click the empty background of
  an open folder to sweep the folder you are in.
- **Nothing is deleted for good.** If something can't go to the bin (too large,
  or on a drive without one), the system asks first, exactly as it does for a
  normal delete.
- **System folders are off limits.** Drive roots, the Windows and Program Files
  folders, your profile folder, and on macOS `/System`, `/Applications`, your
  home folder and its Library are refused with a plain explanation. If any
  selected folder is refused, nothing is moved at all.
- **Shortcuts can't sneak past that.** A symlink or junction that points at a
  protected folder is protected as well.
- **Overlapping selections.** Select a folder together with one of its own
  subfolders and each item is still moved exactly once.
- **Hidden files are included.** Empty means empty.
- **The folder keeps what belongs to it.** `desktop.ini` and `.DS_Store` hold a
  folder's icon and view settings, and `.gitkeep` or `.keep` exist only to keep
  an empty folder in a repository. Those stay, so sweeping `build/` or `tmp/`
  in a project doesn't show up as a change in git.
- **Some things always stay.** Put a file named `.sweepkeep` in a folder and
  list what should never be swept from it, one name per line. `*` stands for
  anything, so `*.pdf` keeps every PDF.
- **Links are moved, not followed.** A symlink inside the folder goes to the
  bin. Whatever it points to is left alone.
- **Files in use.** Locked items get the system's usual Skip or Retry prompt on
  Windows. On macOS, Sweep tells you how many items stayed behind.

## Duplicates

Select files, folders or a mix of both and choose **Move duplicates to Recycle
Bin** (**Move Duplicates to Trash** on macOS). Sweep compares the files you
picked and everything inside the folders, then shows what it found. Nothing
moves until you agree.

<p align="center">
  <img src="docs/windows-duplicates.png" height="340" alt="Sweep found five duplicates and asks before moving them to the Recycle Bin">
  <img src="docs/macos-duplicates.png" height="340" alt="Sweep found five duplicates and asks before moving them to the Trash">
</p>

- **Exact copies only.** Two files are duplicates when every byte is the same.
  Names and dates play no part in that, and files that only look alike are left
  alone.
- **One of each always stays.** It is the copy that was made first, which is
  usually the original. Between copies of the same age the shortest name wins,
  so `photo.jpg` stays and `photo (1).jpg` and `photo copy.jpg` go.
- **Only ordinary files are compared.** Hidden files and folders, links, empty
  files, files that live only in the cloud, anything a `.sweepkeep` names, and
  on macOS the insides of apps and libraries are skipped. A `.git` folder or a
  photo library is never thinned out.
- **Folders stay.** Even one whose files all turned out to be copies.
- **A long search says so.** It shows that it is still looking and can be
  cancelled at any point.

## From a terminal

The same two actions, with options the menu doesn't need.

```sh
sweep ~/Downloads                          # everything
sweep --older-than 30d ~/Downloads         # only what hasn't changed in 30 days
sweep --keep-newest 5 ~/Backups            # everything but the 5 newest
sweep --duplicates ~/Pictures ~/Desktop    # extra copies, one of each stays
sweep --dry-run --duplicates ~/Pictures    # show it and its size, move nothing
```

Ages are a number and a unit: `12h`, `30d`, `2w`. `--dry-run` works with
everything and says how much space is involved. Pair `--older-than` or
`--keep-newest` with Task Scheduler, `launchd` or `cron` and a folder tidies
itself on your schedule, with every run still recoverable from the bin.

The menu asks before it moves duplicates. A terminal does not, so run
`--duplicates` with `--dry-run` first when you want to look.

On Windows the program is `%LOCALAPPDATA%\Programs\Sweep\sweep.exe`, and a dry
run shows its list in a small window. On macOS it is
`/Applications/Sweep.app/Contents/MacOS/Sweep`, and a dry run prints the list.

<p align="center">
  <img src="docs/windows-preview.png" width="330" alt="A dry run on Windows lists the five items it would move and their size">
</p>

## How it works

Sweep is two small native programs that behave the same way. Neither keeps
anything running: each starts when you pick the menu item and exits when the
sweep is done.

**Windows** is a single Rust executable that needs nothing installed. Each menu
entry is a per-user registry verb that points at a COM class served by the exe
itself, so Explorer hands over the whole selection in one call and no code is
loaded into Explorer. Sweep lists each folder through the shell and hands the
same item ids to one `IFileOperation`, the engine Explorer uses, which is
where the progress window, the prompts and the undo record come from. Running
the exe with no arguments is the installer.

**macOS** is a universal Swift app that registers two Finder services. It sends
Finder a single Apple event to move the items, so the move lands on Finder's
own undo stack. Symlinks are the exception: Finder would follow them, so Sweep
moves those itself. If Finder can't be reached or permission was declined,
Sweep moves everything itself. Items still land in the Trash with Put Back,
but ⌘Z won't apply.

**Duplicates** are found by ruling files out as cheaply as possible. Only files
of the same size are compared at all. Of those, only the ones whose first
16 KB match are read to the end. The comparison is a SHA-256 from the system's
own library, fed through one fixed buffer, so memory stays flat however large
the files are.

```
windows/   Rust crate: plan, duplicates, keep list, protect, recycle, COM verbs, setup
macos/     Swift package: SweepCore (plan, duplicates, keep list, protect, trash) and the Sweep app
```

## Footprint

|                     | Windows                | macOS                   |
| ------------------- | ---------------------- | ----------------------- |
| Download            | 305 KB                 | 195 KB                  |
| Installed           | 305 KB                 | 575 KB                  |
| Between sweeps      | nothing running        | nothing running         |
| An empty folder     | 55 ms                  | 10 ms                   |
| 5,000 files         | 16 s                   | 90 s                    |

Timed on GitHub's CI machines. Nearly all of that time belongs to the system.
On Windows, Sweep lists 5,000 items in about 40 ms, and the rest is the shell
moving them and writing the undo record. On macOS, Sweep uses under half a
second of processor time and Finder sets the pace.

Memory follows the same split. Sweep holds a kilobyte or two per item. The
system's own bookkeeping for a 5,000 item move brings the process to about
100 MB on Windows and 50 MB on macOS, and all of it is gone when the sweep
ends.

A search for duplicates costs what it has to read. On the Windows CI machine,
2,000 files of the same size with nothing in common are told apart in about
90 ms, because only the first 16 KB of each is read. Real copies are read to
the end at about 1.5 GB a second through one 256 KB buffer, so memory does not
grow with the size of the files.

## Safety

- **Only what was listed moves.** Windows can pair a saved web page with its
  `_files` folder and move both together. Sweep turns that off, so
  `--older-than` never takes something newer along for the ride.
- **System libraries only.** The Windows exe uses the C runtime that ships
  with Windows and loads its DLLs from the system folder alone, so a file
  planted next to a download is never picked up.
- **One permission.** The macOS app runs under the hardened runtime and asks
  for a single entitlement: sending events to Finder.
- **Builds you can check.** Release files are built by GitHub Actions from the
  tagged commit and carry a signed record of that:

  ```sh
  gh attestation verify Sweep-x64.exe --repo ngel8844/sweep
  ```

## Build and test

Windows, with [Rust](https://rustup.rs):

```sh
cd windows
cargo test
cargo build --release
```

macOS, with Xcode or the Swift toolchain:

```sh
cd macos
swift test
scripts/bundle.sh      # dist/Sweep.app and dist/Sweep.dmg
```

The Windows tests move real files to the Recycle Bin. CI goes further on both
platforms. On Windows it installs the build, sweeps a folder through the real
right-click verb, presses Ctrl+Z in File Explorer to check everything returns,
clears duplicates through the second verb and its dialog, and uninstalls. On
macOS it sweeps through Finder, uses Finder's own Undo, and runs both services.

## Limits worth knowing

- On Windows 11 the items are under **Show more options** (or Shift+right-click).
  The short top-level menu only accepts apps shipped as signed packages.
- Undo belongs to Explorer and Finder. It lasts until you sign out, like the
  undo for any other delete. After that, the items are still in the bin.
- On macOS the items sit near the bottom of the right-click menu, or under
  **Services** there once a few apps have added items of their own.
- On macOS, symlinks swept from a folder come back with Put Back rather than ⌘Z.
- Proving two files identical means reading both. The first search through
  large files of the same size takes about as long as copying them would.

## License

[MIT](LICENSE)
