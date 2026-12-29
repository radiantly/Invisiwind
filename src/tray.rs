//! System tray icon so closing the window can keep Invisiwind running in the background.

use std::io::Cursor;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use eframe::egui::{self, ViewportCommand};
use image::{GenericImageView, ImageFormat, ImageReader};
use tracing::{debug, warn};
use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem},
};

/// Keeps the tray icon alive for as long as it is stored.
pub struct Tray {
    _icon: TrayIcon,
}

/// Creates the tray icon and routes its clicks and menu entries to the egui viewport.
pub fn setup(ctx: &egui::Context, quit_requested: Arc<AtomicBool>) -> Option<Tray> {
    let icon = load_icon()?;

    let menu = Menu::new();
    let show_item = MenuItem::with_id("show", "Open Invisiwind", true, None);
    let quit_item = MenuItem::with_id("quit", "Quit", true, None);
    if let Err(err) = menu.append_items(&[&show_item, &quit_item]) {
        warn!("Failed to build tray menu: {err}");
        return None;
    }

    let show_id = show_item.id().clone();
    let quit_id = quit_item.id().clone();

    let icon = match TrayIconBuilder::new()
        .with_tooltip("Invisiwind")
        .with_icon(icon)
        .with_menu(Box::new(menu))
        // Left click reopens the window; right click opens the menu.
        .with_menu_on_left_click(false)
        .build()
    {
        Ok(icon) => icon,
        Err(err) => {
            warn!("Failed to create tray icon: {err}");
            return None;
        }
    };

    let click_ctx = ctx.clone();
    TrayIconEvent::set_event_handler(Some(move |event| match event {
        TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        }
        | TrayIconEvent::DoubleClick {
            button: MouseButton::Left,
            ..
        } => show_window(&click_ctx),
        _ => {}
    }));

    let menu_ctx = ctx.clone();
    MenuEvent::set_event_handler(Some(Arc::new(move |event| {
        if event.id == show_id {
            show_window(&menu_ctx);
        } else if event.id == quit_id {
            debug!("Quit requested from tray");
            quit_requested.store(true, Ordering::SeqCst);
            menu_ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    })));

    Some(Tray { _icon: icon })
}

fn show_window(ctx: &egui::Context) {
    debug!("Showing window from tray");
    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(ViewportCommand::Focus);
    ctx.request_repaint();
}

fn load_icon() -> Option<Icon> {
    let image = ImageReader::with_format(
        Cursor::new(include_bytes!("../Misc/invicon.ico")),
        ImageFormat::Ico,
    )
    .decode()
    .ok()?;

    // The tray wants a small icon; keep the aspect ratio intact.
    let resized = image.resize(32, 32, image::imageops::FilterType::Lanczos3);
    let (width, height) = resized.dimensions();
    match Icon::from_rgba(resized.into_rgba8().into_raw(), width, height) {
        Ok(icon) => Some(icon),
        Err(err) => {
            warn!("Failed to decode tray icon: {err}");
            None
        }
    }
}
