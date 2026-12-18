use crate::context_menu::{
    ContextMenuAnchor, ContextMenuItem, ContextMenuSpec, ContextMenuWindow, MenuIcon, MenuItemTone,
};
use expressive_core::tray::{TrayHandle, TrayItem, TrayMenuEntry};
use gtk4::glib;
use std::rc::Rc;
use std::sync::Arc;

/// Thin DBusMenu adapter that opens System Tray right-click menus through the shared
/// reusable `ContextMenuWindow`.
pub struct TrayContextMenuController {
    menu_win: Rc<ContextMenuWindow>,
    tray_handle: Arc<TrayHandle>,
    rt: tokio::runtime::Handle,
    side_by_side: bool,
}

impl TrayContextMenuController {
    pub fn new(
        menu_win: Rc<ContextMenuWindow>,
        tray_handle: Arc<TrayHandle>,
        rt: tokio::runtime::Handle,
        side_by_side: bool,
    ) -> Rc<Self> {
        Rc::new(Self {
            menu_win,
            tray_handle,
            rt,
            side_by_side,
        })
    }

    pub fn open_for_item(self: &Rc<Self>, item: &TrayItem, anchor_x: f64) {
        if item.menu_path.is_empty() {
            self.tray_handle
                .activate(item.service.clone(), item.object_path.clone());
            return;
        }

        let service = item.service.clone();
        let menu_path = item.menu_path.clone();
        let source_key = item.key.clone();
        let this = Rc::clone(self);
        let rt = self.rt.clone();

        glib::spawn_future_local(async move {
            let svc_fetch = service.clone();
            let mp_fetch = menu_path.clone();
            let entries = rt
                .spawn(async move { TrayHandle::fetch_menu(&svc_fetch, &mp_fetch).await })
                .await
                .unwrap_or_default();

            let items = convert_entries(&entries, &this.tray_handle, &service, &menu_path);
            if items.is_empty() {
                return;
            }

            let anchor = if this.side_by_side {
                ContextMenuAnchor::BottomCenter {
                    x: anchor_x,
                    bottom_margin: 6.0,
                }
            } else {
                ContextMenuAnchor::TopCenter {
                    x: anchor_x,
                    top_margin: 6.0,
                }
            };

            this.menu_win.open(ContextMenuSpec {
                source_key: Some(source_key),
                width: 224.0,
                row_height: 34,
                anchor,
                items,
            });
        });
    }
}

fn convert_entries(
    entries: &[TrayMenuEntry],
    tray_handle: &Arc<TrayHandle>,
    service: &str,
    menu_path: &str,
) -> Vec<ContextMenuItem> {
    let mut out = Vec::new();
    for entry in entries {
        if !entry.visible {
            continue;
        }
        if entry.is_separator {
            // Avoid leading or consecutive separators
            if !out.is_empty() && !matches!(out.last(), Some(ContextMenuItem::Separator)) {
                out.push(ContextMenuItem::Separator);
            }
            continue;
        }
        if entry.label.trim().is_empty() {
            continue;
        }
        let submenu = convert_entries(&entry.children, tray_handle, service, menu_path);
        let checked = (entry.toggle_type == "checkmark" || entry.toggle_type == "radio")
            && entry.toggle_state == 1;
        let icon = if !entry.icon_name.is_empty() {
            MenuIcon::IconName(entry.icon_name.clone())
        } else {
            MenuIcon::None
        };
        let on_activate: Option<Rc<dyn Fn()>> = if submenu.is_empty() {
            let th = Arc::clone(tray_handle);
            let svc = service.to_string();
            let mp = menu_path.to_string();
            let id = entry.id;
            Some(Rc::new(move || {
                th.invoke_menu_item(svc.clone(), mp.clone(), id);
            }))
        } else {
            None
        };
        out.push(ContextMenuItem::Action {
            label: entry.label.clone(),
            icon,
            enabled: entry.enabled,
            checked,
            trailing_check: false,
            tone: MenuItemTone::Normal,
            submenu,
            on_activate,
        });
    }
    // Strip trailing separator if any
    while matches!(out.last(), Some(ContextMenuItem::Separator)) {
        out.pop();
    }
    out
}
