<p align="center">
  <img src="docs/assets/banner.svg" alt="Dockyard — the fast, native dashboard for Docker" width="100%">
</p>

<p align="center">
  <a href="https://github.com/Dipendra-creator/dockyard/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/Dipendra-creator/dockyard?style=flat-square&color=1d63ed&label=release"></a>
  <a href="https://github.com/Dipendra-creator/dockyard/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/Dipendra-creator/dockyard/ci.yml?branch=main&style=flat-square&label=CI"></a>
  <a href="https://github.com/Dipendra-creator/dockyard/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/Dipendra-creator/dockyard/total?style=flat-square&color=2dbb85"></a>
  <img alt="Platforms" src="https://img.shields.io/badge/platforms-macOS%20%C2%B7%20Windows%20%C2%B7%20Linux-555?style=flat-square">
  <img alt="Built with Rust" src="https://img.shields.io/badge/built%20with-Rust%20%2B%20GPUI-dea584?style=flat-square">
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-blue?style=flat-square"></a>
  <a href="https://3450714448737.gumroad.com/l/yvpyua"><img alt="Get it on Gumroad" src="https://img.shields.io/badge/get%20it%20on-Gumroad-ff90e8?style=flat-square&logo=gumroad&logoColor=white"></a>
</p>

<p align="center">
  <b>Docker Desktop's layout, without the weight.</b><br>
  A native desktop app for your containers, images and volumes. It opens in under half a second,<br>
  idles at about 0.1% CPU, and works with Docker Desktop, Colima, OrbStack, Rancher Desktop, Podman or plain dockerd.
</p>

<p align="center">
  <a href="#install"><b>Install</b></a> ·
  <a href="#features"><b>Features</b></a> ·
  <a href="docs/COMPARISON.md"><b>Dockyard vs Docker Desktop</b></a> ·
  <a href="docs/ENGINES.md"><b>Engines</b></a> ·
  <a href="docs/ARCHITECTURE.md"><b>Architecture</b></a> ·
  <a href="CHANGELOG.md"><b>Changelog</b></a>
</p>

<p align="center">
  <img src="docs/assets/preview.svg" alt="Dockyard's containers view: compose groups, live CPU sparklines, crash alert" width="100%">
</p>

---

## Why Dockyard?

