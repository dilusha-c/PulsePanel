# PulsePanel

A Rust performance monitor for Windows with customizable overlays, a desktop widget, and a system tray menu.

Displays CPU/GPU usage, clocks, temperature, power, memory, available fan sensors, and game FPS. Available readings depend on hardware and driver support.

## Run

For normal use, open `dist/PulsePanel-Setup.exe`. It installs the application and self-contained sensor runtime, creates shortcuts and an uninstaller, and offers startup in the tray at sign-in. The startup option registers an interactive scheduled task with elevated privileges for the installing account; no password is stored. The installer requires administrator approval. PulsePanel is not code signed, so Windows may show an unknown publisher warning.

Developer builds still use the commands below. Build the installer using `installer/build.ps1` with Inno Setup 6 installed (or pass `-Compiler` with the path to ISCC.exe). Automatic startup happens at user sign-in, not before login. Only one PulsePanel instance runs per session; launching another copy shows the existing window.

Install Rust and the .NET SDK, then run PowerShell in this folder:

```powershell
.\run.ps1
```

The launcher builds the bundled sensor helper and application and requests administrator access for hardware sensors.

Ctrl+Alt+O toggles the overlay. Right-click the tray icon to show Settings or exit.
Hold Ctrl and press Q then W together to open PulsePanel from the tray. Ctrl+Q alone switches modes after a short 300 ms chord-detection delay. The app must already be running for these shortcuts to work.

## Performance profiles

Power & battery shows actual Windows mode and refresh-rate readback, transition status, and a recovery action that disables automation and re-enables NVIDIA. Battery & devices reads firmware discharge power, remaining/full/design capacity, cycle count, estimated wear, and NVIDIA's device problem code. Unavailable firmware fields show N/A. Readings refresh every 30 seconds while the diagnostics page is open; plugged-in readings do not establish battery savings. The recovery action is independent of the saved power-settings snapshot.

On HP board 8DCD, HP firmware mode control sends Performance for the Performance profile and Default/Balanced for Balanced or Efficiency. Efficiency adds the separate Windows, display, CPU boost, and NVIDIA restrictions. This is not a verified mapping to OMEN Eco. The firmware acknowledged both mode requests in a live test; independent mode readback and synchronization of OMEN's displayed selection are unavailable. Keep OMEN automatic switching off to avoid conflicting requests. Restore original settings restores Windows settings; it does not restore an unknown previous HP firmware mode.

Open Performance to configure separate charger and battery profiles. Automatic changes are off until enabled. Choose Efficiency, Balanced, or Performance, keep the current display rate or request 60/144 Hz, and choose CPU boost behavior. Unsupported display modes are rejected by Windows before switching.

Low battery can automatically select Efficiency. Ctrl+Q cycles Efficiency → Balanced → Performance and saves the chosen mode to the currently connected power-source profile. Plugged in updates Charging; unplugged updates On battery. Mode selections in the current-profile buttons and tray use the same behavior. There are no temporary overrides. Charger changes automatically select the other saved profile. Ctrl+Alt+O still toggles the overlay.

Selecting Efficiency loads a 60 Hz/boost-disabled preset; Performance loads 144 Hz/boost-enabled. Balanced keeps the current refresh rate and restores original boost behavior. You can customize charger and battery settings after choosing the preset. Temporary overrides use the complete preset. Power mode and display rate are read back before reporting success. PulsePanel registers its own executable with Windows' power-saving graphics preference before creating its renderer; this preference does not force other applications onto Intel graphics.

Original power mode, CPU boost settings, and refresh rate are saved before the first change. Restore original settings disables automation and restores that snapshot. Profiles remain applied when the app exits; use Restore first to undo them. Errors can leave a profile partially applied and are shown in Performance.

Automatic NVIDIA switching disables the NVIDIA display device in Efficiency and re-enables it in Balanced or Performance. It verifies the resulting Windows device problem code, and requires a working Intel adapter before disabling NVIDIA. This feature requires administrator access and can interrupt GPU applications or external displays. It blocks NVIDIA access but does not prove electrical power-off. Restore original settings also re-enables NVIDIA when this option is selected. Turning automatic profiles off leaves the current settings in place.

Efficiency also stops the bundled helper's GPU monitoring. HP fan control, battery charging limits, and GPU power-limit writes are not exposed because writable support has not been verified on this laptop. A standalone administrator recovery command is `powershell -File .\nvidia-device.ps1 -Enable`.

Bundled third-party components and their licenses are in `third-party`.
