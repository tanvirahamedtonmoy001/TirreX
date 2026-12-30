# Changes

The section of a version becomes the text of its release, and what the program shows before it updates.

## 2.1.7

- **No icon on the desktop unless you ask for it.** The setup had *Icon on the desktop* ticked for everybody. Now it is not, and installing this version removes the *TirreX Files* shortcut that is there. It stays in Start.

## 2.1.6

- **The Recycle Bin on the desktop opens in Files**, no longer in Explorer. Where a program opens it in Explorer all the same, Files takes over from there while the bar is running. Holding Shift still means Explorer.
- *Recent files* is gone from the overview in Files and from Start, with its setting.

## 2.1.5

- **Drop files on an app on the bar** and they open with it. Held there for a moment, its window comes to the front, to drop them inside. Before, everything dropped on the bar went to the clipboard list. That is still so beside the apps.
- `build.bat` can sign the program with a certificate from a recognised authority. The signing of 2.1.4 did not work and is gone, with `sign-local.ps1`.

## 2.1.3

- **The address bar starts programs** in the folder that is open: `cmd`, `powershell`, `notepad notes.txt`, `code .`. The name of a folder in it, a web address, and `shell:startup` work as well. Programs are only looked for where Windows keeps them, so a file in the folder that calls itself *cmd* is never started by mistake.

## 2.1.2

- **The task manager asks for less.** It looks for drives twice a minute instead of opening all of them at every look, does not set lines of text again that are still the same, and looks every 2 seconds, or every 4 to save power.
- It says which of the processes of TirreX is its own window.

## 2.1.1

- *Settings > About* shows TirreX and its developer. *Licences* opens the full text of the licences, which is now inside the program.
- *Settings* says where exchange rates come from.

## 2.1.0

All of these rest until they are used.

- **Emoji, signs and faces** as a tab of the clipboard (Win+V): search by name, Enter puts the emoji where you were typing. The ones used last come first. In search, `:fire` copies one.
- **Text out of pictures**: *Copy the text in it* on a copied picture or a screenshot, or *Read text* for any part of the screen. Windows reads it on your computer.
- **Layouts**: keep which windows are open and where, and bring them back with one click. Programs that are closed are opened.
- **Right-click an app on the bar** for the files it had open last and its own tasks, such as a new private window.
- **The wheel over an app on the bar** changes the volume of this app only.
- **Search converts**: `10 km in miles`, `72 f in c`, `100 usd in bdt`. Exchange rates are fetched only when you ask for money, and at most twice a day.
- **Alarm and stopwatch**: type `alarm 7:30` or `stopwatch` in search.
- **A page *More* in Quick settings**: keep awake, screen off, desktop icons, project, layouts, read text, emoji, stopwatch, record, keyboard, magnifier, accessibility.
- Fixed: when a second scan in the cleaner ended while it was still asking whether to delete something from the first, the answer could be taken for another file. A new scan now takes the old question away.
- Fixed: a click right after a scan could close the cleaner.

## 2.0.2

- Fixed: files and folders dragged into a window of TirreX were taken for something out of an archive. It said *Extract to* instead of *Move to* or *Copy to*, and nothing was moved when they were dropped. Windows says yes when it is asked whether they come from an archive, so now what is dragged has to prove it.

## 2.0.1

- **The bar works less.** It measures every second only while something is really downloaded or uploaded, otherwise every 3 seconds, every 5 to save power, and every 10 when nobody has used the computer for some minutes.
- **It paints less.** Processor, memory, disk and speed are painted one by one, and only when they show something else than before.
- **Nothing is looked at while the screen is off or locked**: not the windows, not the limits, and notifications once a minute. It gives memory back then, and once more after the start.
- **Files needs less memory for pictures**: 32 MB at most instead of 40, and 16 to save power. The large picture of a quick look goes when it is closed.

## 2.0.0

