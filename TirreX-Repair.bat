@echo off
setlocal DisableDelayedExpansion
title TirreX Repair
rem Gives Windows its own settings back after any version of TirreX, also portable ones whose file is gone.
rem It changes only what belongs to TirreX, and only for the user who starts it. The part below the mark is PowerShell.
set "TIRREX_REPAIR=%~f0"
set "TIRREX_ANSWER=%~1"
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy Bypass -Command "$t = [IO.File]::ReadAllText($env:TIRREX_REPAIR); & ([scriptblock]::Create($t.Substring($t.IndexOf('#' + '# PowerShell'))))"
set "TIRREX_RESULT=%errorlevel%"
echo.
if /i not "%TIRREX_ANSWER%"=="/y" pause
exit /b %TIRREX_RESULT%

## PowerShell
$ErrorActionPreference = 'Stop'
$script:done = 0
$script:failed = @()
$ours = '(?i)\\TirreX[^\\"]*\.exe'
$classes = 'Software\Classes'
$user = [Microsoft.Win32.Registry]::CurrentUser

function Say($text, $color = 'Gray') { Write-Host "  $text" -ForegroundColor $color }
function Step($what, [scriptblock]$do) {
    # One thing that cannot be done must not keep the others from being put right.
    try { & $do } catch { $script:failed += "$what - $($_.Exception.Message)" }
}
function Text($path, $name) {
    $k = $user.OpenSubKey($path)
    if ($null -eq $k) { return $null }
    try { $v = $k.GetValue($name, $null); if ($null -eq $v) { return $null }; return [string]$v } finally { $k.Close() }
}
function Below($path) {
    $k = $user.OpenSubKey($path)
    if ($null -eq $k) { return @() }
    try { return @($k.GetSubKeyNames()) } finally { $k.Close() }
}
function Drop-Value($path, $name) {
    $k = $user.OpenSubKey($path, $true)
    if ($null -eq $k) { return }
    try { if ($k.GetValueNames() -contains $name) { $k.DeleteValue($name, $false); $script:done++ } } finally { $k.Close() }
}
function Drop-Key($path) {
    $k = $user.OpenSubKey($path)
    if ($null -eq $k) { return }
    $k.Close()
    $user.DeleteSubKeyTree($path, $false)
    $script:done++
}
# A key that only held something of ours, and those above it, as long as nothing is in them.
function Prune($path) {
    while ($path.Length -gt $classes.Length) {
        $k = $user.OpenSubKey($path)
        if ($null -ne $k) {
            $left = $k.SubKeyCount + $k.ValueCount
            $k.Close()
            if ($left -gt 0) { return }
            $user.DeleteSubKey($path, $false)
        }
        $path = $path.Substring(0, $path.LastIndexOf('\'))
    }
}
# The entries of one kind of thing: ours go, and Windows decides again what a double click does.
function Clean-Shell($at) {
    $shell = "$at\shell"
    $verbs = Below $shell
    if ($verbs.Count -eq 0 -and $null -eq (Text $shell '')) { return }
    foreach ($v in $verbs) {
        if ($v -like 'TirreX*' -or (Text "$shell\$v\command" '') -match $ours) { Drop-Key "$shell\$v" }
    }
    if ((Text $shell '') -like 'TirreX*') { Drop-Value $shell '' }
    Drop-Value $shell 'TirreX.before'
    Prune $shell
}

Write-Host ''
Write-Host '  TirreX Repair' -ForegroundColor Cyan
Write-Host ''
Say 'This gives folders, drives, This PC, archives, the right-click menu and the'
Say 'taskbar back to Windows, and removes TirreX from this user account:'
Say 'the program, its settings, and the notes and lists saved in it.'
Write-Host ''
Say 'Your own files stay. Open Explorer windows will close.'
Say 'Let copying in TirreX finish first, and save your work.'
Write-Host ''
if ($env:TIRREX_ANSWER -ne '/y') {
    if ((Read-Host '  Type Y and press Enter to start') -notmatch '^\s*y') { Say 'Nothing was changed.'; exit 0 }
    Write-Host ''
}

# 1. The program. It would write its settings again. Its helper ends with it.
Say 'Closing TirreX...'
$running = { @(Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -like 'TirreX*' }) }
Step 'Close TirreX' {
    foreach ($p in (& $running)) { try { [void]$p.CloseMainWindow() } catch { } }
    for ($i = 0; $i -lt 10 -and (& $running).Count -gt 0; $i++) { Start-Sleep -Milliseconds 200 }
    for ($i = 0; $i -lt 10 -and (& $running).Count -gt 0; $i++) {
        foreach ($p in (& $running)) { try { $p.Kill() } catch { } }
        Start-Sleep -Milliseconds 300
    }
    if ((& $running).Count -gt 0) { throw 'It is still running. End it in Task Manager and start this again.' }
}
# The task that starts it at sign-in.
Step 'Start at sign-in' {
    $task = 'TirreX-' + (-join ($env:USERNAME.ToCharArray() | ForEach-Object { if ([string]$_ -cmatch '^[A-Za-z0-9]$') { "$_" } else { '_{0:x4}' -f [int]$_ } }))
    $tool = Join-Path $env:SystemRoot 'System32\schtasks.exe'
    if (Test-Path -LiteralPath $tool) {
        $ErrorActionPreference = 'SilentlyContinue'
        & $tool /Query /TN $task 2>&1 | Out-Null
        if ($LASTEXITCODE -eq 0) {
            & $tool /Delete /TN $task /F 2>&1 | Out-Null
            # Under SilentlyContinue even a throw is silent.
            $ErrorActionPreference = 'Stop'
            if ($LASTEXITCODE -ne 0) { throw "Windows did not delete the task $task." }
        }
    }
}

# 2. What opens folders, disks and This PC, and all entries for the right mouse button.
Say 'Giving folders and drives back to Explorer...'
Step 'Folders and menus' {
    foreach ($c in (Below $classes)) {
        if ($c -like 'TirreX*') { Drop-Key "$classes\$c"; continue }
        if ($c -in 'Local Settings', 'CLSID', 'SystemFileAssociations', 'Applications') { continue }
        Step $c { Clean-Shell "$classes\$c" }
    }
    Clean-Shell "$classes\Directory\Background"
    foreach ($group in 'CLSID', 'SystemFileAssociations') {
        foreach ($c in (Below "$classes\$group")) { Step $c { Clean-Shell "$classes\$group\$c" } }
    }
    foreach ($c in (Below "$classes\Applications")) { if ($c -like 'TirreX*') { Drop-Key "$classes\Applications\$c" } }
    Prune "$classes\Applications"
}
Step 'Icons' {
    $desk = 'Software\Microsoft\Windows\CurrentVersion\Explorer\CLSID'
    $all = @("$classes\Directory", "$classes\Folder", "$classes\Drive")
    foreach ($c in (Below $desk)) { $all += "$desk\$c" }
    foreach ($i in $all) {
        $key = "$i\DefaultIcon"
        foreach ($name in '', 'empty', 'full') {
            $before = Text $key "TirreX.before.$name"
            if ((Text $key $name) -match $ours) {
                if ($before) {
                    $k = $user.OpenSubKey($key, $true); $k.SetValue($name, $before); $k.Close(); $script:done++
                } else { Drop-Value $key $name }
            }
            Drop-Value $key "TirreX.before.$name"
        }
        Prune $key
    }
}
Step 'The short menu of Windows 11' {
    # The whole menu at once: only if TirreX has switched it on.
    $menu = "$classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}"
    if ($null -ne (Text $menu 'TirreX')) { Drop-Key $menu; Prune "$classes\CLSID" }
}

# 3. Archives.
Say 'Giving archives back...'
$lists = 'Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts'
foreach ($e in '.zip', '.7z', '.rar', '.tar', '.gz', '.tgz', '.xz', '.txz', '.zst', '.tzst', '.bz2', '.tbz', '.tbz2') {
    Step $e {
        $key = "$classes\$e"
        if ((Text $key '') -like 'TirreX*') {
            $before = Text $key 'TirreX.before'
            $there = $false
            if ($before -and $before -notlike 'TirreX*') {
                foreach ($r in $user, [Microsoft.Win32.Registry]::LocalMachine) {
                    $c = $r.OpenSubKey("$classes\$before")
                    if ($null -ne $c) { $c.Close(); $there = $true }
                }
            }
            if ($there) {
                # The program that had it before is still there.
                $k = $user.OpenSubKey($key, $true); $k.SetValue('', $before); $k.Close(); $script:done++
            } else { Drop-Value $key '' }
        }
        Drop-Value $key 'TirreX.before'
        Drop-Value "$key\OpenWithProgids" 'TirreX.Archive'
        Prune "$key\OpenWithProgids"
        Prune $key
        Drop-Value "$lists\$e\OpenWithProgids" 'TirreX.Archive'
        # A choice for a program that is gone. Without it Windows takes its own again.
        foreach ($c in 'UserChoice', 'UserChoiceLatest') {
            $id = Text "$lists\$e\$c" 'ProgId'
            if ($null -eq $id) { $id = Text "$lists\$e\$c\ProgId" 'ProgId' }
            if ($id -match '(?i)TirreX') {
                # Windows lets nobody write into it, but the user may take it away: from the inside out, without opening it to write.
                foreach ($n in (Below "$lists\$e\$c")) { $user.DeleteSubKey("$lists\$e\$c\$n", $false) }
                $user.DeleteSubKey("$lists\$e\$c", $false)
                $script:done++
            }
        }
        $open = $user.OpenSubKey("$lists\$e\OpenWithList", $true)
        if ($null -ne $open) {
            try {
                foreach ($n in $open.GetValueNames()) {
                    if ($n.Length -eq 1 -and [string]$open.GetValue($n) -like 'TirreX*') {
                        $order = [string]$open.GetValue('MRUList', '')
                        $open.SetValue('MRUList', $order.Replace($n, ''))
                        $open.DeleteValue($n, $false)
                        $script:done++
                    }
                }
            } finally { $open.Close() }
        }
    }
}

# 4. Everything else Windows has noted.
Say 'Removing what is left in the registry...'
Step 'Registry' {
    Drop-Value 'Software\RegisteredApplications' 'TirreX'
    Drop-Key 'Software\TirreX'
    Drop-Key 'Software\Microsoft\Windows\CurrentVersion\Uninstall\TirreX'
    Drop-Value 'Software\Microsoft\Windows\CurrentVersion\Run' 'TirreX'
    Drop-Value 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run' 'TirreX'
    foreach ($p in "$classes\Local Settings\Software\Microsoft\Windows\Shell\MuiCache", 'Software\Microsoft\Windows\CurrentVersion\ApplicationAssociationToasts') {
        $k = $user.OpenSubKey($p, $true)
        if ($null -eq $k) { continue }
        try { foreach ($n in $k.GetValueNames()) { if ($n -match '(?i)(\\TirreX[^\\]*\.exe\.|^TirreX\.|\\TirreX[^\\]*\.exe_)') { $k.DeleteValue($n, $false); $script:done++ } } } finally { $k.Close() }
    }
}

# 5. The status line of Claude Code, if TirreX was connected to it.
$data = Join-Path $env:LOCALAPPDATA 'TirreX'
Step 'Claude Code' {
    $dir = $env:CLAUDE_CONFIG_DIR
    if (-not $dir) { $dir = Join-Path $env:USERPROFILE '.claude' }
    $file = Join-Path $dir 'settings.json'
    if ((Test-Path -LiteralPath $file) -and [IO.File]::ReadAllText($file).Contains('--claude-statusline')) {
        $json = [IO.File]::ReadAllText($file) | ConvertFrom-Json
        if ([string]$json.statusLine.command -like '*TirreX*--claude-statusline*') {
            $old = Join-Path $data 'claude-line.txt'
            if (Test-Path -LiteralPath $old) { $json.statusLine.command = [IO.File]::ReadAllText($old) } else { $json.PSObject.Properties.Remove('statusLine') }
            [IO.File]::WriteAllText($file, (ConvertTo-Json $json -Depth 100))
            $script:done++
        }
    }
    $kept = Join-Path $dir 'settings.json.before-tirrex'
    if (Test-Path -LiteralPath $kept) { Remove-Item -LiteralPath $kept -Force }
}

# 6. Shortcuts that lead to TirreX, wherever its file was.
Say 'Removing shortcuts...'
Step 'Shortcuts' {
    # These names are ours. Others that begin like them are only taken when they lead to the program.
    $names = 'TirreX', 'TirreX Files', 'TirreX Archives', 'TirreX Tasks', 'TirreX Cleaner'
    $link = New-Object -ComObject WScript.Shell
    $places = [Environment]::GetFolderPath('Programs'), [Environment]::GetFolderPath('Startup'), [Environment]::GetFolderPath('Desktop'),
        (Join-Path $env:APPDATA 'Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar')
    foreach ($p in $places) {
        if (-not $p -or -not (Test-Path -LiteralPath $p)) { continue }
        foreach ($f in @(Get-ChildItem -LiteralPath $p -Filter 'TirreX*.lnk' -ErrorAction SilentlyContinue)) {
            if ($names -contains $f.BaseName -or $link.CreateShortcut($f.FullName).TargetPath -match $ours) { Remove-Item -LiteralPath $f.FullName -Force; $script:done++ }
        }
    }
}

# 7. The taskbar, and Explorer, which reads all of this when it starts.
Say 'Restarting Explorer...'
Step 'Explorer' {
    $note = Join-Path $data 'taskbar.txt'
    $hidden = Test-Path -LiteralPath $note
    $before = 2
    if ($hidden) { $n = 0; if ([int]::TryParse([IO.File]::ReadAllText($note).Trim(), [ref]$n)) { $before = $n } }
    $me = (Get-Process -Id $PID).SessionId
    $shell = { @(Get-Process -Name explorer -ErrorAction SilentlyContinue | Where-Object { $_.SessionId -eq $me }) }
    foreach ($p in (& $shell)) { try { $p.Kill(); [void]$p.WaitForExit(5000) } catch { } }
    if ($hidden -and ($before -band 1) -eq 0) {
        # TirreX had set it to hide itself, and could not take that back.
        $k = $user.OpenSubKey('Software\Microsoft\Windows\CurrentVersion\Explorer\StuckRects3', $true)
        if ($null -ne $k) {
            try {
                $b = [byte[]]$k.GetValue('Settings')
                if ($b -and $b.Length -gt 8 -and ($b[8] -band 1)) { $b[8] = $b[8] -band 0xFE; $k.SetValue('Settings', $b, 'Binary'); $script:done++ }
            } finally { $k.Close() }
        }
    }
    # Windows mostly starts it again by itself.
    for ($i = 0; $i -lt 15 -and (& $shell).Count -eq 0; $i++) { Start-Sleep -Milliseconds 200 }
    if ((& $shell).Count -eq 0) { Start-Process (Join-Path $env:SystemRoot 'explorer.exe') }
}

# 8. The files, last: the notes above were in them.
Say 'Deleting the program...'
Step 'Files' {
    foreach ($d in (Join-Path $env:LOCALAPPDATA 'Programs\TirreX'), $data, (Join-Path ([IO.Path]::GetTempPath()) 'TirreX')) {
        for ($i = 0; $i -lt 10 -and (Test-Path -LiteralPath $d); $i++) {
            try { Remove-Item -LiteralPath $d -Recurse -Force -ErrorAction Stop; $script:done++ } catch { Start-Sleep -Milliseconds 400 }
        }
        if (Test-Path -LiteralPath $d) { throw "$d could not be deleted. Restart the computer and start this again." }
    }
}

# 9. Look whether it is true.
$left = @()
foreach ($c in 'Directory', 'Drive', 'Folder', 'CLSID\{20D04FE0-3AEA-1069-A2D8-08002B30309D}', 'CLSID\{645FF040-5081-101B-9F08-00AA002F954E}') {
    if ((Text "$classes\$c\shell" '') -like 'TirreX*') { $left += $c }
}
if ((Text "$classes\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}\shell\opennewwindow\command" '') -match $ours) { $left += 'New windows of Explorer' }
Write-Host ''
if ($script:failed.Count -eq 0 -and $left.Count -eq 0) {
    if ($script:done -eq 0) { Say 'Nothing of TirreX was left. Windows has its own settings.' 'Green' }
    else { Say "Done. Folders open in Windows Explorer again. $($script:done) entries were put right." 'Green' }
    Say 'If an archive asks what to open it with, choose File Explorer and Always.'
    exit 0
}
Say 'Not everything could be put right:' 'Yellow'
foreach ($f in $script:failed) { Say $f 'Yellow' }
foreach ($f in $left) { Say "$f still belongs to TirreX" 'Yellow' }
exit 1
