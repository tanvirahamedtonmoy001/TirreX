# TirreX

A desktop shell for Windows 11, written in Rust. It replaces the taskbar with a floating bar of glass
islands and one pill that opens into music, search, notes, a timer and more.

Developer: Tanvir Ahamed Tonmoy · [Telegram](https://t.me/tanvirahamedtonmoy)

It brings four tools, each a program of its own with its own window, icon and entry in Start: **Files**, **Archives**, **Tasks**
and **Cleaner** (clean up, space, large files, duplicates; also behind the broom on the bar). All of them are in the one
`TirreX.exe`, and they run only while their window is open.

## Get the program

**Ready to use:** download `TirreX.exe` from the *Releases* page of this repository and open it.

**On GitHub, without installing anything:** push this folder to a repository of yours, open *Actions → build*,
choose the latest run and download `TirreX-x64`. `TirreX.exe` is inside. It is program and installer in one.

**On your own PC:** install [Rust](https://rustup.rs) and either the Visual Studio C++ build tools or GCC (WinLibs), then double-click
`build.bat`. It leaves `TirreX-Setup.exe` in this folder. Open it and click *Install*, and the folder can go.

## Install it

Open `TirreX-Setup.exe` (or `TirreX.exe`, they are the same file). A window asks what TirreX should do on this computer: start with
Windows, a shortcut on the desktop, and whether it opens folders, archives and Task Manager. *Install* puts it among the programs of
your user, in `%LOCALAPPDATA%\Programs\TirreX`, with entries in Start and in *Installed apps*. It needs no administrator. The
file it came as can be deleted then. A newer one updates the installed copy the same way, and keeps your choices.

If Windows has noted that another app opens a kind of archive, the last page of the setup lists it with a *Choose* button. Windows lets
only you change that: pick TirreX in the window that opens, then *Always*. *Settings → Tools* has the same button later.

## Options

```
TirreX.exe --try        next to the Windows taskbar, changes nothing: start with this
TirreX.exe              opens the setup, or starts the installed copy
TirreX.exe --install    installs without a window
TirreX.exe --files      opens a tool; also --archives, --tasks and --cleaner
TirreX.exe --quit       ends it
TirreX.exe --restore    brings the Windows taskbar back
TirreX.exe --uninstall  removes everything, and gives Windows its settings back; with --quiet it does not ask
```

The file is not signed, so Windows may show a warning the first time. Settings are in `%LOCALAPPDATA%\TirreX`.

## Publish a version

Set the version in `Cargo.toml`, run `cargo check`, add its section to `CHANGELOG.md`, commit, and push a tag such as
`v2.1.5`. The release workflow builds it, and released copies look for updates in your repository only.

## In the place of Windows' own

Once installed, TirreX answers Win+E, Ctrl+Shift+Esc, folders and archives. *Settings → Tools* switches each of
them off. It only writes documented settings of the current user, keeps what was there before, and puts it back when it is switched off or
removed. `TirreX.exe --restore` does so at once. Where another app was chosen by hand for a kind of archive, Windows lets only the user
change that; the same page has the button for it.

Some programs call Explorer directly. While the bar is running, a folder that opens there is taken over by Files. The window of
Explorer stays transparent until it closes, so it is not seen. Control Panel, phones and search results stay with Explorer, and so does whatever is
opened while Shift is held. The windows in which programs ask for a file to open or save belong to Windows and stay as they are.

## Files

- **Icons of its own** for folders, disks and more than 150 kinds of files, sharp at every size, with small pictures of photos, videos and documents.
  Programs keep their own icon, and a kind that TirreX does not know shows the one of the program that opens it.
- **Four ways to look**: a list with columns, and icons in three sizes (Ctrl+1 to Ctrl+4, or Ctrl and the wheel). Files remembers it, the order, and the size of the window.
- **A side panel** (Alt+P) with a preview, the first lines of a text, the size of a picture, and how much a folder holds.
- **Checksum** in the side panel gives the SHA-256 of a file, and says whether it is the one you have copied from a web page.
- **The Recycle Bin** opens like a folder: put back, delete for good, empty, or drop things on it.
- **Search** (Ctrl+F) in the open folder and all below it, or from *This PC* on all disks. Names are read once, by several threads, and every letter after that
  is answered from memory. The best hits come first. `report 2026` finds both words in any order, `"my report"` exactly that, `*.pdf` and `img_??.jpg`
  names with gaps. The button in the box narrows it down, or type it: `kind:image` (video, audio, document, archive, app, code, folder), `size:>100mb`,
  `date:today` (yesterday, week, month, year, 2025), `ext:pdf`, and `text:invoice` for what is written in text files and in Word, Excel, PowerPoint and
  OpenDocument files, not in PDF. Hidden folders are left out unless hidden files are shown (Ctrl+H).
- **Favourites** at the side: pin any folder with the right mouse button. The overview shows disks and files used recently.
- **New** makes folders and empty files. **Rename** (F2) takes many at once and numbers them.
- **Right mouse button**: open with, run as administrator, copy the path, compress, extract, shortcut, properties, and *More from Windows*, which is
  the full menu with the entries of other programs.
- **The address bar starts programs** in the open folder, as in Explorer: `cmd`, `powershell`, `wt`, `notepad notes.txt`, `code .`
- **Tabs**: Ctrl+T, Ctrl+W, Ctrl+Shift+T opens the last closed one, the middle button opens a folder in a new one.

| Keys | |
|---|---|
| Alt+Left, Alt+Right, Backspace or Alt+Up | back, forward, one folder up |
| Ctrl+L, Ctrl+F | address, search |
| Space | a large look at what is chosen, the arrows go on |
| Ctrl+Shift+N, F2, Delete, Shift+Delete | new folder, rename, recycle bin, delete for good |
| Ctrl+A, Ctrl+C, Ctrl+X, Ctrl+V, Ctrl+Z | all, copy, cut, paste, undo |
| Alt+Enter, Shift+F10, F5 | properties, menu, look again |

## Now and then

| What | Where |
| --- | --- |
| Emoji, signs and faces | Win+V, tab *Emoji*; or `:fire` in search |
| Text out of a picture | the clipboard or a new screenshot: *Copy the text in it* |
| Text from the screen | Quick settings > More > *Read text* |
| Layouts of windows | Quick settings > More > *Layouts*; or `save layout Work` in search |
| Files and tasks of an app | right-click its icon on the bar |
| Volume of one app | the wheel over its icon |
| Open files with an app | drop them on its icon on the bar; hold them there to bring its window to the front |
| Units and money | search: `10 km in miles`, `100 usd in bdt` |
| Alarm, stopwatch | search: `alarm 7:30`, `stopwatch` |
| Keep awake, screen off, desktop icons | Quick settings > More |

Exchange rates come from open.er-api.com, as one table and only when an amount of money is typed; the amount is not sent.
An alarm needs the computer to be on and awake.

## Dragging

| From | To | What happens |
|---|---|---|
| Files, or any other program | a folder, tab, disk, place at the side, or the open folder | moved on the same disk, copied to another; Ctrl copies, Shift moves, Alt makes a shortcut |
| Files | another program, the desktop, a mail | like files from Explorer |
| an open archive | a folder in Files, or the desktop | only that is unpacked, straight to there; nothing is replaced |
| an archive | Archives | opens |
| files and folders | Archives | asks how to pack them |
| a folder | Cleaner | shows what takes up space in it |

With the right button it asks whether to copy, move or make shortcuts. Files dropped on a program open with it, and a folder dropped beside
the places at the side becomes a favourite.

A frame drawn from empty ground chooses several files, in archives too. Ctrl+Z takes back the last moves, copies and new names. Hold something over a tab
and that tab opens; hold it at the edge of a list and the list moves on.

## If antivirus flags it

`Trojan:Win32/Wacatac.B!ml` is a guess by machine learning (`!ml`), and new programs without a signature get it often. It can be wrong, but the
name alone does not prove that. To find out, compare: let GitHub build the same source (*Actions > build*) and scan that file as well. If only the one
from your PC is flagged, scan the PC before you share anything.

- **Report it** at <https://www.microsoft.com/wdsi/filesubmission> as a software developer. Each new build is a new file, so do it for the one you publish.
- **Sign it.** This needs a certificate from a recognised authority, which checks who you are. [SignPath Foundation](https://signpath.org) does it free for
  open source projects it accepts, from the GitHub build. With a certificate of your own, `set TIRREX_SIGN=<thumbprint>` before `build.bat`; it needs
  `signtool` from the Windows SDK. A signature helps, but a new publisher may still see warnings until the file is known.

## Removing it

In *Installed apps* of Windows (*Uninstall*), in *Settings > About*, or with `--uninstall`. A window says what will happen and asks once. Then the program, its settings, notes and
lists, shortcuts, menu entries and registry keys are deleted, and the taskbar, Explorer, archives and Task Manager are those of Windows
again. Files you have made with it stay. Where you chose TirreX for a kind of archive, that choice is taken back as well.

**If an older or portable version has left something behind** (folders that do not open, or open TirreX although it is gone), double-click
`TirreX-Repair.bat`. It works without TirreX. It gives folders, drives, *This PC*, archives, the menus and the taskbar back to Windows and removes the
program with its settings. Entries of other programs stay.

## Power, memory and speed

- Extracting and packing use at most half of the processor's cores and four threads, behind everything else that runs, and can be paused. On battery it is a quarter.
- *Start with Windows* makes an entry that Task Manager shows, and a task of your user (`TirreX-` and your user name) that starts the bar without the
  delay Windows has for startup programs. *Settings > About > Last start* says how long it took.
- The internet speed is on the bar, download above upload. *Settings > Bar* takes it off or changes MB/s to Mbps.
- *Settings > General > Save power* (on battery, always, never): the bar looks around less often, pictures that move stand still, and the glass
  is made once from the wallpaper instead of all the time.
- The tools run only while their window is open. A window that is minimised gives its memory back.
- What the virus scanner does with each new file is its own work, and can still be seen in Task Manager as *Antimalware Service Executable*.

## The right mouse button

| On | Entries |
|---|---|
| an archive | Extract with TirreX |
| files | Compress with TirreX… |
| a folder | TirreX: Open in Files, Compress…, What takes up space |
| the empty part of a folder | TirreX: Open in Files, What takes up space here |
| a disk | TirreX: Open in Files, What takes up space, Clean up |
| the desktop | TirreX: Files, Tasks, Cleaner, Settings |
| the recycle bin | TirreX: Clean up more |

Windows 11 keeps such entries behind *Show more options*. *Settings → Tools → Whole menu at once* changes that for all programs.

## Rust, and C where it is faster

Measured on 64 MB of real files, best of five:

| | Rust | C or C++ | used |
|---|---|---|---|
| Unpack Deflate (ZIP) | 936 MB/s | 1652 MB/s | libdeflate, C |
| Pack Deflate, level 6 | 147 MB/s | 249 MB/s | libdeflate, C |
| Unpack Zstandard | 463 MB/s | 1775 MB/s | libzstd, C |
| Unpack XZ | 173 MB/s | 336 MB/s | liblzma, C |
| Scan 146,514 files | 109 ms | 100 ms | Rust |

`cargo run --release -p tirrex-tools --example speed -- scan C:\\` measures on your own computer.

## What the tools do not do

- They do not change Windows' own Explorer. That needs code inside Explorer, where one mistake takes the desktop along.
- Tasks shows no use of the graphics card, and no network use of single programs.
- RAR, CAB and ISO are read by the `tar` that comes with Windows 11, so not all of them open, above all those with a password.
- The four tools are in English.

## Licence

GNU GPL, version 3: see [LICENSE](LICENSE) and [NOTICE](NOTICE). Weather data by [Open-Meteo](https://open-meteo.com), CC BY 4.0.
Not affiliated with Microsoft.
