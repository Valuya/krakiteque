# Installs (or updates) Label Station for the current Windows user. No
# administrator rights needed. In PowerShell:
#   irm https://raw.githubusercontent.com/Valuya/label-station/main/install/install.ps1 | iex
$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$repo = 'Valuya/label-station'
$asset = 'label-station-windows-x86_64.exe'
$dir = Join-Path $env:LOCALAPPDATA 'Programs\LabelStation'
$exe = Join-Path $dir 'label-station.exe'
New-Item -ItemType Directory -Force -Path $dir | Out-Null

# An update replaces the program: it must not be running.
Get-Process -Name 'label-station' -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 300

$ProgressPreference = 'SilentlyContinue'
Invoke-WebRequest -Uri "https://github.com/$repo/releases/latest/download/$asset" -OutFile "$exe.new" -UseBasicParsing
Move-Item -Force "$exe.new" $exe

# Shortcuts: desktop and Start menu.
$shell = New-Object -ComObject WScript.Shell
foreach ($folder in @([Environment]::GetFolderPath('Desktop'), [Environment]::GetFolderPath('Programs'))) {
    $shortcut = $shell.CreateShortcut((Join-Path $folder 'Etiquettes produits.lnk'))
    $shortcut.TargetPath = $exe
    $shortcut.WorkingDirectory = $dir
    $shortcut.Description = 'Scanner un produit, imprimer son etiquette'
    $shortcut.Save()
}

Write-Host "Label Station installed in $dir"
Start-Process $exe
