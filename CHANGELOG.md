# Changelog

All notable changes to Dockyard. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
versions follow [Semantic Versioning](https://semver.org/).

## [0.3.0] - 2026-12-04

### Added

- **Engine switcher** in *Settings → Docker Engine*:
  - It lists Docker Desktop, Colima, OrbStack, Rancher Desktop, Podman, native dockerd, and custom or remote endpoints,
    with live status.
  - Each engine can be installed, started, stopped, restarted and switched to.
  - Switching can also run `docker context use`. Ask Gordon and terminals follow the selected engine.
- **Move my data here** copies images, volumes, networks and containers between engines:
  - Images are streamed `docker save` → `docker load`, so nothing is re-downloaded.
  - Volumes are copied as tar archives, with owners and anonymous volumes kept.
  - Containers are recreated with the same names, ports, env, mounts and compose labels.
- **Engine auto-start** when Dockyard opens. Docker Desktop's engine starts **without its dashboard window**. With
  Colima or OrbStack selected, Docker Desktop isn't touched.
- **Menu bar item** (macOS): engine status, open, settings, switch engine, start, restart and stop the engine, disk
  usage, updates and quit.
- **Window behavior** (macOS):
  - Closing the window keeps Dockyard in the menu bar.
  - Optional **open at login**, which starts in the background.
  - Optional **stop the engine on quit**.
- Colima CPU, memory and disk settings, used when Dockyard starts Colima.
- A one-time "Dockyard was updated" notice after an in-app update.
- **Docs and assets:**
  - a new README;
  - [Dockyard vs Docker Desktop](docs/COMPARISON.md), with benchmarks and a feature matrix;
  - [architecture](docs/ARCHITECTURE.md) and [engines](docs/ENGINES.md) guides;
  - animated SVG artwork;
  - issue and PR templates.
- MIT license.

### Changed

- The header no longer shows a Docker Hub **Sign in** button.

### Fixed

- Linux builds with recent `libc` (vendored `xattr` 0.2.3 with `ENOATTR` mapped to `ENODATA`).

## [0.2.0] - 2026-12-04

First public release.

### Added

- **Native dashboard** in Rust and GPUI with Docker Desktop's layout: sidebar, header search, containers table and actions.
- **Containers**: compose groups, live CPU and memory with sparklines, charts, column chooser, bulk actions, and Copy `docker run`.
- **Container details**: Logs, Overview, Inspect, Bind mounts, Exec (an interactive terminal), Files, Stats and Processes tabs.
- **Smart logs**: ANSI colors, error and warning detection, filters, search highlighting, timestamps, save to file.
- **⌘K command palette** with verb commands: `restart api`, `logs db`, `stop all`, `prune images`.
- **Crash alerts**: a toast and a system notification on error exits, OOM kills and unhealthy containers.
- **Images**: update badges, pull, run, layers, inspect and clean up.
- **Volumes, Networks, Builds (build cache), Docker Hub search, Activity feed, and Disk usage with clean-up.**
- **Ask Gordon**, powered by the local Claude Code CLI, with streamed Markdown answers.
- **Themes**: Docker Dark, Docker Light, Midnight, Nord and Solarized, plus accent colors, header style, density and fonts.
- **In-app updates** from GitHub Releases.
- **Release builds** for macOS (arm64 and x86_64), Windows x64 and Linux (x64 and arm64).

[0.3.0]: https://github.com/Dipendra-creator/dockyard/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/Dipendra-creator/dockyard/releases/tag/v0.2.0
