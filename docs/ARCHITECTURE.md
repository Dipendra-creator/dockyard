# Architecture

Dockyard is a single native process, about 19k lines of Rust. This document explains how it is put together so you
can find your way around the code.

<p align="center"><img src="assets/architecture.svg" alt="Architecture diagram" width="92%"></p>

## Principles

1. **Talk to the Engine API directly.** No Docker SDK or `docker` CLI on the hot path, just HTTP/1.1 over a socket.
2. **Keep the UI thread free of I/O.** Every Docker call runs on a plain worker thread.
3. **Render once per batch.** Workers send messages; the UI applies all queued messages and then renders once.
4. **The engine is just an address.** Nothing assumes Docker Desktop, so switching engines means pointing at a
   different socket.
5. **Look like Docker Desktop.** Layout, spacing and wording follow Docker Desktop, so users don't have to relearn
   anything.

## Source layout

```
src/
├─ main.rs            bootstrap: window options, key bindings, launch flags
├─ app.rs             AppView: all app state, the Msg enum, actions, engine control
├─ worker.rs          worker threads: connection supervisor, parallel refreshes
├─ docker/
│  ├─ conn.rs         transports: Unix socket, TCP, Windows named pipe (PeekNamedPipe polling)
│  ├─ http.rs         HTTP/1.1 client: chunked bodies, streaming, CancelToken, hijacked exec, pipe_to
│  ├─ api.rs          typed Engine API calls (containers, images, volumes, networks, events, stats, exec, archive…)
│  └─ models.rs       serde models, `docker stats` CPU and memory math
├─ engines.rs         engine catalog per OS: endpoints, install, start, stop, CLI context, probing
├─ migrate.rs         engine-to-engine copy: images, volumes, networks, containers
├─ updater.rs         GitHub Releases: check, download, swap bundle, relaunch
├─ tray.rs            macOS menu bar item (NSStatusItem); no-op stubs elsewhere
├─ platform.rs        OS glue: title bar, window drag, paths, notifications, login item, terminals
├─ prefs.rs           persisted preferences (JSON in the app data directory)
├─ theme.rs           theme presets, accents, live palette
├─ format.rs          sizes, durations, relative times
└─ ui/                pages and components
   ├─ root.rs         window chrome: header, sidebar, footer, page routing
   ├─ containers.rs   containers table, compose groups, charts
   ├─ container_detail.rs, overview.rs, logs.rs, terminal.rs
   ├─ images.rs, volumes.rs, networks.rs, activity.rs, pages.rs (builds, hub, disk…)
   ├─ palette.rs      ⌘K command palette
   ├─ gordon.rs       Ask Gordon chat (Claude Code CLI)
   ├─ settings.rs, engine_ui.rs
   └─ overlays.rs, components.rs, text_input.rs
```

## Threads and messages

```
          ┌─────────────── UI thread (GPUI) ────────────────┐
          │  AppView ── apply(Msg) … apply(Msg) ── render() │
          └───────────────────────▲─────────────────────────┘
                                  │  unbounded channel (batched)
      ┌──────────────┬────────────┴────────┬──────────────────┐
  supervisor     refresh workers     stats streams       exec / logs / pulls
 (ping, events)  (parallel GETs)    (one per running)   (cancellable streams)
```

- **Supervisor** (`worker::supervisor`): pings the engine. When the engine is up, it triggers a full refresh and
  then holds a long-lived `/events` stream that also replays the last 7 days for the Activity feed. If the stream
  ends and the ping fails, it reports the engine as down and retries every 2 s.
- **Refreshes** (`worker::refresh`): fetch containers, images, volumes, networks and disk usage in parallel, each on its
  own thread.
- **Streams**: stats (one per running container), logs, exec sessions and image pulls. Each holds a `CancelToken`,
  so navigating away or switching engines closes the socket immediately.
- **The pump** (`AppView::spawn_pump`): an async task on the UI executor. It drains everything queued, applies it
  in one `update`, and calls `cx.notify()` once. A chatty log stream costs one render per frame, not one per line.
