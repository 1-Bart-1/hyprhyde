# Changelog

## Unreleased

### Added

- `hyprhyde hide` collapses the active window into a round bubble in a screen corner; `hyprhyde daemon` shows the bubbles of the active workspace and restores a window when its bubble is clicked.
- A systemd user unit, `hyprhyde.service`, installed by `make install` and the Arch package: it restarts the daemon if it crashes and sends its errors to the journal.

### Changed

- The daemon draws with GTK's CPU renderer unless `GSK_RENDERER` is set, and keeps a dismissed bubble's window for the next bubble instead of destroying it. Together these end a crash in the NVIDIA GL driver when a bubble went away.
