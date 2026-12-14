//! While the Windows service runs Observer, `observer.exe` started in a session opens the panel
//! and keeps an icon in the notification area that opens it again. Closing the icon leaves the
//! service as it is: the service has no window, and nothing of the session reaches it.

use std::io;
use std::net::SocketAddr;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use observer_platform::MessageLoop;
use tracing::warn;
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use super::{open, text};
use crate::setup;

const TICK: Duration = Duration::from_secs(1);
/// The executable's own icon, as the status window's tray uses it.
const ICON_RESOURCE: u16 = 1;

/// Opens the panel, then shows the icon until it is closed.
pub fn run(listen: SocketAddr) -> io::Result<()> {
    let panel = setup::panel_url(listen);
    open(&panel);
    let (closed, close) = mpsc::channel();
    let icon = MessageLoop::spawn(
        "observer-companion",
        TICK,
        move |waker| Companion::new(panel, listen.port(), waker, closed),
        Companion::refresh,
    )?;
    let _ = close.recv();
    icon.waker().quit();
    icon.join();
    Ok(())
}

enum Event {
    Click,
    Menu(MenuId),
}

struct Companion {
    panel: String,
    /// Dropped on this thread as the loop ends, which takes the icon out of the notification area.
    icon: Option<TrayIcon>,
    open_panel: MenuItem,
    close: MenuItem,
    events: mpsc::Receiver<Event>,
    closed: mpsc::Sender<()>,
}

impl Companion {
    fn new(panel: String, port: u16, waker: observer_platform::Waker, closed: mpsc::Sender<()>) -> Self {
        let open_panel = MenuItem::new(text::words().open_panel(), true, None);
        let close = MenuItem::new(text::words().close_icon(), true, None);
        let menu = Menu::new();
        if let Err(error) = menu.append_items(&[&open_panel, &PredefinedMenuItem::separator(), &close]) {
            warn!(%error, "cannot build the tray icon's menu");
        }

        // The handlers run wherever tray-icon calls them: they only pass the event on.
        let (events, received) = mpsc::channel();
        let clicks = events.clone();
        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let _ = clicks.send(Event::Click);
                waker.wake();
            }
        }));
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            let _ = events.send(Event::Menu(event.id));
            waker.wake();
        })));

        let icon = Icon::from_resource(ICON_RESOURCE, None)
            .map_err(|error| error.to_string())
            .and_then(|icon| {
                TrayIconBuilder::new()
                    .with_icon(icon)
                    .with_menu(Box::new(menu))
                    .with_menu_on_left_click(false)
                    .with_tooltip(text::words().service_tooltip(port))
                    .build()
                    .map_err(|error| error.to_string())
            })
            .inspect_err(|error| warn!(%error, "the tray icon could not be shown"))
            .ok();
        let companion = Self {
            panel,
            icon,
            open_panel,
            close,
            events: received,
            closed,
        };
        if companion.icon.is_none() {
            // Nothing would ever close it.
            let _ = companion.closed.send(());
        }
        companion
    }

    fn refresh(&mut self) {
        while let Ok(event) = self.events.try_recv() {
            match event {
                Event::Click => open(&self.panel),
                Event::Menu(id) if id == *self.open_panel.id() => open(&self.panel),
                Event::Menu(id) if id == *self.close.id() => {
                    self.icon = None;
                    let _ = self.closed.send(());
                }
                Event::Menu(_) => {}
            }
        }
    }
}
