<div align="center">

<img src="docs/images/banner.png" alt="TirreX: a new taskbar, file explorer, archiver, task manager and cleaner" width="100%">

<br><br>

[![Release](https://img.shields.io/github/v/release/tanvirahamedtonmoy001/TirreX?style=for-the-badge&color=0f766e&labelColor=0b1d1b)](https://github.com/tanvirahamedtonmoy001/TirreX/releases)
[![Downloads](https://img.shields.io/github/downloads/tanvirahamedtonmoy001/TirreX/total?style=for-the-badge&color=0f766e&labelColor=0b1d1b)](https://github.com/tanvirahamedtonmoy001/TirreX/releases)
[![Build](https://img.shields.io/github/actions/workflow/status/tanvirahamedtonmoy001/TirreX/tirrex.yml?branch=main&style=for-the-badge&labelColor=0b1d1b)](https://github.com/tanvirahamedtonmoy001/TirreX/actions)
![Windows 11](https://img.shields.io/badge/Windows-11-0f766e?style=for-the-badge&labelColor=0b1d1b)
![Rust](https://img.shields.io/badge/Rust-0f766e?style=for-the-badge&logo=rust&logoColor=white&labelColor=0b1d1b)
[![GPL-3.0](https://img.shields.io/badge/licence-GPL--3.0-0f766e?style=for-the-badge&labelColor=0b1d1b)](LICENSE)

### [⬇ Download](https://github.com/tanvirahamedtonmoy001/TirreX/releases) &nbsp;·&nbsp; [See it](#see-it) &nbsp;·&nbsp; [Install](#install) &nbsp;·&nbsp; [Shortcuts](#shortcuts) &nbsp;·&nbsp; [Questions](#questions) &nbsp;·&nbsp; [Full guide](docs/GUIDE.md)

</div>

TirreX replaces the Windows 11 taskbar with a floating glass bar, and brings its own file explorer, archiver, task manager and disk cleaner.
It is one file, needs no administrator, and gives Windows everything back when you remove it.

<img src="docs/images/bar.png" alt="The bar: processor, weather, network, sound, battery, clock, the pill, apps and the cleaner" width="100%">

## See it

<div align="center"><img src="docs/images/demo.gif" alt="Opening a folder, choosing files, searching, typing cmd in the address bar, an archive, the map of a disk, dark and light" width="860"></div>

<br>

<table>
<tr>
<td width="25%" align="center" valign="top"><img src="docs/images/icon-files.png" width="64" alt=""><br><b>Files</b><br><sub>Tabs, side panel, search that answers with every letter, and an address bar that starts programs</sub></td>
<td width="25%" align="center" valign="top"><img src="docs/images/icon-archives.png" width="64" alt=""><br><b>Archives</b><br><sub>Opens ZIP, 7z, RAR and more; drag files out, or pack your own</sub></td>
<td width="25%" align="center" valign="top"><img src="docs/images/icon-tasks.png" width="64" alt=""><br><b>Tasks</b><br><sub>Processor, memory and disk of every program, and a button to end one</sub></td>
<td width="25%" align="center" valign="top"><img src="docs/images/icon-cleaner.png" width="64" alt=""><br><b>Cleaner</b><br><sub>Clears what is not needed, finds large files and duplicates, and shows a map of your disk</sub></td>
</tr>
</table>

**Open one for a closer look:**

<details open>
<summary><b>✨ The bar</b></summary>
<br>

<img src="docs/images/bar-panels.png" alt="What opens from the bar: the day, quick settings, more, and what the pill says" width="100%">

| Try this | How |
|---|---|
| Emoji, signs and faces | <kbd>Win</kbd> + <kbd>V</kbd>, then *Emoji* |
| Copy the text in a picture | take a screenshot, then *Copy the text in it* |
| Bring all windows back to their places | Quick settings › More › *Layouts* |
| Change the volume of one app | turn the wheel over its icon |
| Open a file with an app | drop it on the icon of the app |
| Convert units and money | search for `10 km in miles` or `100 usd in bdt` |
| Alarm and stopwatch | search for `alarm 7:30` or `stopwatch` |

</details>

<details>
<summary><b>📁 Files</b></summary>
<br>

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/images/files-light.png">
  <img src="docs/images/files-dark.png" alt="The overview in Files with folders and disks" width="100%">
</picture>

This picture is dark or light, like your GitHub. So is TirreX, like your Windows.

- Type `cmd`, `powershell` or `code .` in the address bar to start it in the open folder
- `kind:image`, `size:>100mb`, `date:today` or `text:invoice` narrow a search down
- Drag files to folders, tabs, disks, other programs, or an app on the bar

</details>

<details>
<summary><b>🔎 Search</b></summary>
<br>
<img src="docs/images/search.png" alt="Results for the word budget in all folders" width="100%">
</details>

<details>
<summary><b>🗜️ Archives</b></summary>
<br>
<img src="docs/images/archives.png" alt="An open archive with two folders chosen" width="100%">
</details>

<details>
<summary><b>📊 Tasks</b></summary>
<br>
<img src="docs/images/tasks.png" alt="The task manager with its charts" width="100%">
</details>

<details>
<summary><b>🧹 Cleaner</b></summary>
<br>
<img src="docs/images/cleaner.png" alt="A map of what takes up space on a disk" width="100%">
</details>

<sub>The windows are drawn by the program itself, with files and numbers made up for the pictures.</sub>

## Install

<img src="docs/images/setup.png" alt="The setup asks what TirreX should do" width="380" align="right">

1. Download `TirreX.exe` from the [releases](https://github.com/tanvirahamedtonmoy001/TirreX/releases).
2. Open it, and choose what it should do.
3. Click **Install**. That is all.

If ZIP or RAR files still open in another app, click *Choose* on the last page, pick TirreX, then *Always*.

**Only looking?** This runs it beside the Windows taskbar and changes nothing:

```
TirreX.exe --try
```

> [!NOTE]
> The program is not signed yet, so Windows may show a warning. Compare your download with `SHA256SUMS.txt` in the same release,
> or [build it yourself](#build-it-yourself).

<br clear="right">

## Shortcuts

| Keys | |
|---|---|
| <kbd>Win</kbd> + <kbd>E</kbd> | Files |
| <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>Esc</kbd> | Tasks |
| <kbd>Win</kbd> + <kbd>V</kbd> | what you copied, and emoji |
| <kbd>Ctrl</kbd> + <kbd>F</kbd> | search |
| <kbd>Ctrl</kbd> + <kbd>L</kbd> | address |
| <kbd>Ctrl</kbd> + <kbd>T</kbd> | new tab |
| <kbd>Space</kbd> | a large look at a file |
| <kbd>F2</kbd> | rename, many at once too |
| <kbd>Alt</kbd> + <kbd>P</kbd> | side panel |

[All of them, and everything else, are in the guide.](docs/GUIDE.md#files)

## Questions

<details>
<summary><b>How do I remove it?</b></summary>
<br>

*Settings › Apps › Installed apps › TirreX › Uninstall*. The taskbar, Explorer, archives and Task Manager are those of Windows again, and your
own files stay. If an old version has left something behind, double-click [`TirreX-Repair.bat`](TirreX-Repair.bat).

</details>

<details>
<summary><b>The bar is gone. How do I get the Windows taskbar back?</b></summary>
<br>

Press <kbd>Win</kbd> + <kbd>R</kbd> and enter `"%LOCALAPPDATA%\Programs\TirreX\TirreX.exe" --restore`

</details>

<details>
<summary><b>My antivirus warns about it. Why?</b></summary>
<br>

New programs without a signature are often flagged by guesswork, but do not simply take our word for it.
[The guide says how to check, and how to report it.](docs/GUIDE.md#if-antivirus-flags-it)

</details>

<details>
<summary><b>Does it send anything?</b></summary>
<br>

There are no statistics about you. It only goes online for what a function needs: Open-Meteo for the weather, open.er-api.com for exchange rates when you convert money (the amount is not sent), GitHub for new versions, and services you set up yourself in the settings.

</details>

## Build it yourself

Install [Rust](https://rustup.rs) and the Visual Studio C++ build tools or GCC (WinLibs), download this repository, and double-click `build.bat`. It leaves
`TirreX-Setup.exe` in the folder.

Want to change something? Start with [CONTRIBUTING.md](CONTRIBUTING.md) and [docs/DESIGN.md](docs/DESIGN.md). What is new is in the [changelog](CHANGELOG.md).

<div align="center">

---

Developed by **Tanvir Ahamed Tonmoy** · [Telegram](https://t.me/tanvirahamedtonmoy) · [Report a problem](https://github.com/tanvirahamedtonmoy001/TirreX/issues)

<sub>[GPL-3.0](LICENSE) · [Notices](NOTICE) · Weather by [Open-Meteo](https://open-meteo.com) · Rates by [ExchangeRate-API](https://www.exchangerate-api.com) · Not affiliated with Microsoft</sub>

⭐ If you like it, a star helps others find it.

</div>
