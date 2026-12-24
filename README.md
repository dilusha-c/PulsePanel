# PulsePanel

A Rust performance monitor for Windows with customizable overlays, a desktop widget, and a system tray menu.

Displays CPU/GPU usage, clocks, temperature, power, memory, available fan sensors, and game FPS. Available readings depend on hardware and driver support.

## Run

Install Rust and the .NET SDK, then run PowerShell in this folder:

```powershell
.\run.ps1
```

The launcher builds the bundled sensor helper and application and requests administrator access for hardware sensors.

Ctrl+Alt+O toggles the overlay. Right-click the tray icon to show Settings or exit.

Bundled third-party components and their licenses are in `third-party`.