- **Connection generations**: every message pump is tagged with `conn_gen`. When you switch engines, the old
  generation's messages are dropped, so stale data from the previous engine never reaches the new view.

## Docker transport

`docker/http.rs` is a small HTTP/1.1 client written for the Engine API rather than general use:

- `Content-Length` and `chunked` bodies, decoded incrementally for streams;
- **cancellation**: a `CancelToken` shuts the socket down from another thread;
- **hijacked connections** for `exec` and `attach` (`Connection: Upgrade`), with the multiplexed stdout/stderr frame
  format decoded for logs;
- **`pipe_to`**: streams a response body straight into another engine's request body. Migration uses it, so
  `GET /images/get` feeds `POST /images/load` without buffering whole images in memory.

The transports are a `Conn` enum: Unix sockets (macOS and Linux), TCP (`DOCKER_HOST=tcp://…`) and Windows named pipes.
Pipes are read by polling `PeekNamedPipe`, which keeps reads cancellable without overlapped I/O.

## Rendering

- **GPUI** renders on Metal (macOS), DirectX (Windows) or Vulkan (Linux). Dockyard is built with the
  `runtime_shaders` feature, so building on macOS doesn't need full Xcode.
- **Logs** use `uniform_list`, so only visible lines are laid out, even with hundreds of thousands of lines.
- **The terminal** is [`alacritty_terminal`](https://github.com/alacritty/alacritty) driving a grid that Dockyard
  paints itself. It's attached to a hijacked `exec` stream and resized with `POST /exec/{id}/resize`.
- **Themes**: a thread-local palette. Each color is a function (`TEXT()`, `BORDER()`…), so switching theme is a
  palette swap and one re-render.

## Engines

`engines.rs` describes each engine for the current OS: its socket or pipe, how to install, start, stop and restart it,
and its `docker context` name. `probe()` checks whether it's installed and reachable. Starting an engine runs its
command on a worker thread and waits for the socket to answer.

Docker Desktop is started **headless**: Dockyard sets Docker Desktop's own "open dashboard on startup" preference to
off and runs `docker desktop start --detach`. See [ENGINES.md](ENGINES.md) for every engine.

## Data migration

`migrate.rs` copies an engine's state to another engine:

1. **Plan**: list images, volumes, networks and containers on the source; skip what already exists on the target.
2. **Images**: `GET /images/get` from the source is piped into `POST /images/load` on the target, choosing the
   target's platform. Images built locally are copied the same way as pulled ones.
3. **Volumes**: a helper container on each side; the volume's tar archive goes from
   `GET /containers/{id}/archive` to `PUT /containers/{id}/archive`, so ownership and permissions are kept.
4. **Networks, then containers**: containers are recreated from their `inspect` output (config and `HostConfig`),
   with the same name, image, environment, ports, mounts (including anonymous volumes), restart policy and compose labels.

There's a unit test for the plan logic, and an end-to-end test against two live engines (`cargo test live -- --ignored`).

## Updates

`updater.rs` reads the latest GitHub release for `Dipendra-creator/dockyard` and picks the asset for the current OS and
architecture. It downloads the asset with `curl` and unpacks it with `ditto` or `tar`. The running bundle is then
swapped, and Dockyard relaunches. The release workflow builds five targets and publishes `SHA256SUMS.txt` so you can
verify downloads by hand. The in-app updater doesn't check it yet.

## Platform integration (macOS)

- **Taller title bar**: a unified `NSToolbar` gives the 48 pt title bar, with the traffic lights repositioned
  to match. The header is draggable through `performWindowDragWithEvent`.
- **Menu bar item** (`tray.rs`): an `NSStatusItem` whose menu actions go to a registered Objective-C target class,
  which forwards `TrayAction`s over a channel.
- **Close keeps Dockyard running**: closing the window hides it and sets the Accessory activation policy, removing
  the Dock icon. Opening it again restores the Regular policy.
- **Launch at login**: a LaunchAgent that starts Dockyard with `--background`.
