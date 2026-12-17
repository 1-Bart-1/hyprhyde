//! Hyprland IPC over its UNIX sockets: requests, JSON queries, Lua dispatches and event lines.

use serde::Deserialize;
use serde::de::DeserializeOwned;
use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;

/// A workspace as Hyprland reports it inside other objects.
#[derive(Deserialize)]
pub struct WorkspaceRef {
    /// Its number, or the name it was created under; renaming the workspace leaves it as it is.
    pub address: String,
}

/// Reply to `j/activeworkspace`: the active workspace of the focused monitor.
#[derive(Deserialize)]
pub struct ActiveWorkspace {
    /// As `WorkspaceRef::address`.
    pub address: String,
    pub monitor: String,
}

/// One entry of `j/clients`, or the reply to `j/activewindow`.
#[derive(Deserialize)]
pub struct Client {
    pub address: String,
    pub class: String,
    pub title: String,
    pub workspace: WorkspaceRef,
}

/// Directory holding this Hyprland instance's sockets.
fn socket_dir() -> io::Result<PathBuf> {
    let variable = |name: &str| {
        std::env::var(name).map_err(|_| {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("{name} is not set; is Hyprland running?"),
            )
        })
    };
    Ok(PathBuf::from(variable("XDG_RUNTIME_DIR")?)
        .join("hypr")
        .join(variable("HYPRLAND_INSTANCE_SIGNATURE")?))
}

/// Path of the event socket (`.socket2.sock`).
pub fn event_socket() -> io::Result<PathBuf> {
    Ok(socket_dir()?.join(".socket2.sock"))
}

/// Send one request to `.socket.sock` and return the full reply, as `read_reply` decodes it.
fn request(command: &str) -> io::Result<String> {
    let mut stream = UnixStream::connect(socket_dir()?.join(".socket.sock"))?;
    stream.write_all(command.as_bytes())?;
    stream.shutdown(std::net::Shutdown::Write)?;
    read_reply(stream)
}

/// Read `stream` to its end as UTF-8, with U+FFFD for what is not.
fn read_reply(mut stream: impl Read) -> io::Result<String> {
    let mut reply = Vec::new();
    stream.read_to_end(&mut reply)?;
    Ok(String::from_utf8_lossy(&reply).into_owned())
}

/// Run a JSON query such as `j/clients` and decode the reply.
pub fn query<T: DeserializeOwned>(command: &str) -> io::Result<T> {
    let reply = request(command)?;
    serde_json::from_str(&reply).map_err(|error| {
        io::Error::new(io::ErrorKind::InvalidData, format!("{command}: {error}: {reply}"))
    })
}

/// The focused window, or `None` when nothing is focused.
pub fn active_window() -> io::Result<Option<Client>> {
    decode_active_window(query("j/activewindow")?)
}

/// Decode a `j/activewindow` reply, where `{}` means nothing is focused.
fn decode_active_window(reply: serde_json::Value) -> io::Result<Option<Client>> {
    if reply.as_object().is_some_and(serde_json::Map::is_empty) {
        return Ok(None);
    }
    serde_json::from_value(reply).map(Some).map_err(|error| {
        io::Error::new(io::ErrorKind::InvalidData, format!("j/activewindow: {error}"))
    })
}

/// Run a Lua dispatcher expression such as `hl.dsp.focus({ ... })`.
pub fn dispatch(expression: &str) -> io::Result<()> {
    let reply = request(&format!("dispatch {expression}"))?;
    if reply.trim() == "ok" {
        Ok(())
    } else {
        Err(io::Error::other(format!("dispatch {expression}: {}", reply.trim())))
    }
}

/// Lua string literal for the one-line `text`.
pub fn lua_string(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', r"\\").replace('"', r#"\""#))
}

/// Lua expression selecting the window at `address`, failing the dispatch if it is gone.
pub fn window_lua(address: &str) -> String {
    format!("assert(hl.get_window({}))", lua_string(&format!("address:{address}")))
}

/// Name of an event line `name>>data`, or `None` for a malformed line. The data may be cut
/// inside a UTF-8 character.
pub fn event_name(line: &[u8]) -> Option<&str> {
    let end = line.windows(2).position(|pair| pair == b">>")?;
    std::str::from_utf8(&line[..end]).ok().filter(|name| !name.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_name_is_the_part_before_the_separator() {
        assert_eq!(event_name(b"workspacev2>>4,4"), Some("workspacev2"));
        assert_eq!(event_name(b"windowtitlev2>>55aa,a >> b"), Some("windowtitlev2"));
        assert_eq!(event_name(b"closewindow>>"), Some("closewindow"));
    }

    #[test]
    fn an_event_cut_inside_a_character_keeps_its_name() {
        assert_eq!(event_name(b"windowtitlev2>>55aa,caf\xc3"), Some("windowtitlev2"));
    }

    #[test]
    fn a_reply_with_invalid_utf8_still_reads() {
        assert_eq!(read_reply(&b"caf\xe9 {}"[..]).unwrap(), "caf\u{fffd} {}");
    }

    #[test]
    fn malformed_event_lines_have_no_name() {
        assert_eq!(event_name(b""), None);
        assert_eq!(event_name(b"garbage"), None);
        assert_eq!(event_name(b">>data"), None);
    }

    #[test]
    fn window_lua_selects_by_address() {
        assert_eq!(window_lua("0x55ab"), r#"assert(hl.get_window("address:0x55ab"))"#);
    }

    #[test]
    fn lua_strings_hold_brackets_quotes_and_backslashes() {
        assert_eq!(lua_string("[dev]"), r#""[dev]""#);
        assert_eq!(lua_string(r#"a"b\c"#), r#""a\"b\\c""#);
    }

    #[test]
    fn a_renamed_active_workspace_decodes_to_its_address() {
        let json = r#"{"address":"4","id":4,"type":"normal","name":"web","monitor":"Virtual-1",
            "monitorID":0,"windows":1,"hasfullscreen":false}"#;
        let active: ActiveWorkspace = serde_json::from_str(json).unwrap();
        assert_eq!((active.address.as_str(), active.monitor.as_str()), ("4", "Virtual-1"));
    }

    #[test]
    fn clients_decode_on_regular_and_special_workspaces() {
        // Hyprland 0.57 writes no `id` for a client on a special workspace.
        let json = r#"[{"address":"0x55ab","mapped":true,"class":"kitty","title":"~",
            "workspace":{"address":"special:hyprhyde-4","type":"special","name":"special:hyprhyde-4"}},
            {"address":"0x55ac","class":"firefox","title":"web",
            "workspace":{"address":"2","type":"normal","id":2,"name":"2"}}]"#;
        let clients: Vec<Client> = serde_json::from_str(json).unwrap();
        assert_eq!(clients[0].workspace.address, "special:hyprhyde-4");
        assert_eq!(clients[1].workspace.address, "2");
        assert_eq!(clients[1].class, "firefox");
    }

    #[test]
    fn active_window_is_none_only_when_nothing_is_focused() {
        assert!(decode_active_window(serde_json::json!({})).unwrap().is_none());
        let on_special = serde_json::json!({"address": "0x55ab", "class": "kitty", "title": "~",
            "workspace": {"address": "special:hyprhyde-4", "type": "special",
                          "name": "special:hyprhyde-4"}});
        assert!(decode_active_window(on_special).unwrap().is_some());
        assert!(decode_active_window(serde_json::json!({"address": "0x55ab"})).is_err());
    }
}
