param(
    [string]$StartMenuDir,
    [string]$InstallDir
)

$ErrorActionPreference = 'Stop'

if ([string]::IsNullOrWhiteSpace($StartMenuDir)) {
    $StartMenuDir = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs'
}
$StartMenuDir = [System.IO.Path]::GetFullPath($StartMenuDir)

if ([string]::IsNullOrWhiteSpace($InstallDir)) {
    $InstallDir = Join-Path $env:LOCALAPPDATA 'Fint Launcher'
}
$InstallDir = [System.IO.Path]::GetFullPath($InstallDir)

$link = Join-Path $StartMenuDir 'Fint Launcher.lnk'
$marker = 'Fint Launcher (managed by this app)'

if (-not (Test-Path -LiteralPath $link)) {
    Write-Host 'No Start Menu shortcut to remove.'
    Write-Host "Install folder kept: $InstallDir"
    return
}

$shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
$isManaged = ($shortcut.Description -eq $marker) -and
             ([string]::IsNullOrEmpty($shortcut.Arguments)) -and
             (-not [string]::IsNullOrWhiteSpace($shortcut.TargetPath)) -and
             ([System.IO.Path]::GetFileName($shortcut.TargetPath) -eq 'fint-launcher.exe')

if ($isManaged) {
    $keptFolder = Split-Path -Path $shortcut.TargetPath -Parent
    Remove-Item -LiteralPath $link -Force
    Write-Host 'Managed Start Menu shortcut removed.'
    Write-Host "Install folder kept: $keptFolder"
} else {
    Write-Host 'That shortcut is not the managed one. It was left untouched.'
    Write-Host "Install folder kept: $InstallDir"
}
