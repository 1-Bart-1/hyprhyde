//! Hidden windows wait in `special:hyprhyde-<origin workspace address>`, so the workspace they wait
//! in is the only record of where they came from.

use crate::hyprland::{self, Client};
use std::io;

const PREFIX: &str = "special:hyprhyde-";

/// Address of the special workspace parking windows hidden from the workspace at `origin`.
fn parking_workspace(origin: &str) -> String {
    format!("{PREFIX}{origin}")
}

/// Address of the origin of the parking workspace at `address`, or `None` for any other workspace.
pub fn origin_workspace(address: &str) -> Option<&str> {
    address.strip_prefix(PREFIX).filter(|origin| !origin.is_empty())
}

/// Lua value selecting the workspace at `address`: its number, or `name:` for a named one.
fn workspace_lua(address: &str) -> String {
    if address.bytes().all(|byte| byte.is_ascii_digit()) {
        address.into()
    } else {
        hyprland::lua_string(&format!("name:{address}"))
    }
}

/// Lua dispatch moving the window at `address` to `workspace`, a Lua value, without following it.
fn move_lua(address: &str, workspace: &str) -> String {
    let window = hyprland::window_lua(address);
    format!("hl.dsp.window.move({{ workspace = {workspace}, follow = false, window = {window} }})")
}

/// Lua dispatch parking `window`, or `None` when it already sits on a special workspace.
fn hide_lua(window: &Client) -> Option<String> {
    if window.workspace.address.starts_with("special:") {
        return None;
    }
    let parking = parking_workspace(&window.workspace.address);
    Some(move_lua(&window.address, &hyprland::lua_string(&parking)))
}

/// Park the focused window; does nothing without one or on a special workspace.
pub fn hide_active() -> io::Result<()> {
    match hyprland::active_window()?.as_ref().and_then(hide_lua) {
        Some(expression) => hyprland::dispatch(&expression),
        None => Ok(()),
    }
}

/// Move the window at `address` onto the workspace at address `workspace` and focus it.
pub fn restore(address: &str, workspace: &str) -> io::Result<()> {
    hyprland::dispatch(&move_lua(address, &workspace_lua(workspace)))?;
    let window = hyprland::window_lua(address);
    hyprland::dispatch(&format!("hl.dsp.focus({{ window = {window} }})"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hyprland::WorkspaceRef;

    fn window_on(workspace: &str) -> Client {
        Client {
            address: "0x55ab".into(),
            class: "kitty".into(),
            title: "~".into(),
            workspace: WorkspaceRef { address: workspace.into() },
        }
    }

    #[test]
    fn origin_survives_the_round_trip_through_the_parking_workspace() {
        for origin in ["1", "4", "10", "foo", "my work", "[dev]"] {
            assert_eq!(origin_workspace(&parking_workspace(origin)), Some(origin));
        }
        assert_eq!(parking_workspace("4"), "special:hyprhyde-4");
    }

    #[test]
    fn other_workspaces_have_no_origin() {
        for address in ["4", "special:scratchpad", "special:hyprhyde-", "hyprhyde-4"] {
            assert_eq!(origin_workspace(address), None, "{address}");
        }
    }

    #[test]
    fn hiding_parks_the_window_under_its_workspace_address() {
        assert_eq!(
            hide_lua(&window_on("4")).unwrap(),
            "hl.dsp.window.move({ workspace = \"special:hyprhyde-4\", follow = false, \
             window = assert(hl.get_window(\"address:0x55ab\")) })"
        );
        assert!(hide_lua(&window_on("[dev]")).unwrap().contains(r#""special:hyprhyde-[dev]""#));
    }

    #[test]
    fn hiding_on_a_special_workspace_does_nothing() {
        assert_eq!(hide_lua(&window_on("special:scratchpad")), None);
        assert_eq!(hide_lua(&window_on("special:hyprhyde-4")), None);
    }

    #[test]
    fn restoring_selects_numbered_workspaces_by_number_and_others_by_name() {
        assert_eq!(workspace_lua("4"), "4");
        assert_eq!(workspace_lua("foo"), r#""name:foo""#);
        assert_eq!(workspace_lua("+5"), r#""name:+5""#);
        assert_eq!(
            move_lua("0x55ab", &workspace_lua("4")),
            "hl.dsp.window.move({ workspace = 4, follow = false, \
             window = assert(hl.get_window(\"address:0x55ab\")) })"
        );
    }
}