- **A new set of icons**, with clearer colours and softer shapes, and an icon for the full Recycle Bin and for your own folder.
- **The desktop has them too**: This PC, Recycle Bin, your folder, Network, folders and drives. *Settings > Tools > TirreX icons* switches them off, removing TirreX brings the old ones back, and an icon you choose by hand is left alone.
- **A new look for all tools**: calmer surfaces that stay easy to read on any wallpaper, and a first page with your folders, drives and recent files.
- **Windows can be much narrower.** The places at the side become icons, buttons lose their words before anything is cut off.
- **Quick look**: Space shows a picture, a page or a text large. The arrows go on to the next file.
- **Dragging, gone through from one end to the other**:
  - What is dragged hangs on the pointer with its icon, its name and the number of things, also out of an archive. Before, there was only a line of text.
  - Windows says beside it what would happen, such as *Extract to Desktop* or *Move to Letters*.
  - With the right button it asks: copy, move, or make shortcuts.
  - Files dropped on a program open with it. A folder dropped beside the places at the side becomes a favourite.
- **Archives are handled like folders**: a frame around several files, Shift and Ctrl, the arrow keys, Ctrl+A, column names, and how much is chosen. A double click opens one file without extracting the rest; programs have to be extracted first.
- Fixed: a click on a chosen file in an archive took the choice away instead of keeping it.

## 1.4.0

- **The bar is there sooner after signing in.** Windows holds startup programs back until the desktop has calmed down. A task of your own user now starts TirreX at once. The entry in Task Manager stays, and switching it off there switches off both.
- **First the bar, then the rest.** Hiding the Windows taskbar, checking what opens folders, weather, calendars and the like no longer happen before the bar can be seen.
- After a crash or a power cut the start no longer waits up to two seconds for the taskbar.
- **Settings, About** says how long the last start took, and how much of it was Windows.
- **Internet speed on the bar**: download above upload, every second, in MB/s or Mbps. A click shows the last minute. It can be taken off like any other island.
- Fixed: after a change from cable to Wi-Fi, or a new connection, the speed was enormous for a moment.

## 1.3.1

- Fixed: the frame that is drawn to choose several files went over the buttons and the address when the list had moved on. It stays in the list now.
- Fixed: Windows drew its own buttons faintly behind those for minimising, maximising and closing.
- Fixed: long words in the search box ran under its buttons, names of many tabs vanished, and some lines in menus and in the Cleaner were cut off.
- At the edge of a list it moves on while the mouse is held still, and buttons no longer light up while a frame is drawn.
- A test looks at every page in five sizes for things that lie over each other or stick out.

## 1.3.0

- **Extracting no longer takes the whole processor.** Half of the cores at most, a quarter on battery, and behind everything else. In a test it took about half the memory, too.
- Fixed: extracting an RAR, CAB or ISO could not be stopped, and one with a password could wait for ever for an answer nobody was asked for.
- Fixed: a large packed archive was read to its end even after it had been closed.
- Fixed: of an archive with a password, everything was extracted instead of only what was selected.
- Fixed: while a large file was written into the folder that is shown, the folder was read again three times a second.
- **Pause** for extracting, packing and testing, with the percentage. **Extract to…** another folder.
- **Search by more than names**: kind, size, date, ending, and `text:` for what is written in documents. The button in the search box has the most useful ones.
- **Checksum** (SHA-256) of a file, compared with the one that was copied.
- **Save power** in the settings, on by itself while the computer runs on battery.
- **Calmer to look at**: what can be done with files is only there when some are chosen, the side shows disks without bars and marks only those that are nearly full, and the first page no longer repeats the folders that are beside it.

## 1.2.1

- **`TirreX-Repair.bat`** gives Windows its own settings back after any older version, also a portable one whose file is gone: folders, drives, *This PC*, archives, menus, taskbar.
- **Only the installed copy changes Windows.** One that is started from somewhere else can no longer make itself the program for folders.
- Removing TirreX also takes back the choice "always open with TirreX" for archives.

## 1.2.0

