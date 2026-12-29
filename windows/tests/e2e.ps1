# Installs the release build the way a person would, drives it through the
# real shell, then removes it.

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes

$build = Join-Path $PSScriptRoot '..\target\release\sweep.exe'
$installed = Join-Path $env:LOCALAPPDATA 'Programs\Sweep\sweep.exe'
$menu = 'HKCU:\Software\Classes\Directory\shell\Sweep'
$app = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Sweep'
$class = 'Software\Classes\CLSID\{0292EE93-9756-4A1D-A332-C58B53E6B39A}'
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

# Accepts the dialog a process is showing, as pressing Enter would.
function Confirm-Dialog($process) {
    Wait-Until { $keys.AppActivate($process.Id) } 'the dialog never took focus'
    Start-Sleep -Milliseconds 500
    $keys.SendKeys('{ENTER}')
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
Assert ((Get-ItemProperty $app).DisplayName -eq 'Sweep') 'the Apps entry is missing'

# CI runs elevated, and elevated processes ignore per-user COM classes, so
# mirror ours machine-wide while the test runs. This fails harmlessly otherwise.
cmd /c "reg copy `"HKCU\$class`" `"HKLM\$class`" /s /f >nul 2>&1"

Write-Host 'Previewing'
$folder = New-Clutter
$preview = Start-Process $installed "--dry-run `"$folder`"" -PassThru
Wait-Dialog $preview 'Sweep would move 3 items'
Confirm-Dialog $preview
$preview.WaitForExit()
Assert ((Get-Count $folder) -eq 3) 'the preview moved something'

Write-Host 'Sweeping from the right-click menu'
$parent = (New-Object -ComObject Shell.Application).NameSpace((Split-Path $folder))
$parent.ParseName((Split-Path $folder -Leaf)).InvokeVerb('Sweep')
Wait-Until { (Get-Count $folder) -eq 0 } 'the menu item did not empty the folder'
Assert (Test-Path $folder) 'the folder itself was removed'

Write-Host 'Undoing it in File Explorer'
Start-Process explorer.exe $folder
# A new window can take a moment to accept keys, so press again until it lands.
Wait-Until {
    if ($keys.AppActivate((Split-Path $folder -Leaf))) {
        $keys.SendKeys('^z')
        Start-Sleep -Seconds 2
    }
    (Get-Count $folder) -eq 3
} 'Ctrl+Z in Explorer did not bring the items back'

Write-Host 'Uninstalling'
cmd /c "reg delete `"HKLM\$class`" /f >nul 2>&1"
Start-Process $installed '--uninstall' -Wait
Assert (-not (Test-Path $menu)) 'the menu entry was left behind'
Assert (-not (Test-Path $app)) 'the Apps entry was left behind'
Assert (-not (Test-Path (Split-Path $installed))) 'the install folder was left behind'

Write-Host 'All good.'