Docker Desktop's dashboard is an Electron app. It takes a few seconds to appear, keeps around half a gigabyte of
memory busy, and spends CPU even when you're not looking at it. Dockyard has the **same sidebar, tables and actions**, so
there's nothing new to learn. It's built in Rust on [GPUI](https://gpui.rs), the GPU-accelerated UI framework
behind the Zed editor, and talks to the Docker Engine API directly.

<p align="center">
  <img src="docs/assets/benchmark.svg" alt="Benchmark: Dockyard starts 4.9× faster, uses 5.6× less memory, 41× less idle CPU and is 245× smaller than Docker Desktop" width="92%">
</p>

> [!NOTE]
> Dockyard replaces the **dashboard**, not the engine. You still need an engine to run containers. It can be Docker
> Desktop's (Dockyard starts it with the dashboard window turned off), or any of the lighter engines Dockyard can
> install and switch to for you. Full methodology, the numbers that *don't* favor Dockyard, and a feature-by-feature
> matrix are in **[docs/COMPARISON.md](docs/COMPARISON.md)**.

## Features

<table>
  <tr>
    <td width="33%" valign="top">
      <img src="docs/assets/icons/fast.svg" width="44" alt=""><br>
      <b>Native and instant</b><br>
      <sub>~0.4 s to a window, ~93 MB of memory, 0.1% idle CPU. A single 9 MB app with no runtime to install.</sub>
    </td>
    <td width="33%" valign="top">
      <img src="docs/assets/icons/palette.svg" width="44" alt=""><br>
      <b>⌘K command palette</b><br>
      <sub>Type what you want: <code>restart api</code>, <code>logs db</code>, <code>exec web</code>, <code>stop all</code>, <code>prune images</code>.</sub>
    </td>
    <td width="33%" valign="top">
      <img src="docs/assets/icons/alerts.svg" width="44" alt=""><br>
      <b>Crash alerts</b><br>
      <sub>A toast and a desktop notification when a container exits with an error, is OOM-killed or turns unhealthy.</sub>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <img src="docs/assets/icons/terminal.svg" width="44" alt=""><br>
      <b>A real terminal</b><br>
      <sub>A fully interactive shell in the Exec tab, built on Alacritty's terminal engine: colors, vim, htop, resize and scrollback.</sub>
    </td>
    <td valign="top">
      <img src="docs/assets/icons/gordon.svg" width="44" alt=""><br>
      <b>Ask Gordon, powered by Claude</b><br>
      <sub>Chat about your containers through your local Claude Code CLI. It runs read-only <code>docker</code> commands to investigate.</sub>
    </td>
    <td valign="top">
      <img src="docs/assets/icons/engines.svg" width="44" alt=""><br>
      <b>Engine switcher</b><br>
      <sub>Install, start, stop and switch between Docker Desktop, Colima, OrbStack, Rancher Desktop and Podman.</sub>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <img src="docs/assets/icons/migrate.svg" width="44" alt=""><br>
      <b>Move my data</b><br>
      <sub>Copies images, volumes, networks and containers between engines, streamed with nothing re-downloaded.</sub>
    </td>
    <td valign="top">
      <img src="docs/assets/icons/logs.svg" width="44" alt=""><br>
      <b>Smart logs</b><br>
      <sub>ANSI colors, error and warning detection with filters, search highlighting, timestamps, save to file.</sub>
    </td>
    <td valign="top">
      <img src="docs/assets/icons/overview.svg" width="44" alt=""><br>
      <b>Overview and Processes</b><br>
      <sub>Exit code, OOM, restarts, health checks, limits, IPs and env vars (secrets masked), plus a live <code>ps</code>.</sub>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <img src="docs/assets/icons/activity.svg" width="44" alt=""><br>
      <b>Activity feed</b><br>
      <sub>A live stream of engine events: starts, stops, pulls, health changes and deletes, filterable by type.</sub>
    </td>
    <td valign="top">
      <img src="docs/assets/icons/disk.svg" width="44" alt=""><br>
      <b>Disk usage and clean-up</b><br>
      <sub>See what's using space across images, containers, volumes and build cache, and reclaim it in one click.</sub>
    </td>
    <td valign="top">
      <img src="docs/assets/icons/network.svg" width="44" alt=""><br>
      <b>Networks</b><br>
      <sub>Every network with its driver, subnet, gateway and connected containers and their IPs.</sub>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <img src="docs/assets/icons/updates.svg" width="44" alt=""><br>
      <b>Image update badges and self-update</b><br>
      <sub>Compares local images with their registry. Dockyard updates itself from GitHub Releases in one click.</sub>
    </td>
    <td valign="top">
      <img src="docs/assets/icons/menubar.svg" width="44" alt=""><br>
      <b>Menu bar app</b><br>
      <sub>Engine status, start, stop, restart, switch engine and quit from the macOS menu bar. Closing the window keeps it running.</sub>
    </td>
    <td valign="top">
      <img src="docs/assets/icons/themes.svg" width="44" alt=""><br>
      <b>Themes</b><br>
      <sub>Docker Dark and Light, Midnight, Nord and Solarized, with accent colors, header style, density and fonts.</sub>
    </td>
  </tr>
</table>

It also covers everything you use day to day in Docker Desktop:

- **Containers**: compose groups, live CPU and memory, charts, a column chooser and bulk actions.
- **Container details**: Logs, Inspect, Bind mounts, Exec, Files and Stats tabs, plus Copy `docker run`.
- **Images**: run, pull, layers, inspect and clean up.
- **Volumes and build cache.**
- **Docker Hub search.**

## The command palette

<p align="center">
  <img src="docs/assets/palette.svg" alt="Command palette typing 'restart api' and matching shop-api-1" width="88%">
</p>

Press <kbd>⌘K</kbd> (<kbd>Ctrl K</kbd> on Windows and Linux) anywhere. It understands verbs (`start`, `stop`,
`restart`, `pause`, `resume`, `kill`, `logs`, `exec`, `rm`), plus `stop all` and clean-ups like `prune images`. It matches
containers by name, and it jumps to any page or setting.

## Switch engines, keep your data

<p align="center">
  <img src="docs/assets/engine-migration.svg" alt="Move my data: images, volumes, containers and networks copied from Docker Desktop to Colima" width="100%">
</p>

**Settings → Docker Engine** lists every engine for your platform with its live status. Install it (Homebrew or winget),
start it, stop it, and switch to it. Dockyard reconnects instantly, and `docker context use` switches your terminal too.
Each engine runs its own VM, so **Move my data here** copies your work across:

- **Images**: streamed `docker save` → `docker load`, including locally built ones.
- **Volumes**: copied as tar archives, with owners and permissions preserved.
- **Networks and containers**: recreated with the same names, ports, environment and compose labels.

Docker Desktop's engine also works without its dashboard. When Dockyard opens, it starts the engine with Docker
Desktop's window turned off. Pick Colima or OrbStack instead and Docker Desktop is never touched. See
**[docs/ENGINES.md](docs/ENGINES.md)**.

## Screenshots

<table>
  <tr>
    <td width="50%"><img src="docs/assets/screenshots/gordon.png" alt="Ask Gordon, powered by Claude Code"></td>
    <td width="50%"><img src="docs/assets/screenshots/appearance-dark.png" alt="Appearance settings in Docker Dark"></td>
  </tr>
  <tr>
    <td align="center"><sub>Ask Gordon, backed by your local Claude Code</sub></td>
    <td align="center"><sub>Settings → Appearance (Docker Dark)</sub></td>
  </tr>
  <tr>
    <td colspan="2"><img src="docs/assets/screenshots/appearance-light.png" alt="Appearance settings in Docker Light"></td>
  </tr>
  <tr>
    <td colspan="2" align="center"><sub>Docker Light theme</sub></td>
  </tr>
</table>

## Install

Download the latest build from **[Releases](https://github.com/Dipendra-creator/dockyard/releases/latest)**:

| Platform | File | Size |
|---|---|---|
| macOS, Apple Silicon | `Dockyard-macos-arm64.zip` | ~4 MB |
| macOS, Intel | `Dockyard-macos-x86_64.zip` | ~5 MB |
| Windows x64 | `dockyard-windows-x86_64.zip` | ~6 MB |
| Linux x64 | `dockyard-linux-x86_64.tar.gz` | ~9 MB |
| Linux arm64 | `dockyard-linux-arm64.tar.gz` | ~9 MB |

<details>
<summary><b>macOS</b></summary>

Unzip and move `Dockyard.app` to **Applications**. The app isn't notarized yet, so the first time, right-click it and
choose **Open**, or run:

```sh
xattr -dr com.apple.quarantine /Applications/Dockyard.app
```
</details>

<details>
<summary><b>Windows</b></summary>

Unzip and run `dockyard.exe`. SmartScreen may ask you to confirm: choose **More info → Run anyway**.
</details>

<details>
<summary><b>Linux</b></summary>

Extract and run `./dockyard`. It needs a Vulkan driver and `libxkbcommon`, which most desktops already have. The
archive also contains `dockyard.desktop` and an icon for your launcher.
</details>

**Updates:** Dockyard checks GitHub Releases on launch and every 6 hours. **Settings → Software updates** installs a new
version in one click, or run `dockyard --update`. You can turn the automatic check off.

## Ask Gordon

Gordon runs on [Claude Code](https://docs.anthropic.com/en/docs/claude-code/overview), using your own Claude account. Install it and sign in once:

```sh
npm install -g @anthropic-ai/claude-code
claude
```

Dockyard finds `claude` on your PATH, including npm, Homebrew and `~/.local/bin`. By default Gordon can only run
read-only `docker` commands. You can allow actions, choose the model and see the cost of each answer in
**Settings → Ask Gordon**. Gordon always targets the engine Dockyard is connected to.

## Keyboard shortcuts

On Windows and Linux, use <kbd>Ctrl</kbd> instead of <kbd>⌘</kbd>.

| Keys | Action |
|---|---|
| <kbd>⌘K</kbd> | Command palette |
| <kbd>⌘F</kbd> | Focus the page's search box |
| <kbd>⌘R</kbd> | Refresh everything |
| <kbd>⌘1</kbd> – <kbd>⌘8</kbd> | Containers, Images, Volumes, Builds, Hub, Networks, Activity, Disk usage |
| <kbd>⌘,</kbd> | Settings |
| <kbd>↑</kbd> <kbd>↓</kbd> <kbd>↵</kbd> | Move through and run palette results |
| <kbd>⌘V</kbd> · <kbd>⌘K</kbd> · <kbd>⌘⇧C</kbd> | Terminal: paste, clear, copy output (<kbd>Ctrl Shift</kbd> on Windows and Linux) |
| <kbd>Esc</kbd> | Close a dialog, menu or detail view |

## Build from source

```sh
git clone https://github.com/Dipendra-creator/dockyard && cd dockyard
cargo run --release
```

| Platform | Requirements |
|---|---|
| macOS | Xcode Command Line Tools. GPUI compiles its shaders at runtime, so full Xcode isn't needed. `./scripts/bundle.sh --install` builds `Dockyard.app` into `/Applications`. |
| Linux | Run `./scripts/linux-deps.sh` (Debian/Ubuntu) first. |
| Windows | MSVC toolchain and the Windows SDK. |

**Launch flags:**

- `--page images|volumes|networks|builds|hub|activity|disk|gordon`
- `--settings appearance|updates|…`
- `--container <name> [--tab logs|overview|exec|…]`
- `--update`
- `--background` starts in the menu bar.

**Releases** are built by GitHub Actions for five targets when a `v*` tag is pushed. See [`release.yml`](.github/workflows/release.yml).

## How it works

<p align="center">
  <img src="docs/assets/architecture.svg" alt="Architecture: one native process talking to any Docker-compatible engine" width="92%">
</p>

Dockyard is a single native process:

- **UI**: GPUI renders it on the GPU (Metal, DirectX or Vulkan).
- **Docker I/O**: plain worker threads speak HTTP/1.1 to the engine's socket or named pipe, with no async runtime and
  no Docker SDK. Their results go back to the UI thread over a channel, and each batch triggers one re-render.

The full design is in **[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)**.

## Roadmap

- [ ] Signed and notarized macOS builds, and a signed Windows build
- [ ] Tray icon on Windows and Linux
- [ ] Homebrew cask and winget packages
- [ ] Compose: `up` and `down` from a file, plus a per-project view
- [ ] Build history with logs (Builds currently shows build-cache records)
- [ ] VM resource settings for engines other than Colima

Ideas and votes are welcome in [Issues](https://github.com/Dipendra-creator/dockyard/issues).

## Contributing

Bug reports, ideas and pull requests are welcome. Start with **[CONTRIBUTING.md](CONTRIBUTING.md)**. To report a
security issue, follow **[SECURITY.md](SECURITY.md)**.

## License

[MIT](LICENSE) © 2026 Dipendra Bhardwaj

Built with [GPUI](https://github.com/zed-industries/zed) and [alacritty_terminal](https://github.com/alacritty/alacritty)
(Apache-2.0). The text input is adapted from GPUI's input example, and the icons from [Lucide](https://lucide.dev) (ISC).

<sub>Dockyard is an independent project. It is not affiliated with or endorsed by Docker, Inc. "Docker" and
"Docker Desktop" are trademarks of Docker, Inc.</sub>
