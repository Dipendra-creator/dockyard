# Contributing to Dockyard

Thanks for helping! Bug reports, ideas, docs fixes and pull requests are all welcome.

## Ground rules

- **Look like Docker Desktop.** People use Dockyard so they don't have to relearn anything. For a feature
  Docker Desktop also has, match its layout, wording and behavior. New features should fit in as if Docker had
  built them.
- **Stay fast.** No Docker I/O on the UI thread, no new background polling without a reason, and keep re-renders batched.
- **Stay small.** New dependencies need a good reason. Dockyard intentionally has no async runtime and no Docker SDK.
- **Be engine-neutral.** Anything that works through the Engine API should work on every engine.

## Development setup

```sh
git clone https://github.com/Dipendra-creator/dockyard && cd dockyard
cargo run                    # debug build
cargo run --release          # what users get
```

| Platform | You need |
|---|---|
| macOS | Xcode Command Line Tools (`xcode-select --install`) |
| Linux | `./scripts/linux-deps.sh` (Debian/Ubuntu), or the equivalent packages for your distro |
| Windows | Rust with the MSVC toolchain, and the Windows SDK |

You also need a running engine: Docker Desktop, Colima, OrbStack, Podman or dockerd.

**Useful launch flags:**

- `--page images|volumes|networks|activity|disk|gordon|…`
- `--settings appearance|updates|engine|…`
- `--container <name> --tab logs|overview|exec|…`
- `--background`

On macOS, `./scripts/bundle.sh --install` builds `Dockyard.app` and installs it to `/Applications`.

## Before you open a pull request

```sh
cargo clippy --all-targets   # no errors; don't add new warnings
cargo test
```

The code isn't run through rustfmt; it uses wider lines than the default. Match the surrounding style, and don't
reformat code you aren't changing, so diffs stay reviewable.

CI builds and tests on macOS, Linux and Windows, and every PR must pass all three. If you changed data
migration, also run the end-to-end test. It needs two running engines and creates, then removes, its own test objects:

```sh
cargo test live -- --ignored
```

For UI changes, include a screenshot or short recording in the PR. Use demo containers, not your own.

## Project layout

[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) explains the modules, threading model and transport. In short:

- `src/docker/` talks to the engine.
- `src/app.rs` holds state and actions.
- `src/ui/` renders pages.

## Docs and artwork

The SVGs in `docs/assets/` (banner, preview, benchmark chart, diagrams and icons) are generated:

```sh
python3 scripts/gen_assets.py
```

The benchmark chart reads `docs/benchmarks.json`. If you re-run benchmarks, update that file and regenerate. Don't
edit the SVGs by hand.

## Commit messages

Use a short imperative subject line ("Add network inspect panel"), then a body that explains *why* when it isn't
obvious. Keep unrelated changes in separate commits.

## Releases (maintainers)

1. Bump `version` in `Cargo.toml` and add a `CHANGELOG.md` entry.
2. Commit, then tag: `git tag v0.x.y && git push origin v0.x.y`.
3. The Release workflow builds five targets and publishes the GitHub release. Installed copies pick it up through the
   in-app updater.

## License

By contributing, you agree that your contributions are licensed under the [MIT License](LICENSE).
