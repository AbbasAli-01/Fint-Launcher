param(
    [string]$CertificateThumbprint
)

$ErrorActionPreference = 'Stop'

$installerRoot = $PSScriptRoot
$projectRoot = Split-Path -Path $installerRoot -Parent

$cargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
if (Test-Path -LiteralPath $cargoBin) {
    $env:PATH = "$cargoBin;$env:PATH"
}

Push-Location $projectRoot
try {
    & cargo build --release
    if ($LASTEXITCODE -ne 0) {
        throw 'Release build failed.'
    }
} finally {
    Pop-Location
}

$exePath = Join-Path $projectRoot 'target\release\fint-launcher.exe'

function Find-SignTool {
    $programFiles = ${env:ProgramFiles(x86)}
    if ([string]::IsNullOrWhiteSpace($programFiles)) {
        $programFiles = $env:ProgramFiles
    }
    if ([string]::IsNullOrWhiteSpace($programFiles)) {
        return $null
    }
    $bins = Join-Path $programFiles 'Windows Kits\10\bin'
    if (-not (Test-Path -LiteralPath $bins)) {
        return $null
    }
    foreach ($dir in (Get-ChildItem -LiteralPath $bins -Directory | Sort-Object Name -Descending)) {
        $candidate = Join-Path $dir.FullName 'x64\signtool.exe'
        if (Test-Path -LiteralPath $candidate) {
            return $candidate
        }
    }
    return $null
}

if (-not [string]::IsNullOrWhiteSpace($CertificateThumbprint)) {
    if ($CertificateThumbprint -notmatch '^[0-9A-Fa-f]{40}$') {
        throw 'Certificate thumbprint must be exactly 40 hexadecimal characters.'
    }
    $signTool = Find-SignTool
    if ([string]::IsNullOrWhiteSpace($signTool)) {
        throw 'Could not find signtool.exe in the Windows SDK.'
    }
    & $signTool sign /sha1 $CertificateThumbprint /fd SHA256 /tr https://timestamp.digicert.com /td SHA256 $exePath
    if ($LASTEXITCODE -ne 0) {
        throw 'Signing failed.'
    }
    & $signTool verify /pa $exePath
    if ($LASTEXITCODE -ne 0) {
        throw 'Signature verification failed.'
    }
    Write-Host 'Executable signed and verified.'
} else {
    Write-Host 'No certificate supplied; executable is unsigned.'
}

$manifest = Join-Path $projectRoot 'Cargo.toml'
$versionMatch = Select-String -Path $manifest -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
if (-not $versionMatch) {
    throw 'Version not found in Cargo.toml.'
}
$version = $versionMatch.Matches[0].Groups[1].Value
if ($version -notmatch '^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$') {
    throw "Unsupported version string: $version"
}
Set-Content -LiteralPath (Join-Path $installerRoot 'VERSION.txt') -Value $version

$stage = Join-Path $installerRoot 'staging'
if (Test-Path -LiteralPath $stage) {
    Remove-Item -LiteralPath $stage -Recurse -Force
}
New-Item -ItemType Directory -Path $stage | Out-Null

$payload = @(
    (Join-Path $projectRoot 'target\release\fint-launcher.exe'),
    (Join-Path $projectRoot 'LICENSE'),
    (Join-Path $projectRoot 'README.md'),
    (Join-Path $projectRoot 'THIRD_PARTY_NOTICES.md'),
    (Join-Path $installerRoot 'INSTALL.md'),
    (Join-Path $installerRoot 'VERSION.txt'),
    (Join-Path $installerRoot 'Install.ps1'),
    (Join-Path $installerRoot 'Install.cmd'),
    (Join-Path $installerRoot 'Uninstall.ps1')
)

foreach ($source in $payload) {
    if (-not (Test-Path -LiteralPath $source)) {
        throw "Package file missing: $source"
    }
    Copy-Item -LiteralPath $source -Destination (Join-Path $stage (Split-Path -Path $source -Leaf)) -Force
}

$hashLines = @()
foreach ($file in (Get-ChildItem -LiteralPath $stage -File | Sort-Object Name)) {
    $hash = (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    $hashLines += "$hash *$($file.Name)"
}
Set-Content -LiteralPath (Join-Path $stage 'SHA256SUMS.txt') -Value $hashLines

$zip = Join-Path $installerRoot "Fint-Launcher-Portable-v$version.zip"
if (Test-Path -LiteralPath $zip) {
    Remove-Item -LiteralPath $zip -Force
}
Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zip -CompressionLevel Optimal
Remove-Item -LiteralPath $stage -Recurse -Force

Write-Host "Created $zip"
