# Installs (or updates) Krakiteque for the current Windows user. No
# administrator rights needed. In PowerShell:
#   irm https://raw.githubusercontent.com/Valuya/krakiteque/main/install/install.ps1 | iex
$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$repo = 'Valuya/krakiteque'
$asset = 'krakiteque-windows-x86_64.exe'
$dir = Join-Path $env:LOCALAPPDATA 'Programs\Krakiteque'
$exe = Join-Path $dir 'krakiteque.exe'
New-Item -ItemType Directory -Force -Path $dir | Out-Null

# An update replaces the program: it must not be running.
Get-Process -Name 'krakiteque' -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 300

$ProgressPreference = 'SilentlyContinue'
Invoke-WebRequest -Uri "https://github.com/$repo/releases/latest/download/$asset" -OutFile "$exe.new" -UseBasicParsing
Move-Item -Force "$exe.new" $exe

# Shortcuts: desktop and Start menu.
$shell = New-Object -ComObject WScript.Shell
foreach ($folder in @([Environment]::GetFolderPath('Desktop'), [Environment]::GetFolderPath('Programs'))) {
    $shortcut = $shell.CreateShortcut((Join-Path $folder 'Krakiteque.lnk'))
    $shortcut.TargetPath = $exe
    $shortcut.WorkingDirectory = $dir
    $shortcut.Description = 'Scanner un produit, imprimer son etiquette'
    $shortcut.Save()
}

Write-Host "Krakiteque installed in $dir"
Start-Process $exe
