# Fint Launcher — portable package

This package carries the ready-to-run Fint Launcher for use on another Windows 11
laptop. Fint Launcher is created and maintained by Abbas Ali; its source is
published on GitHub under the MIT License.

## Install

1. Copy the ZIP to the other laptop and extract it anywhere.
2. Run `Install.cmd`.
3. By default files go to `%LOCALAPPDATA%\Fint Launcher`.
   To choose another folder:
   `Install.cmd -InstallDir "D:\Apps\Fint Launcher"`
4. To add a Start Menu entry, run:
   `Install.cmd -CreateStartMenuShortcut`
   Then confirm when asked. If an entry with that name already belongs to something else, it is left untouched.

No administrator privileges are required. If the chosen folder cannot be written to with your account, setup stops with a message.

## Start at sign-in

Setup does not add a sign-in entry. To start Fint Launcher when you sign in, open the launcher and press **Ctrl+S**, then confirm. Press Ctrl+S again and confirm to turn it off.

## If Windows warns about the downloaded ZIP

This package is not code-signed. If Windows marks the ZIP as blocked or shows SmartScreen, verify the SHA256 hash from the sender, then right-click the ZIP, choose **Properties**, then **Unblock** and **Apply** before extracting. This changes only that downloaded file.

## Uninstall

Run `Uninstall.ps1` to remove only the Start Menu entry this package created. The install folder is kept so no personal files are removed; delete it yourself if you want.

## What this package does not do

It does not change Windows settings, user settings, machine policy, or any startup behavior outside the launcher’s own confirmed Ctrl+S option.
