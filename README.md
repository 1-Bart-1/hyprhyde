# hyprhyde

Collapse Hyprland windows into small floating bubbles; click a bubble to bring the window back.

No bar and no tray: each hidden window becomes one round bubble showing its app icon, stacked in a corner of the screen.

## Features

- `hyprhyde hide` collapses the active window into a 44 px bubble in the bottom-right corner.
- Clicking a bubble brings the window back onto the workspace you are on and focuses it.
- Bubbles belong to the workspace the window was hidden from: switch workspace and you see that workspace's bubbles instead. With no bubbles nothing is on screen and nothing takes clicks.
- On several monitors the bubbles show on the focused monitor, for its active workspace.
- The window title is the bubble's tooltip; bubbles fade in and out and light up on hover (Catppuccin Mocha colours).
- No state file: a hidden window waits in the special workspace `special:hyprhyde-<workspace>`, named after its workspace's number, or the name a named workspace was created under, so a restarted daemon shows the bubbles left from before.

## Dependencies

| Type    | Packages                                  |
|---------|-------------------------------------------|
| Runtime | `hyprland` (>= 0.57) `gtk4` `gtk4-layer-shell` `systemd` (for the user unit) |
| Build   | `cargo`                                   |

## Install

### From source

```sh
make build
make install   # installs to ~/.local/bin/ and the systemd unit to ~/.config/systemd/user/
```

### Arch Linux

A `PKGBUILD` in `arch/` builds a package from this repository:

```sh
cd arch
makepkg -si
```

## Usage

```
hyprhyde <command>
```

| Command  | Description                                                  |
|----------|--------------------------------------------------------------|
| `hide`   | Collapse the active window into a bubble                     |
| `daemon` | Show the bubbles and follow Hyprland's events                |
| `help`   | Show usage                                                   |
| `version`| Print the version                                            |

`hyprhyde daemon --corner <corner>` puts the bubbles in another corner: `bottom-right` (default), `bottom-left`, `top-right` or `top-left`.

Hiding does nothing when no window is focused or when the focused window is on a special workspace.

## Hyprland integration

hyprhyde talks to Hyprland over its UNIX sockets: `.socket.sock` for queries and dispatches, `.socket2.sock` for events. It needs Hyprland 0.57 or newer, which reports the address a workspace keeps when it is renamed.

Keybind in your `hyprland.lua`:

```lua
hl.bind("SUPER + H", hl.dsp.exec_cmd("hyprhyde hide"))
```

Start the daemon on login with its systemd user unit, which restarts it if it crashes and sends its errors to the journal (`journalctl --user -u hyprhyde`):

```sh
systemctl --user daemon-reload
systemctl --user enable --now hyprhyde.service
```

The unit starts with `graphical-session.target`, which a session launched through uwsm reaches.

The daemon draws its bubbles with GTK's CPU renderer, so it never wakes the GPU; set `GSK_RENDERER` in its environment to choose another.

## Testing

`make test` runs the unit tests. `make e2e` runs hyprhyde against a real Hyprland in a QEMU guest built from an Arch container (needs Docker; uses KVM when `/dev/kvm` is writable). It hides, hovers and clicks through a virtual pointer, aborts the daemon under its systemd unit to see it come back, and leaves screenshots, logs and `results.txt` in `tests/e2e/out`.

## License

MIT
