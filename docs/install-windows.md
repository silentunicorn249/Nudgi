# Install or update Nudgi on Windows

Use 64-bit Windows and your regular Windows account. An update closes Nudgi and starts a fresh work timer. Your saved timings, shortcuts and appearance carry over. The installer uses the existing Nudgi install folder or defaults to `%LOCALAPPDATA%\Nudgi`.

## Install a package

If you already have a `Nudgi_*_x64-setup.exe` from the requested build, run this from the repository root. Pass the exact path to that installer.

```powershell
.\scripts\install-windows.ps1 -InstallerPath 'C:\path\to\Nudgi_0.1.0_x64-setup.exe'
```

The script runs the per-user installer silently, checks the installed version and launches Nudgi. You can also open the installer directly for the setup wizard.

## Build and install from this checkout

Install Node.js 22.12 or later, Rust, and the Tauri prerequisites. From the repository root, run the command for the toolchain available on the machine. See the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

| Toolchain | Command |
| --- | --- |
| Visual Studio C++ Build Tools (MSVC) | `.\scripts\install-windows.ps1` |
| MinGW-w64 (GNU, used on this workstation) | `.\scripts\install-windows.ps1 -Gnu` |

For GNU, install the Rust toolchain with `rustup toolchain install stable-x86_64-pc-windows-gnu`. Put the MinGW-w64 `bin` folder on the current shell's `PATH` so it can find `x86_64-w64-mingw32-gcc.exe`, `windres.exe` and `dlltool.exe`. The script resolves the Rust linker and locates MinGW's helper files. For MSVC, the script uses `stable-x86_64-pc-windows-msvc`.

Run `npm ci` first if dependencies changed since your last build. Add `-BuildOnly` if you only want the package. The script prints its exact path under `target\<toolchain target>\release\bundle\nsis`. A build from scratch can take several minutes.

## Verify the update

The successful install ends with `Installed and running` and prints the executable path and process ID. If the installer is in the build output folder, the script also checks the installed executable against the build, accounting for the NSIS marker that Tauri adds during packaging. The displayed app version can stay the same between local builds.

To check the untimed break reminder, shorten the work countdown by editing it to `0:05`, then leave the break reminder unanswered for one configured break duration. On return, confirm the dialog offers **Start work session**, **Start break**, and the configured extension.

If setup reports that it cannot close Nudgi, select **Quit** from the Nudgi tray icon and rerun the same install command.