- **New search in Files.** All names are read once, by several threads, and each letter that is typed is answered from memory. Before, every letter read the disk again, one folder after the other.
- **Search on the whole computer**: the box works on *This PC* too, on all disks that are not on the network. Before, nothing happened there.
- The best hits come first: the name itself, its beginning, the beginning of a word. A click on a column still sorts. The letters that were asked for are marked, and it says how many there are. It no longer stops at 2,000.
- `*` and `?` stand for anything, and "words in quotes" for exactly that.
- *Show in its folder* in the menu of a result.
- Fixed: files that were deleted, moved or renamed while results were shown stayed in the list under their old name.
- What the search knows is dropped as soon as nobody searches, so it takes no memory at rest.

## 1.1.0

- **An icon set of its own.** Folders, disks, the Recycle Bin and more than 150 kinds of files have coloured icons that can be told apart at a glance. *Downloads*, *Music*, *Pictures* and the like have a colour and a sign each. All buttons and menus of the tools use one set of lines. Everything is drawn as shapes, so it is sharp at every size.
- Files, Archives, Tasks and Cleaner have new icons in Start and on the bar that belong to it.
- The system disk, other disks, USB sticks, network drives and discs look different.
- Programs keep their own icon. A kind of file that is not known here shows the icon of the program that opens it, or else a sheet with its ending.

## 1.0.0

- **A real setup.** The file that was built or downloaded opens a window that asks what TirreX should do here, installs it for your user, and says when it is done. *Installed apps* in Windows removes it with a window of its own. Newer files update what is installed and keep your choices.
- **Archives open in TirreX.** The setup makes it the program for every kind of archive. Where Windows has noted another choice, it lists the kind with a button that opens Windows' own question.
- **Files has what was missing**: icon views in three sizes, previews, a side panel, the Recycle Bin, favourites, recent files, menus for *New*, *Sort*, *View* and *More*, a full menu for the right mouse button and Windows' own behind it, open with, run as administrator, renaming many at once, new files, middle click, closed tabs that come back, and more keys.
- **The icons of Windows** for every kind of file, folder and program, sharp at each size.
- Files remembers the view, the order, the panel and the size of its window.
- Faster: large folders sort in about half the time, and a folder that has not changed is not drawn again. Icons and previews keep to 40 MB of memory.
- Fixed: moving files from two disks at once could leave some behind.

## 0.12.1

- Fixed: dragging out of an archive to the desktop ended with "Unspecified error". What is dragged is now unpacked when the button is let go, and the other program gets ordinary files instead of a promise. That also works with programs that know no promises. If unpacking fails, the Archives window says why.
- A new file that a virus scanner is still looking at no longer stops extraction to a folder.

## 0.12.0

- **Drag and drop, everywhere.** Between folders, tabs, disks and windows in Files; to and from the desktop and other programs; out of an open archive, straight to where it is dropped; into Archives to open or pack; onto the Cleaner to look into a folder. The window says beforehand what will happen. Files that other programs only promise, such as attachments, work as well.
- **A frame around files**, drawn from empty ground, and **Ctrl+Z** for moves, copies and new names.
- Files shows changes in the open folder by itself.
- **Removing TirreX leaves nothing behind.** One question, then all its files, settings, shortcuts and registry keys go, and Windows is the way it was. Also in *Settings > About*.
- Fixed: more than 2,000 files at once could not be pasted, and moving some files into the folder others of them were in did nothing.

## 0.11.2

- **Windows and dialogs open in the middle** of the screen where the click was, in the part the bar leaves free, and never reach behind it. All of them are a little smaller.
- **The file it came as can be deleted.** On its first normal start TirreX moves to the user's programs and goes on from there, with entries in Start and *Installed apps*. Starting a newer file updates that copy.
- A window of the tools no longer keeps the folder it was opened from from being deleted.

## 0.11.1

- **No blink of Explorer.** *This PC* opens Files directly, and shows the disks. Where a program still calls Explorer, its new window is transparent from the start until Files has the folder. If it turns out to be Control Panel or the like, it is shown at once. No window stays transparent for more than eight seconds, and the guard makes them visible if TirreX ends in between.
- **Glass.** The windows of the tools let what is behind them shine through, blurred, with panes that catch light at their upper edge. They follow *Settings > Look > Background*: *Live* is the new glass, *Wallpaper* costs less, *Solid* has none.

## 0.11.0

