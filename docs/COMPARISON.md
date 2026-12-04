# Dockyard vs Docker Desktop

This compares Dockyard with Docker Desktop: what each one is, what we measured and how, and where each is the better
choice. It includes the numbers that don't favor Dockyard and the features it doesn't have.

> **Summary.** Docker Desktop is a complete product: an engine VM, a dashboard, Kubernetes, extensions, security
> tooling and enterprise management. Dockyard is only the **dashboard**: a native app with Docker Desktop's layout
> that starts about 5× faster and uses about a fifth of the dashboard's memory. It runs on Docker Desktop's
> engine or any other. If you use Docker Desktop mainly to see and manage containers, Dockyard does that job with much
> less overhead. If you depend on Kubernetes, Extensions, Scout or enterprise policies, keep Docker Desktop.

**Contents**

1. [What each one is](#1-what-each-one-is)
2. [Benchmarks](#2-benchmarks)
3. [Feature matrix](#3-feature-matrix)
4. [Architecture](#4-architecture)
5. [Licensing and cost](#5-licensing-and-cost)
6. [Privacy and network access](#6-privacy-and-network-access)
7. [What Dockyard doesn't do](#7-what-dockyard-doesnt-do)
8. [Which should you use?](#8-which-should-you-use)

---

## 1. What each one is

| | Docker Desktop | Dockyard |
|---|---|---|
| **What it is** | Docker's all-in-one product: a Linux VM running the Docker engine, a dashboard, CLI tools, Kubernetes, extensions and business features | A desktop dashboard only. It connects to an engine that's already there, or starts one |
| **UI technology** | Electron (Chromium and Node.js) with a web frontend | Native Rust on [GPUI](https://gpui.rs), drawn on the GPU with Metal, DirectX or Vulkan |
| **Engine** | Included (its own VM) | Not included. Works with Docker Desktop, Colima, OrbStack, Rancher Desktop, Podman, native dockerd or a remote host |
| **Account** | Optional Docker sign-in. Some features need it | None |
| **License** | Proprietary. Free for personal use, education, non-commercial open source and small businesses; paid otherwise | MIT, open source |
| **Platforms** | macOS, Windows, Linux | macOS (Apple Silicon and Intel), Windows x64, Linux x64 and arm64 |

The two are not alternatives at every level. You can run Dockyard **on top of** Docker Desktop's engine, keeping the
engine and dropping the dashboard. That is the setup measured below.

## 2. Benchmarks

<p align="center"><img src="assets/benchmark.svg" alt="Benchmark chart" width="92%"></p>

### Setup

| | |
|---|---|
| Machine | Apple M5, 16 GB RAM |
| OS | macOS 27.2.1 |
| Docker Desktop | 4.57.0, engine 29.1.3, default settings |
| Dockyard | 0.3.0, release build from `/Applications` |
| State | No containers running; both apps had been launched before (warm file cache); everything fully quit between runs |
| Raw data | [`docs/benchmarks.json`](benchmarks.json) |

### Method

- **Start to window:** the time from launching the app until its window is in the system's window list, polled every
  100 ms (20 ms for Dockyard's warm runs). This measures the window *appearing*, not every panel finishing loading.
  In both apps the list fills in shortly after.
- **Engine ready:** the time from launch until the engine socket answers `GET /_ping` with `OK`.
  - Docker Desktop: we launched Docker.app normally.
  - Dockyard: we launched it with every engine stopped and Docker Desktop's engine selected. Dockyard then started the
    engine itself, headless.
- **Memory:** resident set size (RSS) summed per process group, 20 s after launch. RSS counts shared pages in every
  process that maps them, so read the figures as a footprint indicator, not an exact cost. The groups:
  - **dashboard / UI**: the processes of `Docker Desktop.app`, Docker Desktop's Electron frontend;
  - **services**: Docker Desktop's other processes (`com.docker.backend` and friends);
  - **VM**: the Virtualization.framework process running the Linux VM;
  - **Dockyard**: the `dockyard` process.
- **Idle CPU:** the CPU time each group used over 30 s, measured 20 s after launch with the window open and untouched.
- **Size:** `du` of the installed app bundle.

Cold-start figures are a **single run** for each app. Dockyard's warm start is the median of 5 runs
(0.39, 0.38, 0.38, 0.38 and 0.36 s). These are one machine's numbers. Results will vary, so please share yours in
an issue.

### Results

| Metric | Docker Desktop | Dockyard | |
|---|---:|---:|---|
| Start to window, cold | 2.54 s | **0.52 s** | 4.9× faster |
| Start to window, warm (median of 5) | — | **0.38 s** | |
| Engine ready after launch | 3.21 s | 2.71 s | about the same: the engine dominates |
| Dashboard app memory (RSS) | 518 MB | **93 MB** | 5.6× less |
| Dashboard idle CPU | 5.37 % | **0.13 %** | 41× less |
| App size on disk | 2,228 MB | **9.1 MB** | see the note below |

### What the totals look like

If you keep **Docker Desktop's engine**, part of Docker Desktop still runs. It has a windowless frontend helper
(Docker Desktop needs it to keep its engine up) and its menu bar icon. Here is the whole picture:

| Memory (RSS) | Docker Desktop, dashboard open | Dockyard + Docker Desktop's engine |
|---|---:|---:|
| Dashboard / UI layer | 518 MB | 93 MB Dockyard + 237 MB helper = **330 MB** |
| Engine services | 514 MB | 606 MB |
| Linux VM | 808 MB | 995 MB |
| **Total** | **1,840 MB** | **1,931 MB** |

- **The UI layer** drops from 518 MB to 330 MB, about 36% less.
- **The total doesn't drop.** It's dominated by the VM and Docker Desktop's services, the same software in both runs.
  Their size varies from one boot to the next, because the VM claims guest memory as it is used. Here they happened
  to be larger in the Dockyard run, which outweighs the UI saving.

The honest conclusion: **with Docker Desktop's engine, Dockyard makes the dashboard much faster and lighter,
but it doesn't shrink the engine.** To shrink the engine too, switch to Colima or OrbStack. Dockyard can install
them and move your data across. Docker Desktop's helper, services and VM then stop entirely, and the engine's
cost is whatever that engine's VM uses. We didn't benchmark Colima or OrbStack here.

Idle CPU follows the same pattern:

| Idle CPU | Docker Desktop | Dockyard |
|---|---:|---:|
| Dashboard / UI layer | 5.37 % | 0.13 % Dockyard + 0.10 % helper = **0.23 %** |
| Engine services | 1.33 % | not measured separately (same engine) |

### About app size

Docker.app's 2.2 GB isn't only a dashboard. It also ships the VM image, the `docker` CLI and its plugins (Compose,
Buildx, Scout and others), Kubernetes tooling, and Electron with its Chromium runtime. Dockyard's 9.1 MB is a dashboard
alone, so it isn't a like-for-like comparison. The point is that **the dashboard itself** doesn't need hundreds of
megabytes.

## 3. Feature matrix

✅ yes · ➖ partial or different · ❌ no

### Containers

| | Docker Desktop | Dockyard |
|---|:---:|:---:|
| Container list with compose groups, live CPU and memory | ✅ | ✅ |
| Start, stop, restart, pause and delete, including bulk | ✅ | ✅ |
| Usage charts and column chooser | ✅ | ✅ |
| Logs with search and ANSI colors | ✅ | ✅ |
| Logs with error and warning detection, level filters and save to file | ❌ | ✅ |
| Inspect, bind mounts, files and stats | ✅ | ✅ |
| Interactive exec terminal | ✅ | ✅ (alacritty engine) |
| Copy as `docker run` | ✅ | ✅ |
| Overview tab: exit code, OOM, restarts, health log, limits, IPs, masked env | ➖ in Inspect JSON | ✅ |
| Processes tab (live `ps`) | ❌ | ✅ |
| Crash, OOM and unhealthy alerts (toast and system notification) | ❌ | ✅ |
| Live engine event feed (Activity) | ❌ | ✅ |
| ⌘K search | ✅ search | ✅ search **plus verb commands** (`restart api`, `stop all`) |

### Images, volumes, networks and builds

| | Docker Desktop | Dockyard |
|---|:---:|:---:|
| Image list, pull, run, delete and clean up | ✅ | ✅ |
| Image layers and inspect | ✅ | ✅ |
| Push to a registry | ✅ | ❌ (use `docker push`) |
| "Update available" badges for local images | ➖ Scout suggests base-image updates | ✅ compares digests with the registry |
| Vulnerability scanning (Docker Scout) | ✅ | ❌ (use `docker scout`) |
| Your Docker Hub repositories (signed in) | ✅ | ❌ |
| Docker Hub search | ✅ | ✅ |
| Volume list, details, used-by and delete | ✅ | ✅ |
| Volume file browser, export, import, clone, empty | ✅ | ❌ |
| Networks with subnets, gateways and attached containers | ✅ | ✅ |
| Build history with logs and timings | ✅ | ➖ build-cache records only |
| Disk usage breakdown | ✅ | ✅ with one-click clean-up per category |

### Engine and system

| | Docker Desktop | Dockyard |
|---|:---:|:---:|
| Ships its own engine VM | ✅ | ❌ uses any engine |
| Switch between engines (Docker Desktop, Colima, OrbStack, Rancher, Podman) | ❌ | ✅ install, start, stop and switch |
| Move images, volumes, networks and containers between engines | ❌ | ✅ |
| Updates the `docker` CLI context when switching | n/a | ✅ |
| VM resources (CPU, memory, disk, swap) | ✅ | ➖ Colima's CPU, memory and disk only |
| File sharing, proxies, network modes, `daemon.json` editor | ✅ | ❌ |
| Resource Saver, VMM and Rosetta choices, WSL integration | ✅ | ❌ |
| Kubernetes cluster | ✅ | ❌ |
| Menu bar or tray icon | ✅ | ➖ macOS only |
| Start at login; stop the engine on quit | ✅ | ✅ |
| Auto-update | ✅ | ✅ (GitHub Releases) |
| Themes | Light, dark, follow system | 5 themes, 6 accents, header style, density and fonts (no follow-system yet) |

### AI and extensions

| | Docker Desktop | Dockyard |
|---|:---:|:---:|
| AI assistant | Ask Gordon (Docker's service, needs a Docker account) | Ask Gordon UI backed by **your** Claude Code CLI, read-only by default |
| Docker Model Runner (Models) | ✅ | ❌ (use `docker model`) |
| MCP Toolkit | ✅ | ❌ (use `docker mcp`) |
| Extensions marketplace | ✅ | ❌ |

### Business features

| | Docker Desktop | Dockyard |
|---|:---:|:---:|
| SSO, Settings Management, Registry and Image Access Management | ✅ (Business) | ❌ |
| Enhanced Container Isolation | ✅ (Business) | ❌ |

## 4. Architecture

### Docker Desktop

- **Dashboard**: an Electron app, which runs Chromium's multi-process renderer and Node.js.
- **Backend services**: route the API, file sharing, networking and updates.
- **Linux VM**: runs the engine. On macOS it uses Apple's Virtualization.framework by default. On Windows it uses
  WSL 2 or Hyper-V.

Docker Desktop's engine lifecycle is tied to its frontend. Quitting the dashboard app stops the engine. This is why a
small windowless part of Docker Desktop keeps running even when Dockyard starts the engine for you.

### Dockyard

<p align="center"><img src="assets/architecture.svg" alt="Dockyard architecture" width="92%"></p>

Dockyard is one native process:

- **No embedded browser or JavaScript runtime.** GPUI draws everything on the GPU.
- **No Docker SDK.** A small HTTP/1.1 client talks to the Engine API over a Unix socket, a Windows named pipe or TCP.
  It handles chunked streams, cancellation and the hijacked connections used for `exec`.
- **No async runtime.** Blocking Docker I/O runs on worker threads, and results come back over a channel. The UI
  applies everything that's queued and renders once per batch, so a busy log stream doesn't cause a re-render storm.
- **The engine is just an address.** Switching engines means pointing at a different socket. That's what makes the
  engine switcher and engine-to-engine data copy straightforward.

More detail is in [ARCHITECTURE.md](ARCHITECTURE.md).

## 5. Licensing and cost

**Docker Desktop** is licensed under the [Docker Subscription Service Agreement](https://www.docker.com/legal/docker-subscription-service-agreement/).

- **Free** for personal use, education, non-commercial open-source projects and small businesses (fewer than 250
  employees *and* less than $10 million in annual revenue).
- **Paid** (Pro, Team or Business) for commercial use in larger organizations. Check Docker's
  [pricing page](https://www.docker.com/pricing/) for current terms.

**Dockyard** is MIT-licensed: free for any use, including commercial, with no account. Each engine you run underneath
keeps its own license:

| Engine | License |
|---|---|
| Docker Engine (moby), Colima, Podman, Rancher Desktop | Open source |
| OrbStack | Free for personal use, paid for business |
| Docker Desktop's engine | Docker Desktop's terms above |

> If your company needs a paid Docker Desktop subscription, running Dockyard *on top of Docker Desktop's engine* doesn't
> change that, because you're still running Docker Desktop. Switching to Colima, Podman or native dockerd does.

## 6. Privacy and network access

**Docker Desktop:**

- Can send usage statistics to Docker. This is controlled by **Settings → General → Send usage statistics**.
- Contacts Docker's services for sign-in, updates and features like Scout and Ask Gordon.

**Dockyard:**

- Has **no telemetry, no analytics and no account**.
- Makes its own network requests in only two cases:
  - **Update check**: one request to the GitHub Releases API on launch and every 6 hours. You can turn it off in
    **Settings → Software updates**.
  - **Ask Gordon**, only when you use it: runs your local `claude` CLI, which talks to Anthropic under your own
    account and settings.
- Docker Hub search, image pulls and "update available" checks go **through your engine**, which contacts the
  registry exactly as `docker search` and `docker pull` do.

## 7. What Dockyard doesn't do

Plainly:

- **It isn't an engine.** You need Docker Desktop, Colima, OrbStack, Rancher Desktop, Podman or dockerd underneath.
  Dockyard can install and start most of them.
- **These Docker Desktop features aren't available:** Kubernetes, Extensions, Docker Scout, Model Runner, MCP Toolkit,
  image push, the volume file browser and export, and build history. Their sidebar entries are kept so the layout
  matches, and each explains the CLI alternative.
- **Engine settings are limited.** There's no editor for VM resources (except Colima's), file sharing, proxies or
  `daemon.json`.
- **The tray icon is macOS-only** for now.
- **Builds aren't signed or notarized yet.** On first launch, macOS and Windows will ask you to confirm.
- **With Docker Desktop's engine, Docker Desktop still runs headless**, as described in [section 2](#what-the-totals-look-like).

## 8. Which should you use?

**Choose Dockyard if:**

- you mostly use the dashboard to watch, start, stop, inspect and debug containers;
- startup time, memory or battery matter to you;
- you want to try Colima or OrbStack (or already use them) and keep a familiar UI;
- you want crash alerts, an event feed, verb commands or a real terminal;
- you'd rather not sign in to anything.

**Keep Docker Desktop if:**

- you use its Kubernetes, Extensions, Scout, Model Runner or MCP Toolkit;
- your organization manages Docker Desktop centrally (SSO, Settings Management, ECI);
- you need its VM, networking and file-sharing settings from a UI.

**Or use both.** Dockyard starts Docker Desktop's engine without its dashboard. You keep Docker Desktop's engine and get
the faster UI. Open Docker Desktop's own dashboard when you need a feature only it has.

---

<sub>Docker and Docker Desktop are trademarks of Docker, Inc. Dockyard is an independent project and is not affiliated
with Docker, Inc. Feature details reflect Docker Desktop 4.57 as tested. Please open an issue if anything here is
out of date or wrong.</sub>
