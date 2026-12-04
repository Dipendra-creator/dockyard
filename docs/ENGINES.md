# Engines

Dockyard is a client for the Docker Engine API, so it needs an engine to talk to. This page covers:

- how Dockyard finds an engine;
- how to switch engines from the app;
- how Docker Desktop's engine runs without its dashboard;
- how your data moves between engines.

## Supported engines

| Engine | macOS | Windows | Linux | Notes |
|---|:---:|:---:|:---:|---|
| **Docker Desktop** | ✅ | ✅ | ✅ | Started without its dashboard window (see below) |
| **Colima** | ✅ | | | Free and open source, Lima VM. Recommended lightweight replacement on macOS |
| **OrbStack** | ✅ | | | Very fast. Free for personal use, paid for business |
| **Rancher Desktop** | ✅ | ✅ | | Open source (SUSE), with the moby/dockerd backend |
| **Podman** | | ✅ | ✅ | Docker-compatible API socket |
| **Docker Engine (dockerd)** | | | ✅ | Native on Linux, no VM: the fastest option there |
| **Custom / remote** | ✅ | ✅ | ✅ | Any `unix://`, `npipe://` or `tcp://` address |

## How Dockyard finds an engine

On launch, Dockyard uses the engine you picked in **Settings → Docker Engine**. If you haven't picked one, it uses the
first of these whose socket exists:

1. `$DOCKER_HOST` (`unix://`, `npipe://` or `tcp://`)
2. Docker Desktop: `~/.docker/run/docker.sock` on macOS, `~/.docker/desktop/docker.sock` on Linux
3. `/var/run/docker.sock`, the native or system-wide engine
4. Rootless Docker and Podman: `$XDG_RUNTIME_DIR/docker.sock`, `$XDG_RUNTIME_DIR/podman/podman.sock`
5. Colima: `~/.colima/default/docker.sock`
6. OrbStack: `~/.orbstack/run/docker.sock`
7. Rancher Desktop: `~/.rd/docker.sock`
8. Podman machine: `~/.local/share/containers/podman/machine/podman.sock`

On Windows it tries the named pipes `\\.\pipe\docker_engine`, `\\.\pipe\dockerDesktopLinuxEngine` and
`\\.\pipe\podman-machine-default`.

If the engine goes away, Dockyard shows a **Start engine** screen and reconnects by itself when the engine is back.

## Switching engines

**Settings → Docker Engine** lists the engines for your platform with live status: *Running*, *Installed* or
*Not installed*. Each one has the actions that apply to it:

| Action | What it runs |
|---|---|
| **Install** | `brew install colima`, `brew install --cask orbstack`, `winget install -e --id RedHat.Podman`, … |
| **Start** | `colima start --cpu 2 --memory 4 --disk 60 --vm-type vz --mount-type virtiofs` (CPU, memory and disk are adjustable), `open -a OrbStack`, `docker desktop start --detach`, … |
| **Stop / Restart** | `colima stop`, `orb stop`, `docker desktop stop`, … |
| **Use** | Reconnects Dockyard to that engine instantly |

The command and its output are shown while it runs. When you switch, Dockyard can also run `docker context use <engine>`,
so your terminals follow (toggle it in Settings). Ask Gordon and **Open in terminal** always target the selected engine
through `DOCKER_HOST`.

Colima already set up through its own config? If `~/.colima/default` exists, Dockyard runs a plain `colima start` and
keeps your settings.

## Docker Desktop's engine without its dashboard

When Dockyard opens and your selected engine isn't running, it starts the engine. For Docker Desktop, it:

1. sets Docker Desktop's own *open the dashboard on startup* preference to off (`OpenUIOnStartupDisabled` in
   `~/Library/Group Containers/group.com.docker/settings-store.json`);
2. runs `docker desktop start --detach`, falling back to `open -g -j -a Docker` on older versions.

The engine comes up with no Docker Desktop window. Docker Desktop still runs a small windowless helper (about 240 MB) and
its whale icon while its engine is up, because its engine can't run without its frontend process. You can still
open Docker Desktop's own dashboard from its whale menu whenever you need it.

If **Colima, OrbStack or another engine** is selected, Docker Desktop isn't started or touched at all.

**Stop the engine when you quit Dockyard** (in Settings) frees the VM's memory when you're done, like quitting
Docker Desktop.

## Moving your data between engines

Every engine has its own VM and its own storage, so switching engines starts you with an empty engine.
**Move my data here** copies your work across:

<p align="center"><img src="assets/engine-migration.svg" alt="Migration from Docker Desktop to Colima" width="100%"></p>

| What | How | Notes |
|---|---|---|
| **Images** | `GET /images/get` → `POST /images/load`, streamed engine to engine | Nothing is re-downloaded; locally built images included; target platform respected |
| **Volumes** | The volume's tar archive, through a helper container on each side | Ownership and permissions kept; anonymous volumes included |
| **Networks** | Recreated with the same name, driver, labels, and internal and attachable flags | |
| **Containers** | Recreated from `inspect` with the same name, image, env, ports, mounts, restart policy and compose labels | Optionally started on the new engine |

Options:

- **Stop containers on the old engine first**, so databases are copied consistently and the two engines don't fight
  over the same ports.
- **Start them on the new engine** after copying.
- **Switch Dockyard to the new engine** when done.

Items already on the target are skipped, so you can run it again safely. The old engine keeps its copy until you
delete it.

**Doesn't move:** Kubernetes resources, Docker Desktop extensions, build cache and Docker Desktop settings.
