# Installs the release build the way a person would, drives it through the
# real shell, then removes it.

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type -Namespace Native -Name Mouse -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint x, uint y, uint data, UIntPtr extra);
'@

$build = Join-Path $PSScriptRoot '..\target\release\sweep.exe'
$installed = Join-Path $env:LOCALAPPDATA 'Programs\Sweep\sweep.exe'
$menu = 'HKCU:\Software\Classes\Directory\shell\Sweep'
$duplicatesMenu = 'HKCU:\Software\Classes\*\shell\SweepDuplicates'
$app = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Sweep'
$classes = '{0292EE93-9756-4A1D-A332-C58B53E6B39A}', '{F98D4415-1C6D-455E-B0AF-672B51E28356}' |
    ForEach-Object { "Software\Classes\CLSID\$_" }
$shell = New-Object -ComObject Shell.Application
$keys = New-Object -ComObject WScript.Shell

function Assert([bool]$condition, [string]$message) {
    if (-not $condition) { throw $message }
}

function Wait-Until([scriptblock]$condition, [string]$message) {
    $deadline = (Get-Date).AddSeconds(30)
    while (-not (& $condition)) {
        if ((Get-Date) -gt $deadline) { throw "Timed out: $message" }
        Start-Sleep -Milliseconds 200
    }
}

function New-Clutter {
    $folder = New-Item -ItemType Directory (Join-Path $env:TEMP "sweep-$([guid]::NewGuid())")
    Set-Content (Join-Path $folder 'a.txt') 'x'
    Set-Content (Join-Path $folder 'b.txt') 'x'
    New-Item -ItemType Directory (Join-Path $folder 'nested\deep') | Out-Null
    $folder.FullName
}

# One picture three times over, and a file with no copies.
function New-Album {
    $album = New-Item -ItemType Directory (Join-Path $env:TEMP "sweep-$([guid]::NewGuid())")
    $photo = Join-Path $album 'photo.jpg'
    Set-Content $photo 'the same picture'
    Set-Content (Join-Path $album 'notes.txt') 'one of a kind'
    New-Item -ItemType Directory (Join-Path $album 'backup') | Out-Null
    Start-Sleep -Milliseconds 100
    Copy-Item $photo (Join-Path $album 'photo (1).jpg')
    Copy-Item $photo (Join-Path $album 'backup\photo.jpg')
    $album.FullName
}

function Get-Count([string]$folder) {
    @(Get-ChildItem -LiteralPath $folder -Force).Count
}

# Everything on the dialog a process is showing: its text and its buttons.
function Get-Parts($process) {
    try {
        $process.Refresh()
        $window = [Windows.Automation.AutomationElement]::FromHandle($process.MainWindowHandle)
        $window.FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition)
    } catch {
        @()
    }
}

function Wait-Dialog($process, [string]$saying) {
    Wait-Until { @(Get-Parts $process | Where-Object { $_.Current.Name -like $saying }).Count -gt 0 } "no dialog saying '$saying'"
}

# The dialog Sweep shows when it was started from the right-click menu.
function Wait-Review([string]$saying) {
    Wait-Until {
        $script:review = Get-Process sweep -ErrorAction SilentlyContinue |
            Where-Object { $_.MainWindowHandle -ne 0 } |
            Select-Object -First 1
        $null -ne $script:review
    } 'the menu item showed no dialog'
    Wait-Dialog $script:review $saying
    $script:review
}

# Accepts the dialog a process is showing, as pressing Enter would.
function Confirm-Dialog($process) {
    Wait-Until { $keys.AppActivate($process.Id) } 'the dialog never took focus'
    Start-Sleep -Milliseconds 500
    $keys.SendKeys('{ENTER}')
}

# Clicks inside the Explorer window showing a folder, as a person would before
# pressing a key there. A window brought forward any other way can leave the
# keyboard on its frame instead of its file list.
function Select-Explorer([string]$folder) {
    $window = $shell.Windows() |
        Where-Object { $_.Document.Folder.Self.Path -eq $folder } |
        Select-Object -First 1
    if (-not $window) { return $false }

    [void]$keys.AppActivate((Split-Path $folder -Leaf))
    [void][Native.Mouse]::SetCursorPos($window.Left + $window.Width * 0.6, $window.Top + $window.Height * 0.7)
    [Native.Mouse]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero)
    [Native.Mouse]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
    $true
}

