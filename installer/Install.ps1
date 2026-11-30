param(
    [string]$InstallDir,
    [string]$StartMenuDir,
    [switch]$CreateStartMenuShortcut
)

$ErrorActionPreference = 'Stop'
$packageRoot = $PSScriptRoot

if ([string]::IsNullOrWhiteSpace($InstallDir)) {
    $InstallDir = Join-Path $env:LOCALAPPDATA 'Fint Launcher'
}
$InstallDir = [System.IO.Path]::GetFullPath($InstallDir)

if ([string]::IsNullOrWhiteSpace($StartMenuDir)) {
    $StartMenuDir = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs'
}
$StartMenuDir = [System.IO.Path]::GetFullPath($StartMenuDir)

$checksumPath = Join-Path $packageRoot 'SHA256SUMS.txt'
if (-not (Test-Path -LiteralPath $checksumPath -PathType Leaf)) {
    throw 'Checksum list is missing from this package.'
}

$expected = @{}
foreach ($line in (Get-Content -LiteralPath $checksumPath)) {
    if ($line -match '^([0-9a-fA-F]{64})\s+\*(.+)$') {
        $hash = $Matches[1].ToLowerInvariant()
        $name = $Matches[2].Trim()
        if ($name -notmatch '^[A-Za-z0-9._-]+$') {
            throw "Unsafe file name in checksum list: $name"
        }
        if ($expected.ContainsKey($name)) {
            throw "Duplicate checksum entry for $name"
        }
        $expected[$name] = $hash
    }
}
if ($expected.Count -eq 0) {
    throw 'Checksum list has no entries.'
}

function Get-FileSha256([string]$path) {
    return (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Confirm-Action([string]$message) {
    Write-Host "$message [y/N]"
    try {
        $answer = Read-Host
    } catch {
        return $false
    }
    return ($answer -match '^(y|yes)$')
}

$files = @()
foreach ($name in ($expected.Keys | Sort-Object)) {
    $source = Join-Path $packageRoot $name
    if (-not (Test-Path -LiteralPath $source -PathType Leaf)) {
        throw "Package file missing: $name"
    }
    $sourceItem = Get-Item -LiteralPath $source -Force
    if (($sourceItem.Attributes -band [System.IO.FileAttributes]::ReparsePoint) -ne 0) {
        throw "Refusing to copy a linked package file: $name"
    }
    if ((Get-FileSha256 $source) -ne $expected[$name]) {
        throw "Checksum mismatch for $name. Nothing was copied."
    }
    $files += [pscustomobject]@{
        Name   = $name
        Source = $source
        Hash   = $expected[$name]
    }
}

try {
    [System.IO.Directory]::CreateDirectory($InstallDir) | Out-Null
} catch {
    throw "Cannot use install folder '$InstallDir'. Choose a folder your account can write to."
}

foreach ($file in $files) {
    $destination = Join-Path $InstallDir $file.Name
    if (Test-Path -LiteralPath $destination) {
        $destinationItem = Get-Item -LiteralPath $destination -Force
        if ($destinationItem.PSIsContainer) {
            throw "Cannot place file where a folder exists: $destination"
        }
        if (($destinationItem.Attributes -band [System.IO.FileAttributes]::ReparsePoint) -ne 0) {
            throw "Refusing to replace a link: $destination"
        }
        if ((Get-FileSha256 $destination) -eq $file.Hash) {
            Write-Host "Skip identical: $($file.Name)"
            continue
        }
        if (-not (Confirm-Action "Replace existing $($file.Name)?")) {
            Write-Host "Kept existing: $($file.Name)"
            continue
        }
    }
    if (Test-Path -LiteralPath $destination) {
        Remove-Item -LiteralPath $destination -Force
    }
    Copy-Item -LiteralPath $file.Source -Destination $destination -Force
    if ((Get-FileSha256 $destination) -ne $file.Hash) {
        throw "Verification failed after copying $($file.Name)."
    }
}

Write-Host "Files are in: $InstallDir"

if ($CreateStartMenuShortcut) {
    $exe = Join-Path $InstallDir 'fint-launcher.exe'
    if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) {
        Write-Host 'Executable is not present. Start Menu shortcut was not created.'
    } else {
        [System.IO.Directory]::CreateDirectory($StartMenuDir) | Out-Null
        $link = Join-Path $StartMenuDir 'Fint Launcher.lnk'
        $marker = 'Fint Launcher (managed by this app)'

        if (Test-Path -LiteralPath $link) {
            $existing = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
            $sameTarget = $false
            if (-not [string]::IsNullOrWhiteSpace($existing.TargetPath)) {
                try {
                    $sameTarget = [string]::Equals(
                        [System.IO.Path]::GetFullPath($existing.TargetPath),
                        $exe,
                        [System.StringComparison]::OrdinalIgnoreCase
                    )
                } catch {
                    $sameTarget = $false
                }
            }
            if ($sameTarget -and $existing.Description -eq $marker -and [string]::IsNullOrEmpty($existing.Arguments)) {
                Write-Host 'Start Menu entry is already the managed shortcut. No change.'
            } else {
                Write-Host 'A different shortcut uses that name. It was left untouched.'
            }
        } elseif (Confirm-Action "Create Start Menu shortcut at $link ?") {
            $shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
            $shortcut.TargetPath = $exe
            $shortcut.Arguments = ''
            $shortcut.WorkingDirectory = $InstallDir
            $shortcut.IconLocation = "$exe,0"
            $shortcut.Description = $marker
            $shortcut.Save()
            Write-Host 'Start Menu shortcut created.'
        } else {
            Write-Host 'Start Menu shortcut was not created.'
        }
    }
}

Write-Host 'Done. No program was started during setup.'
