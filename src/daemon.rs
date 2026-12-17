//! The bubble daemon: one small layer-shell window per hidden window of the active workspace.

use crate::hyprland::{self, ActiveWorkspace, Client};
use crate::{icon, parking};
use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io;
use std::rc::Rc;
use std::str::FromStr;
use std::time::Duration;

/// Width and height of a bubble, border included [px].
const BUBBLE_SIZE: i32 = 44;
const BUBBLE_BORDER: i32 = 1;
const BUBBLE_GAP: i32 = 8;
const SCREEN_MARGIN: i32 = 16;
const ANIMATION_MS: u32 = 180;

/// Style sheet of the bubbles.
fn css() -> String {
    let content_size = BUBBLE_SIZE - 2 * BUBBLE_BORDER;
    format!(
        "
window.hyprhyde {{ background: none; }}
.bubble {{
    min-width: {content_size}px; min-height: {content_size}px; padding: 0; border-radius: 9999px;
    background: alpha(#1e1e2e, 0.85); background-image: none; box-shadow: none;
    border: {BUBBLE_BORDER}px solid #45475a;
    transition: background-color 150ms ease, border-color 150ms ease;
}}
.bubble:hover {{ background-color: alpha(#313244, 0.95); border-color: #89b4fa; }}
"
    )
}

/// Events after which the set of bubbles may have changed.
const REFRESH_EVENTS: [&str; 8] = [
    "workspacev2",
    "focusedmonv2",
    "movewindowv2",
    "closewindow",
    "windowtitlev2",
    "moveworkspacev2",
    "monitoradded",
    "monitorremoved",
];

/// Screen corner the bubbles stack from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Corner {
    vertical: Edge,
    horizontal: Edge,
}

impl FromStr for Corner {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        let (vertical, horizontal) = match name {
            "bottom-right" => (Edge::Bottom, Edge::Right),
            "bottom-left" => (Edge::Bottom, Edge::Left),
            "top-right" => (Edge::Top, Edge::Right),
            "top-left" => (Edge::Top, Edge::Left),
            _ => return Err(format!("unknown corner {name:?}")),
        };
        Ok(Self { vertical, horizontal })
    }
}

/// The `clients` hidden from the workspace at address `origin`, in their order.
fn hidden_from(origin: &str, clients: Vec<Client>) -> Vec<Client> {
    clients
        .into_iter()
        .filter(|client| parking::origin_workspace(&client.workspace.address) == Some(origin))
        .collect()
}

/// The workspace whose hidden windows have bubbles, and the monitor showing them.
#[derive(Clone, PartialEq)]
struct Place {
    workspace: String,
    monitor: gdk::Monitor,
}

/// One hidden window's bubble on screen.
struct Bubble {
    place: Place,
    window: gtk::Window,
    revealer: gtk::Revealer,
}

/// The bubbles on screen, keyed by window address, and unmapped bubble windows to reuse.
struct Bubbles {
    app: gtk::Application,
    corner: Corner,
    shown: HashMap<String, Bubble>,
    spare: Rc<RefCell<Vec<gtk::Window>>>,
}

impl Bubbles {
    /// Make the bubbles on screen those of `hidden` at `place`, stacked in its order.
    fn show(&mut self, place: &Place, hidden: &[Client]) {
        let stale = self.shown.extract_if(|address, bubble| {
            bubble.place != *place || !hidden.iter().any(|client| client.address == *address)
        });
        stale.for_each(|(_, bubble)| dismiss(bubble, &self.spare));
        for (slot, client) in hidden.iter().enumerate() {
            let bubble = self.shown.entry(client.address.clone()).or_insert_with(|| {
                let unused = self.spare.borrow_mut().pop();
                let window = unused.unwrap_or_else(|| bubble_window(&self.app, self.corner));
                open(window, place, client)
            });
            bubble.revealer.set_tooltip_text(Some(&client.title));
            bubble.window.set_margin(self.corner.vertical, slot_margin(slot));
        }
    }

    /// Take every bubble off the screen.
    fn clear(&mut self) {
        self.shown.drain().for_each(|(_, bubble)| dismiss(bubble, &self.spare));
    }
}

/// A new, unmapped layer-shell window for a bubble in `corner`.
fn bubble_window(app: &gtk::Application, corner: Corner) -> gtk::Window {
    let window = gtk::Window::builder().application(app).css_classes(["hyprhyde"]).build();
    window.init_layer_shell();
    window.set_namespace(Some("hyprhyde"));
    window.set_layer(Layer::Top);
    window.set_keyboard_mode(KeyboardMode::None);
    window.set_anchor(corner.vertical, true);
    window.set_anchor(corner.horizontal, true);
    window.set_margin(corner.horizontal, SCREEN_MARGIN);
    window
}

/// Show a bubble for the hidden `client` at `place` in the unmapped `window`, fading in.
fn open(window: gtk::Window, place: &Place, client: &Client) -> Bubble {
    window.set_monitor(Some(&place.monitor));

    let image = icon::image_for_class(&client.class);
    image.set_pixel_size(BUBBLE_SIZE / 2);
    let button = gtk::Button::builder().child(&image).css_classes(["bubble"]).build();
    let (address, workspace) = (client.address.clone(), place.workspace.clone());
    button.connect_clicked(move |_| {
        if let Err(error) = parking::restore(&address, &workspace) {
            eprintln!("hyprhyde: restoring {address}: {error}");
        }
    });
    let revealer = gtk::Revealer::builder()
        .transition_type(gtk::RevealerTransitionType::Crossfade)
        .transition_duration(ANIMATION_MS)
        .child(&button)
        .build();
    window.set_child(Some(&revealer));
    window.present();
    revealer.set_reveal_child(true);
    Bubble { place: place.clone(), window, revealer }
}

/// Fade `bubble` out, deaf to clicks, then unmap its window and put it in `spare`.
fn dismiss(bubble: Bubble, spare: &Rc<RefCell<Vec<gtk::Window>>>) {
    bubble.revealer.set_can_target(false);
    bubble.revealer.set_reveal_child(false);
    let (window, spare) = (bubble.window, Rc::clone(spare));
    glib::timeout_add_local_once(Duration::from_millis(ANIMATION_MS.into()), move || {
        window.set_visible(false);
        spare.borrow_mut().push(window);
    });
}

/// Distance from the corner's vertical edge to the bubble in `slot` [px].
fn slot_margin(slot: usize) -> i32 {
    SCREEN_MARGIN + slot as i32 * (BUBBLE_SIZE + BUBBLE_GAP)
}

/// The GDK monitor whose connector is Hyprland's monitor `name`.
fn monitor_named(name: &str) -> Option<gdk::Monitor> {
    let monitors = gdk::Display::default()?.monitors();
    monitors
        .iter::<gdk::Monitor>()
        .filter_map(Result::ok)
        .find(|monitor| monitor.connector().as_deref() == Some(name))
}

/// Query Hyprland and update the bubbles, reporting a failed query on stderr.
fn refresh(bubbles: &RefCell<Bubbles>) {
    if let Err(error) = try_refresh(bubbles) {
        eprintln!("hyprhyde: {error}");
    }
}

/// Show the bubbles of the focused monitor's active workspace, or none while GDK does not know
/// that monitor.
fn try_refresh(bubbles: &RefCell<Bubbles>) -> io::Result<()> {
    let active: ActiveWorkspace = hyprland::query("j/activeworkspace")?;
    let Some(monitor) = monitor_named(&active.monitor) else {
        bubbles.borrow_mut().clear();
        return Ok(());
    };
    let hidden = hidden_from(&active.address, hyprland::query("j/clients")?);
    let place = Place { workspace: active.address, monitor };
    bubbles.borrow_mut().show(&place, &hidden);
    Ok(())
}

/// Refresh whenever GDK learns which connector a monitor joining `monitors` is on.
fn follow_monitors(monitors: &gio::ListModel, bubbles: &Rc<RefCell<Bubbles>>) {
    let bubbles = Rc::clone(bubbles);
    monitors.connect_items_changed(move |monitors, position, _, added| {
        for index in position..position + added {
            let Some(monitor) = monitors.item(index).and_downcast::<gdk::Monitor>() else {
                continue;
            };
            let bubbles = Rc::clone(&bubbles);
            monitor.connect_connector_notify(move |_| {
                // GDK can emit this inside a roundtrip made while the bubbles are borrowed.
                let bubbles = Rc::clone(&bubbles);
                glib::idle_add_local_once(move || refresh(&bubbles));
            });
        }
    });
}

/// Refresh after each Hyprland event that can move a bubble, until Hyprland closes the socket.
async fn follow_events(bubbles: Rc<RefCell<Bubbles>>) -> Result<(), glib::Error> {
    let path = hyprland::event_socket()
        .map_err(|error| glib::Error::new(gio::IOErrorEnum::NotFound, &error.to_string()))?;
    let connection =
        gio::SocketClient::new().connect_future(&gio::UnixSocketAddress::new(&path)).await?;
    let lines = gio::DataInputStream::new(&connection.input_stream());
    refresh(&bubbles);
    while let Some(line) = lines.read_line_future(glib::Priority::DEFAULT).await? {
        if hyprland::event_name(&line).is_some_and(|name| REFRESH_EVENTS.contains(&name)) {
            refresh(&bubbles);
        }
    }
    Ok(())
}

/// Run the daemon until Hyprland goes away, drawing with GTK's CPU renderer unless
/// `GSK_RENDERER` names one; returns the process exit code, a failure when Hyprland's events
/// could not be followed.
pub fn run(corner: Corner) -> glib::ExitCode {
    if std::env::var_os("GSK_RENDERER").is_none() {
        // SAFETY: GTK has not started yet, so this is the only thread.
        unsafe { std::env::set_var("GSK_RENDERER", "cairo") };
    }
    let app = gtk::Application::builder().application_id("io.github.hyprhyde").build();
    let exit_code = Rc::new(Cell::new(glib::ExitCode::SUCCESS));
    let startup_exit_code = Rc::clone(&exit_code);
    app.connect_startup(move |app| {
        let display = gdk::Display::default().expect("a display");
        let provider = gtk::CssProvider::new();
        provider.load_from_string(&css());
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        let hold = app.hold();
        let bubbles = Rc::new(RefCell::new(Bubbles {
            app: app.clone(),
            corner,
            shown: HashMap::new(),
            spare: Rc::default(),
        }));
        follow_monitors(&display.monitors(), &bubbles);
        let (app, exit_code) = (app.clone(), Rc::clone(&startup_exit_code));
        glib::spawn_future_local(async move {
            if let Err(error) = follow_events(bubbles).await {
                eprintln!("hyprhyde: {error}");
                exit_code.set(glib::ExitCode::FAILURE);
            }
            drop(hold);
            app.quit();
        });
    });
    app.connect_activate(|_| {});
    match app.run_with_args::<&str>(&[]) {
        glib::ExitCode::SUCCESS => exit_code.get(),
        failure => failure,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hyprland::WorkspaceRef;

    fn client(address: &str, workspace: &str) -> Client {
        Client {
            address: address.into(),
            class: "kitty".into(),
            title: format!("title of {address}"),
            workspace: WorkspaceRef { address: workspace.into() },
        }
    }

    #[test]
    fn only_windows_hidden_from_the_active_workspace_get_bubbles() {
        let clients = vec![
            client("0x1", "special:hyprhyde-4"),
            client("0x2", "special:hyprhyde-5"),
            client("0x3", "4"),
            client("0x4", "special:scratchpad"),
            client("0x5", "special:hyprhyde-4"),
        ];
        let hidden = hidden_from("4", clients);
        let addresses: Vec<&str> = hidden.iter().map(|client| client.address.as_str()).collect();
        assert_eq!(addresses, ["0x1", "0x5"]);
    }

    #[test]
    fn corners_parse_from_their_names() {
        assert_eq!(
            "bottom-right".parse(),
            Ok(Corner { vertical: Edge::Bottom, horizontal: Edge::Right })
        );
        assert_eq!("top-left".parse(), Ok(Corner { vertical: Edge::Top, horizontal: Edge::Left }));
        for bad in ["", "bottom", "left-top", "bottom-middle"] {
            assert!(bad.parse::<Corner>().is_err(), "{bad}");
        }
    }

    #[test]
    fn bubbles_stack_away_from_the_corner() {
        assert_eq!(slot_margin(0), 16);
        assert_eq!(slot_margin(2), 16 + 2 * 52);
    }
}
