# ziti-desktop

Desktop app for the [OpenZiti](https://openziti.io) tunnel daemon `ziti-edge-tunnel` on Linux.

The app does not carry traffic. It connects to the command socket of a running `ziti-edge-tunnel` service and shows its state. It can:

- add and remove identities,
- list the services of each identity and check their health,
- sign in identities that use an external identity provider,
- pause the tunnel,
- show tunnel events and the service log,
- send desktop notifications for sign-in prompts and service changes.

Linux on x86_64 and arm64 is supported. Windows support is in testing: the app talks to the daemon over named pipes, but there is no signed installer yet. macOS is not supported yet.

## Install

The app needs `ziti-edge-tunnel` 1.22.1 or newer. The packages of this repository do not contain it. Install it from the OpenZiti package repository as described in the [OpenZiti Linux tunneler documentation](https://openziti.io/docs/reference/tunnelers/linux/), then enable the service:

```sh
sudo systemctl enable --now ziti-edge-tunnel
```

Download the package for your system from the [releases](https://github.com/chronolite-technologies/ziti-desktop/releases) and install it:

```sh
sudo apt install ./ziti-desktop_*_amd64.deb      # Debian, Ubuntu
sudo dnf install ./ziti-desktop-*.x86_64.rpm     # Fedora, RHEL
```

The `.AppImage` runs without installation. It declares no dependencies.

The app shows the daemon version under Settings. It warns on the start page when the daemon is older than 1.22.1.

## Build from source

Requirements:

- Node.js 24 (see `.nvmrc`) and pnpm 10 (see `packageManager` in `package.json`)
- Rust stable
- The Tauri system libraries, see the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/). The tray icon also needs `libayatana-appindicator3-dev` (Debian, Ubuntu) or `libayatana-appindicator-gtk3-devel` (Fedora).

```sh
pnpm install --frozen-lockfile
pnpm check                          # lint, typecheck, frontend tests
(cd src-tauri && cargo test)        # Rust tests
pnpm tauri:dev                      # run against the local daemon
pnpm tauri build --bundles rpm      # or deb, appimage
```

The packages are written to `src-tauri/target/release/bundle/`.

## Repository layout

| Path | Content |
|---|---|
| `app/` | Nuxt 4 frontend |
| `src-tauri/` | Tauri 2 backend in Rust: daemon socket client, tray, settings |
| `tests/` | Frontend tests |
| `scripts/` | End-to-end and package install tests |

## Contributing and security

See `CONTRIBUTING.md`. Report security problems as described in `SECURITY.md`.

## License

Apache-2.0, see `LICENSE`.
