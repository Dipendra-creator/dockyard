# Dockyard

A fast, native desktop dashboard for Docker, written in Rust with [GPUI](https://gpui.rs).
The layout follows Docker Desktop's (sidebar, containers table, actions), so it feels familiar, but it starts in
about a quarter of a second, uses about 100 MB of memory, and adds tools the Docker Desktop dashboard doesn't have.

> Dockyard is an independent project and is not affiliated with or endorsed by Docker, Inc.
> "Docker" is a trademark of Docker, Inc.

| | Dockyard |
|---|---|
| Startup to window | ~0.25 s |
| Memory | ~100 MB |
| Download | ~7 MB, no runtime dependencies |
| Platforms | macOS (Apple Silicon & Intel), Windows x64, Linux x64 & arm64 |

## Install

Download the latest build from [Releases](https://github.com/Dipendra-creator/dockyard/releases/latest):

| Platform | File |
|---|---|
| macOS (Apple Silicon) | `Dockyard-macos-arm64.zip` |
| macOS (Intel) | `Dockyard-macos-x86_64.zip` |
| Windows | `dockyard-windows-x86_64.zip` |
| Linux x64 / arm64 | `dockyard-linux-x86_64.tar.gz` / `dockyard-linux-arm64.tar.gz` |

- **macOS:** unzip and move `Dockyard.app` to Applications. The app isn't notarized, so the first time
  right-click it and choose **Open** (or run `xattr -dr com.apple.quarantine /Applications/Dockyard.app`).
- **Windows:** unzip and run `dockyard.exe`. SmartScreen may ask you to confirm ("More info" → "Run anyway").
- **Linux:** extract and run `./dockyard`. You need a Vulkan driver and `libxkbcommon` (preinstalled on most desktops).
  The archive includes `dockyard.desktop` and an icon for your launcher.

Dockyard updates itself: it checks GitHub Releases on launch and every 6 hours, and **Settings → Software
updates** downloads and installs a new version in one click. You can also run `dockyard --update`.

## Which engine does it use?

Dockyard is a client. It talks to the Docker Engine API directly and looks for the engine in this order:
`$DOCKER_HOST` (`unix://`, `npipe://` or `tcp://`), Docker Desktop, then Colima, OrbStack, Rancher Desktop,
rootless Docker and Podman. On Windows it uses the `\\.\pipe\docker_engine` named pipe. If the engine stops,
Dockyard reconnects automatically.

**Switching engines in the app:** *Settings → Docker Engine* lists Docker Desktop, Colima, OrbStack, Rancher Desktop
and Podman (per platform) with live status, and can **install** (via Homebrew/winget), **start**, **stop** and **use**
each one. Switching reconnects instantly; the docker CLI (`docker context use`), terminals and Ask Gordon follow along.
Any other engine (remote `tcp://` or a custom socket) can be entered by address.

**Engine without Docker Desktop's dashboard:** when Dockyard opens and your selected engine isn't running, it
starts it for you. For Docker Desktop that's `docker desktop start` with the dashboard window turned off, so you
never see Docker Desktop's UI (it still runs a small windowless helper and its own menu bar icon while its engine is
up). With Colima, OrbStack or another engine selected, Docker Desktop isn't touched at all.

**Menu bar:** on macOS Dockyard has a menu bar icon like Docker Desktop's — engine status, open Dockyard, settings,
switch engine, start/restart/stop the engine, disk usage, updates and quit. Closing the window keeps Dockyard in the
menu bar, it can open at login (starting your engine), and it can stop the engine when you quit.

**Moving your data:** each engine has its own VM, so containers, images and volumes don't carry over by themselves.
**Move my data here** copies them engine-to-engine: images are streamed (`docker save` → `docker load`, nothing is
re-downloaded, locally built images included), volume contents are copied as archives with permissions intact, and
networks and containers are recreated with the same names, ports, environment and compose labels. It can stop the
old engine's containers first (consistent database copies, no port clashes), start them on the new engine, and switch
Dockyard over. The old engine keeps its copy until you delete it.

## Features

**The Docker Desktop workflow:** containers with compose groups, live CPU/memory, charts, column chooser and
bulk actions; container details (Logs, Inspect, Bind mounts, Exec, Files, Stats); images (run, pull, layers,
inspect, clean up); volumes; build cache; Docker Hub search; settings and notifications.

**Beyond Docker Desktop:**

| | |
|---|---|
| **Ask Gordon, powered by Claude** | Chat about your containers using your local [Claude Code](https://docs.anthropic.com/en/docs/claude-code/overview) CLI. Claude can run read-only `docker` commands to investigate (optionally any command), with streamed Markdown answers |
| **⌘K command palette** | Search and act: `restart redis`, `logs api`, `exec web`, `rm old`, `stop all`, `prune images` |
| **Crash alerts** | Toast and desktop notification when a container exits with an error, is OOM-killed or turns unhealthy |
| **Smart logs** | ANSI colors, error/warning detection with filters, search highlighting, timestamps, save to file |
| **Overview tab** | Exit code, OOM, restarts, health-check output, limits, IPs, env vars (secrets masked), labels |
| **Copy `docker run`** | Rebuilds the equivalent `docker run` command for any container |
| **Real terminal** | Fully interactive shell in the Exec tab (alacritty engine): colors, vim, top, resize, scrollback |
| **Processes, Networks, Activity, Disk usage** | Live `ps`, network topology and IPs, a live engine event feed, and a disk-space breakdown with one-click cleanup |
| **Image updates** | Compares local images with the registry and shows "update" badges |
| **Themes** | Docker Dark, Docker Light, Midnight, Nord, Solarized; accent colors, header style, density and fonts |

### Ask Gordon setup

Install Claude Code and sign in once from a terminal:

```sh
npm install -g @anthropic-ai/claude-code
claude
```

Dockyard finds `claude` on your PATH (including npm, Homebrew and `~/.local/bin`). Gordon uses your own Claude
account; each answer shows its duration and cost. Pick the model and permissions in **Settings → Ask Gordon**.

## Keyboard shortcuts

On Windows and Linux, use Ctrl instead of ⌘.

| Keys | Action |
|---|---|
| ⌘K | Command palette |
| ⌘F | Focus the page's search box |
| ⌘R | Refresh everything |
| ⌘1 – ⌘8 | Containers, Images, Volumes, Builds, Hub, Networks, Activity, Disk usage |
| ⌘, | Settings |
| ↑ ↓ ↵ | Navigate / run palette results |
| ⌘V · ⌘K · ⌘⇧C | Terminal: paste · clear · copy output (Ctrl+Shift on Windows/Linux) |
| Esc | Close dialog / menu / detail view |

## Build from source

```sh
cargo run --release
```

- **macOS:** Xcode Command Line Tools are enough (`gpui` uses runtime shader compilation).
  `./scripts/bundle.sh --install` builds `Dockyard.app` and installs it to `/Applications`.
- **Linux:** run `./scripts/linux-deps.sh` (Debian/Ubuntu) first.
- **Windows:** the MSVC toolchain and Windows SDK.

Optional launch flags: `--page images|volumes|networks|builds|hub|activity|disk|gordon`,
`--settings appearance|updates|…`, `--container <name> [--tab logs|overview|exec|…]`, `--update`.

Releases are built by GitHub Actions when a `v*` tag is pushed (see `.github/workflows/release.yml`).

## Architecture

```
src/
  main.rs            app bootstrap, key bindings, window
  app.rs             state, messages, Docker actions
  worker.rs          background threads: connection supervisor, refreshes
  docker/conn.rs     transports: Unix socket, TCP, Windows named pipe
  docker/http.rs     minimal HTTP/1.1 client (chunked, streams, hijacked exec, cancel)
  docker/api.rs      typed Engine API calls
  docker/models.rs   serde models + docker-stats CPU/memory math
  updater.rs         GitHub Releases update check, download and install
  prefs.rs           persisted preferences
  platform.rs        OS integration (title bar, terminals, notifications, paths)
  theme.rs           theme presets and live palette
  ui/                pages, overlays, command palette, terminal, logs, Gordon chat, settings
```

All Docker I/O runs on plain threads (no async runtime). Results go to the UI thread over a channel, and the
UI applies everything queued and re-renders once per batch.

## Credits

Built with [GPUI](https://github.com/zed-industries/zed) and [alacritty_terminal](https://github.com/alacritty/alacritty)
(Apache-2.0). The text input is adapted from GPUI's input example. Icons are adapted from [Lucide](https://lucide.dev) (ISC).
