# Security policy

## Supported versions

Only the latest release gets security fixes. Dockyard updates itself, so staying current is one click in
**Settings → Software updates**.

## Reporting a vulnerability

**Please don't open a public issue for security problems.** Report them privately through
[GitHub's private vulnerability reporting](https://github.com/Dipendra-creator/dockyard/security/advisories/new).

Please include:

- what an attacker could do;
- steps to reproduce, or a proof of concept;
- your Dockyard version, OS and engine.

You'll get an acknowledgement within a few days. We'll keep you updated until there's a fix, and we'll credit you in
the release notes if you'd like.

## Security model

- **The engine socket has root-level power.** Anyone who can use the Docker socket controls the engine. Dockyard
  uses the same socket as the `docker` CLI and doesn't widen that access. It doesn't listen on any port.
- **Ask Gordon:**
  - It runs your local `claude` CLI with an allow-list of **read-only** `docker` commands.
  - Write actions (start, stop, delete…) are off until you enable them in **Settings → Ask Gordon**.
  - Gordon only sends to Claude what it reads with those commands, under your own account.
- **Updates:**
  - Dockyard downloads release assets from this repository's GitHub Releases over HTTPS.
  - Builds aren't code-signed yet. You can verify downloads against `SHA256SUMS.txt` in each release.
- **Secrets:** environment variables whose names look like secrets (`*_KEY`, `*TOKEN*`, `*PASSWORD*`…) are masked in
  the Overview tab.
