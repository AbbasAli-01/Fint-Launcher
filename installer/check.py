"""Dependency-free static checks for the Fint Launcher installer.

Run from anywhere: python installer/check.py
"""

from pathlib import Path
import hashlib
import re
import zipfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent

BUILD = (HERE / "Build-Installer.ps1").read_text(encoding="utf-8")
INSTALL = (HERE / "Install.ps1").read_text(encoding="utf-8")
UNINSTALL = (HERE / "Uninstall.ps1").read_text(encoding="utf-8")
CMD = (HERE / "Install.cmd").read_text(encoding="utf-8")

failures = []

for name, text in (("Build-Installer.ps1", BUILD), ("Install.ps1", INSTALL), ("Uninstall.ps1", UNINSTALL), ("Install.cmd", CMD)):
    if re.search(r"[A-Za-z]:\\Users\\|New folder|Mocha Launcher", text):
        failures.append(f"{name} contains a hard-coded old/user path")

forbidden = re.compile(
    r"(?i)(schtasks|Register-ScheduledTask|New-Service|Set-Service|Remove-Service|"
    r"setx|\[Environment\]::SetEnvironmentVariable|New-ItemProperty|Set-ItemProperty|"
    r"Remove-ItemProperty|reg\s+(add|delete)|HKLM|HKCU:\\Software|ProgramFiles|"
    r"all.users|Invoke-WebRequest|Invoke-RestMethod|WebClient|HttpClient|TcpClient|"
    r"Start-Process|winget|choco|cargo|rustc|msbuild|dotnet|runas|elevat)"
)
for name, text in (("Install.ps1", INSTALL), ("Uninstall.ps1", UNINSTALL), ("Install.cmd", CMD)):
    if forbidden.search(text):
        failures.append(f"{name} contains a forbidden operation")

if "https://timestamp.digicert.com" not in BUILD:
    failures.append("Build script does not use an HTTPS timestamp server")
if "http://timestamp.digicert.com" in BUILD:
    failures.append("Build script still has an HTTP timestamp server")
if r"^[0-9A-Fa-f]{40}$" not in BUILD:
    failures.append("Build script does not validate the certificate thumbprint")
if r"^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$" not in BUILD:
    failures.append("Build script does not validate the package version")

if "Unsafe file name in checksum list" not in INSTALL:
    failures.append("Install script does not reject unsafe checksum names")
if "Duplicate checksum entry" not in INSTALL:
    failures.append("Install script does not reject duplicate checksum entries")
if INSTALL.count("ReparsePoint") < 2:
    failures.append("Install script does not guard both source and destination links")
if "Remove-Item -LiteralPath $destination -Force" not in INSTALL:
    failures.append("Install script overwrites existing files in place instead of replacing them")

zip_path = HERE / "Fint-Launcher-Portable-v0.1.0.zip"
if zip_path.exists():
    expected = {
        "fint-launcher.exe", "LICENSE", "README.md", "THIRD_PARTY_NOTICES.md",
        "INSTALL.md", "VERSION.txt", "Install.ps1", "Install.cmd",
        "Uninstall.ps1", "SHA256SUMS.txt",
    }
    with zipfile.ZipFile(zip_path) as zf:
        names = set(zf.namelist())
        if names != expected:
            failures.append(f"ZIP contents mismatch: {sorted(names ^ expected)}")
        sums = {}
        for line in zf.read("SHA256SUMS.txt").decode("utf-8").splitlines():
            match = re.match(r"^([0-9a-fA-F]{64})\s+\*(.+)$", line)
            if match:
                sums[match.group(2)] = match.group(1).lower()
        for name, expected_hash in sums.items():
            actual = hashlib.sha256(zf.read(name)).hexdigest()
            if actual != expected_hash:
                failures.append(f"ZIP hash mismatch for {name}")
else:
    failures.append("Installer ZIP is missing")

if failures:
    print("FAIL")
    for failure in failures:
        print(" -", failure)
    raise SystemExit(1)

print("PASS: installer static security checks and ZIP hashes look valid.")
