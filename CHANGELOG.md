# Changelog

## Unreleased

### Added

- `hyprhyde hide` collapses the active window into a round bubble in a screen corner; `hyprhyde daemon` shows the bubbles of the active workspace and restores a window when its bubble is clicked.
- A systemd user unit, `hyprhyde.service`, installed by `make install` and the Arch package: it restarts the daemon if it crashes and sends its errors to the journal.

### Changed

- The daemon draws with GTK's CPU renderer unless `GSK_RENDERER` is set, and keeps a dismissed bubble's window for the next bubble instead of destroying it. Together these end a crash in the NVIDIA GL driver when a bubble went away.
- Hyprland 0.57 is the oldest supported version.

### Fixed

- A window hidden from a renamed workspace comes back to that workspace, not to a new one of the same name, and renaming a workspace keeps its bubbles.
- `hyprhyde hide` works on a workspace whose name ends in `]`.
- A long window title cut inside a non-ASCII character no longer ends the daemon.
- A bubble no longer opens on another monitor when its own was plugged in a moment ago, and the last workspace's bubbles do not stay up meanwhile.
- `hyprhyde daemon` exits with a failure when it cannot follow Hyprland's events, and its unit restarts it a second later, however often it fails.
- A bubble is 44 px wide with its border, not 46 px, and takes no clicks while it fades out.
- A desktop file with an empty icon or `StartupWMClass` no longer decides a bubble's icon.