- **Four programs instead of one with four pages.** Files, Archives, Tasks and Cleaner each have their own window, icon, name in Start and place on the bar. Files is a file explorer and nothing else: a double click on an archive opens it in Archives, *Extract* and *Compress* open their small dialog, *What takes up space* opens the Cleaner.
- **Files in the place of Explorer, everywhere.** Folders that programs open directly in Explorer are taken over while the bar is running, with the selected file; the window of Explorer closes. Control Panel, phones and search results stay with Explorer. Hold Shift while opening a folder to get Explorer itself. A new window of Explorer without a folder opens Files as well. All of it belongs to *Settings > Tools > Files* and is undone with it.
- **The cleaner is on the bar**, behind the broom. It is added once; take it off in *Settings > Bar*.
- **New cleaner.** How much can go comes first, with one button. *Space* shows folders as a list with bars beside a map that can be read: two levels, coloured by what is in them, with names and sizes. Dust is swept into one box.
- **What Windows needs cannot be deleted from the cleaner**: Windows, Program Files, the user's main folders, `AppData` and its three parts, the page file and others. It says why.
- *Duplicates* looks only at the user's own files. Programs bring the same files many times, and each needs its own.
- The developer and Telegram are in *Settings > About*.

## 0.10.0

### New

- The right mouse button has TirreX where it is of use: "Extract with TirreX" on archives, "Compress with TirreX…" on files, a TirreX
  menu on folders, disks, the desktop and the recycle bin.
- Extracting and compressing open a small dialog for just that, also for many files at once.
- Settings → Tools can show the whole menu of Windows 11 at once, without "Show more options".
- In the bar: the panels of memory and processor lead to Tasks, "Free up space" to the Cleaner, and files found in Start can be packed.

### Better

- One window for all tools. A folder that is opened becomes a tab in it, instead of another program in memory.
- Minimised and idle, the tools give their memory back and run on little power.
- The program needs no file beside it: the runtime libraries of the compiler are in it.

## 0.9.0

### New

- Starting TirreX again opens the tools. They are also at the bottom of Start, in a right click on the bar, and under Settings → Tools.
- The tools take the place of those of Windows: Win+E and folders open Files, Ctrl+Shift+Esc opens Tasks, a double click opens archives.
  Each can be switched off under Settings → Tools, and removing TirreX brings back what was there before.
- "Extract here with TirreX" in the menu of an archive.
- TirreX puts itself among your programs, so that folders and archives still open when the download is gone.

### Better

- All names in the settings are equally bold, and text in the tools has a firmer ground.

## 0.8.1

### Better

- Built for speed instead of size: archives are packed about a tenth faster.

### Fixed

- With GCC, a second manifest got into the program and could cost it its icon and its settings for Windows.
- The Tasks page no longer takes a little more memory with every refresh.
- Something that goes wrong in one job no longer leaves the window waiting for it.
- Letting go of Alt no longer takes the keyboard away. `C:` as an address opens the disk.
- A crash of the tools leaves a note in `crash-tools.txt`.

## 0.8.0

### New

- Four tools in one window: files, archives, tasks and a cleaner. Right-click the bar, or type "TirreX" in Start.
- Files: tabs, pictures or a list, search, cut and paste together with Explorer, on the Mica of Windows 11.
- Archives: opens ZIP, 7z, TAR, GZ, XZ, ZST, BZ2, RAR, CAB and ISO, and makes ZIP, 7z and TAR.ZST, with a password if you like.
- Tasks: what every program costs, ending one or all of its processes, efficiency mode, and what starts with Windows.
- Cleaner: what can go, a map of the disk, the largest files, and duplicates.

## 0.7.0

### New

- The program is called TirreX, with a mark and an icon of its own.
- Settings, shortcuts and the entry in Installed apps have their own place, so TirreX leaves other shells alone.

### Better

- Cards, buttons and fields have a fine outline and keep their shape on any wallpaper.
- Buttons, switches and sliders catch the light, and sliders have a grip.
- The field you are typing in is outlined in the accent colour.
- Small text is easier to read, in the dark and in the light theme.
- The open page stands out in the settings.