Write-Host 'Installing from the dialog'
$setup = Start-Process $build -PassThru
Wait-Dialog $setup 'Add *Move contents to Recycle Bin* to the right-click menu?'
Confirm-Dialog $setup
Wait-Dialog $setup 'Sweep is ready'
Confirm-Dialog $setup
$setup.WaitForExit()
Assert (Test-Path $installed) 'the exe was not copied into place'
Assert ((Get-Item $menu).GetValue('') -eq 'Move contents to Recycle Bin') 'the menu entry is missing'
Assert ((Get-Item -LiteralPath $duplicatesMenu).GetValue('') -eq 'Move duplicates to Recycle Bin') 'the duplicates entry is missing'
Assert ((Get-ItemProperty $app).DisplayName -eq 'Sweep') 'the Apps entry is missing'

# CI runs elevated, and elevated processes ignore per-user COM classes, so
# mirror ours machine-wide while the test runs. This fails harmlessly otherwise.
$classes | ForEach-Object { cmd /c "reg copy `"HKCU\$_`" `"HKLM\$_`" /s /f >nul 2>&1" }

Write-Host 'Previewing'
$folder = New-Clutter
$preview = Start-Process $installed "--dry-run `"$folder`"" -PassThru
Wait-Dialog $preview 'Sweep would move 3 items (*)'
Confirm-Dialog $preview
$preview.WaitForExit()
Assert ((Get-Count $folder) -eq 3) 'the preview moved something'

Write-Host 'Sweeping from the right-click menu'
$shell.NameSpace((Split-Path $folder)).ParseName((Split-Path $folder -Leaf)).InvokeVerb('Sweep')
Wait-Until { (Get-Count $folder) -eq 0 } 'the menu item did not empty the folder'
Assert (Test-Path $folder) 'the folder itself was removed'

Write-Host 'Undoing it in File Explorer'
Start-Process explorer.exe $folder
# A new window can take a moment to appear, so try again until it lands.
Wait-Until {
    if (Select-Explorer $folder) {
        $keys.SendKeys('^z')
        Start-Sleep -Seconds 2
    }
    (Get-Count $folder) -eq 3
} 'Ctrl+Z in Explorer did not bring the items back'

Write-Host 'Previewing duplicates'
$album = New-Album
$preview = Start-Process $installed "--duplicates --dry-run `"$album`"" -PassThru
Wait-Dialog $preview 'Sweep would move 2 duplicates (*)'
Confirm-Dialog $preview
$preview.WaitForExit()
Assert (Test-Path (Join-Path $album 'backup\photo.jpg')) 'the preview moved something'

Write-Host 'Moving duplicates among selected files'
$photos = $shell.NameSpace($album).Items()
$photos.Filter(0x40, 'photo*')
$photos.InvokeVerbEx('SweepDuplicates')
Confirm-Dialog (Wait-Review 'Move 1 duplicate to the Recycle Bin?')
Wait-Until { -not (Test-Path (Join-Path $album 'photo (1).jpg')) } 'the newer copy was not moved'
Assert (Test-Path (Join-Path $album 'photo.jpg')) 'the first copy was moved'
Assert (Test-Path (Join-Path $album 'backup\photo.jpg')) 'a file outside the selection was moved'

Write-Host 'Moving duplicates inside a selected folder'
Wait-Until { -not (Get-Process sweep -ErrorAction SilentlyContinue) } 'the last sweep never finished'
$shell.NameSpace((Split-Path $album)).ParseName((Split-Path $album -Leaf)).InvokeVerb('SweepDuplicates')
Confirm-Dialog (Wait-Review 'Move 1 duplicate to the Recycle Bin?')
Wait-Until { -not (Test-Path (Join-Path $album 'backup\photo.jpg')) } 'the copy in the subfolder was not moved'
Assert (Test-Path (Join-Path $album 'backup')) 'the subfolder itself was removed'
Assert ((Get-Count $album) -eq 3) 'something else was moved'

Write-Host 'Uninstalling'
$classes | ForEach-Object { cmd /c "reg delete `"HKLM\$_`" /f >nul 2>&1" }
Start-Process $installed '--uninstall' -Wait
Assert (-not (Test-Path $menu)) 'the menu entry was left behind'
Assert (-not (Test-Path -LiteralPath $duplicatesMenu)) 'the duplicates entry was left behind'
Assert (-not (Test-Path $app)) 'the Apps entry was left behind'
Assert (-not (Test-Path (Split-Path $installed))) 'the install folder was left behind'

Write-Host 'All good.'
