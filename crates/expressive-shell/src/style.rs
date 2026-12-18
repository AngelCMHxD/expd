use expressive_core::theme::Palette;

/// Build complete GTK4 stylesheet combining Matugen dynamic colors + M3 Expressive components.
pub fn build_css(palette: &Palette, font_sans: &str, font_mono: &str) -> String {
    let vars = palette.to_gtk_css_vars();
    format!(
        r#"{vars}

window,
window.background {{
    background-color: transparent;
    color: @on_surface;
    font-family: "{font_sans}", sans-serif;
}}

.mono {{
    font-family: "{font_mono}", monospace;
}}

/* TopBar Android-style top-to-bottom contrast scrim */
.topbar-root {{
    background-image: linear-gradient(to bottom, @topbar_top 0%, @topbar_mid 58%, transparent 100%);
    padding: 0 10px;
}}

.topbar-pill {{
    background-color: @glass_surface;
    border: 1px solid @glass_border;
    border-radius: 999px;
    padding: 0 10px;
    min-height: 24px;
    color: @on_surface;
    transition: background-color 220ms cubic-bezier(0.2, 0, 0, 1),
                border-color 220ms cubic-bezier(0.2, 0, 0, 1),
                color 220ms cubic-bezier(0.2, 0, 0, 1);
}}

.topbar-pill:hover {{
    background-color: @glass_surface_high;
}}

.topbar-pill.active-pill {{
    background-color: @primary;
    border-color: @primary;
    color: @on_primary;
}}

/* Workspace center pill (1:1 port of TopBarCenterPill.qml) */
.ws-container {{
    background-color: @glass_surface;
    border: 1px solid @glass_border;
    border-radius: 999px;
    padding: 0;
    min-height: 26px;
    transition: background-color 280ms cubic-bezier(0.2, 0, 0, 1),
                border-color 280ms cubic-bezier(0.2, 0, 0, 1);
}}

.ws-dot {{
    border-radius: 999px;
    transition: background-color 160ms cubic-bezier(0.2, 0, 0, 1);
}}

.ws-dot-empty {{
    background-color: alpha(@on_surface_variant, 0.35);
}}

.ws-dot-occupied {{
    background-color: alpha(@on_surface, 0.72);
}}

.ws-dot-empty:hover,
.ws-dot-occupied:hover {{
    background-color: @primary;
}}

.ws-dot-active {{
    background-color: @primary_container;
}}

.ws-focus-halo {{
    background-color: alpha(@primary, 0.35);
    border-radius: 9px;
}}

.ws-empty-active-dot {{
    background-color: @on_primary_container;
    border-radius: 999px;
}}

.ws-divider {{
    background-color: @glass_border;
}}

.sp-chip {{
    border-radius: 999px;
    padding: 0 4px;
    min-width: 22px;
    min-height: 22px;
    background-color: transparent;
    transition: background-color 160ms ease, padding 180ms ease;
}}

.sp-chip:hover {{
    background-color: @surface_container_highest;
}}

.sp-chip.visible {{
    background-color: @primary_container;
    padding: 0 7px;
}}

.sp-label {{
    color: @on_primary_container;
    font-size: 11px;
    font-weight: 600;
}}

.app-monogram {{
    background-color: @surface_container_highest;
    color: @primary;
    border-radius: 4px;
    font-size: 9px;
    font-weight: 700;
}}

.app-monogram.selected {{
    background-color: @primary;
    color: @on_primary;
}}

/* TopBar Media Pill */
.media-pill {{
    background-color: @surface_container_low;
    border: 1px solid @fg_border;
    border-radius: 12px;
    min-height: 24px;
    padding: 0;
    color: @on_surface;
    transition: background-color 220ms cubic-bezier(0.2, 0, 0, 1),
                border-color 220ms cubic-bezier(0.2, 0, 0, 1),
                color 220ms cubic-bezier(0.2, 0, 0, 1);
}}

.media-pill.playing {{
    background-color: @primary_container;
    border-color: @primary_soft;
    color: @on_primary_container;
}}

.media-pill.open {{
    background-color: @primary;
    border-color: @primary;
    color: @on_primary;
}}

.media-pill-label {{
    font-size: 11px;
    font-weight: 600;
}}

.clock-label {{
    font-size: 12px;
    font-weight: 700;
}}

.ram-badge {{
    font-family: "{font_mono}", monospace;
    font-size: 10px;
    font-weight: 600;
    color: @primary;
    background-color: @surface_container_low;
    border: 1px solid @primary_soft;
    border-radius: 999px;
    padding: 0 8px;
    min-height: 22px;
}}

.tray-pill {{
    background-color: @glass_surface;
    border: 1px solid @glass_border;
    border-radius: 999px;
    padding: 0 6px;
    min-height: 24px;
}}

.tray-icon-btn {{
    background: transparent;
    border: none;
    box-shadow: none;
    border-radius: 999px;
    padding: 2px 4px;
    min-width: 20px;
    min-height: 20px;
}}

.tray-icon-btn:hover {{
    background-color: @glass_surface_high;
}}

.bell-badge {{
    background-color: @primary;
    color: @on_primary;
    border-radius: 999px;
    font-size: 9px;
    font-weight: 800;
    padding: 0 5px;
    min-height: 14px;
}}

/* Shared Morphing Shade Card (blurs automatically under Umbriel's `expressive-shade` rule!) */
.morph-card {{
    background-color: @glass_surface;
    border: 1px solid @glass_border;
    border-radius: 28px;
    transition: background-color 300ms cubic-bezier(0.2, 0, 0, 1),
                border-color 300ms cubic-bezier(0.2, 0, 0, 1);
}}

/* Media Shade inner styling */
.media-shade-bg {{
    background-image: linear-gradient(
        160deg,
        alpha(@primary_container, 0.58) 0%,
        alpha(@surface_container_high, 0.78) 55%,
        alpha(@surface_container, 0.90) 100%
    );
    border-radius: 25px;
}}

.media-title {{
    font-size: 15px;
    font-weight: 700;
    color: #ffffff;
}}

.media-artist {{
    font-size: 12px;
    font-weight: 500;
    color: rgba(255, 255, 255, 0.78);
}}

.media-badge {{
    background-color: rgba(255, 255, 255, 0.14);
    color: rgba(255, 255, 255, 0.92);
    border-radius: 999px;
    padding: 2px 9px;
    font-size: 10px;
    font-weight: 700;
}}

.media-btn {{
    background-color: rgba(255, 255, 255, 0.14);
    color: #ffffff;
    border: none;
    border-radius: 999px;
    min-width: 34px;
    min-height: 34px;
    padding: 0;
    transition: background-color 160ms ease, border-radius 220ms cubic-bezier(0.2, 0, 0, 1);
}}

.media-btn:hover {{
    background-color: rgba(255, 255, 255, 0.24);
}}

.media-play-btn {{
    background-color: @primary;
    color: @on_primary;
    border: none;
    border-radius: 16px;
    min-width: 46px;
    min-height: 46px;
    padding: 0;
    font-size: 16px;
    font-weight: 700;
    transition: border-radius 240ms cubic-bezier(0.2, 0, 0, 1),
                background-color 200ms ease;
}}

.media-play-btn.paused {{
    border-radius: 23px;
}}

.art-frame {{
    border-radius: 14px;
    background-color: alpha(@surface_container_highest, 0.7);
}}

/* Quick Settings & Shared Subpages */
.qs-title {{
    font-size: 14px;
    font-weight: 700;
    color: @on_surface;
}}

.qs-sub {{
    font-size: 11px;
    color: @on_surface_variant;
}}

.tile-title {{
    font-size: 12px;
    font-weight: 700;
}}

.tile-sub {{
    font-size: 10px;
    opacity: 0.78;
}}

.split-tile {{
    background-color: @surface_container_high;
    color: @on_surface;
    border: 1px solid @glass_border;
    border-radius: 18px;
    min-height: 50px;
    transition: background-color 220ms cubic-bezier(0.2, 0, 0, 1),
                color 220ms cubic-bezier(0.2, 0, 0, 1),
                border-radius 220ms cubic-bezier(0.2, 0, 0, 1);
}}

.split-tile.active {{
    background-color: @primary;
    color: @on_primary;
    border-color: @primary;
    border-radius: 24px;
}}

.split-tile-main,
.split-tile-arrow {{
    background: transparent;
    border: none;
    box-shadow: none;
    color: inherit;
    padding: 6px 10px;
}}

.split-tile-arrow {{
    border-left: 1px solid alpha(currentColor, 0.16);
    min-width: 28px;
    font-size: 15px;
    font-weight: 700;
}}

.qs-tile {{
    background-color: @surface_container_high;
    color: @on_surface;
    border: 1px solid @glass_border;
    border-radius: 16px;
    padding: 6px 10px;
    min-height: 40px;
    font-size: 11px;
    font-weight: 600;
    transition: background-color 220ms cubic-bezier(0.2, 0, 0, 1),
                color 220ms cubic-bezier(0.2, 0, 0, 1),
                border-radius 220ms cubic-bezier(0.2, 0, 0, 1);
}}

.qs-tile:hover {{
    background-color: @surface_container_highest;
}}

.qs-tile.active {{
    background-color: @primary;
    color: @on_primary;
    border-color: @primary;
    border-radius: 22px;
}}

.mini-chip {{
    background-color: @surface_container_high;
    color: @on_surface;
    border: 1px solid @glass_border;
    border-radius: 999px;
    padding: 2px 9px;
    min-height: 22px;
    font-size: 10px;
    font-weight: 700;
}}

.mini-chip.active {{
    background-color: @primary;
    color: @on_primary;
    border-color: @primary;
}}

.list-row {{
    background-color: @surface_container_low;
    color: @on_surface;
    border: 1px solid @glass_border;
    border-radius: 14px;
    padding: 7px 11px;
    font-size: 12px;
}}

.list-row:hover {{
    background-color: @surface_container_high;
}}

.list-row.active {{
    background-color: @primary_container;
    color: @on_primary_container;
    border-color: @primary_soft;
}}

.qs-stat-box {{
    background-color: @surface_container_low;
    border: 1px solid @glass_border;
    border-radius: 14px;
    padding: 6px 10px;
}}

/* Calendar Shade (1:1 port of CalendarShade.qml) */
.cal-weekday-banner {{
    color: @primary;
    font-size: 11px;
    font-weight: 600;
}}

.cal-today-title {{
    color: @on_surface;
    font-size: 17px;
    font-weight: 700;
}}

.cal-today-pill {{
    background-color: @primary_container;
    color: @on_primary_container;
    border: none;
    box-shadow: none;
    border-radius: 13px;
    padding: 0 9px;
    min-height: 26px;
    font-size: 11px;
    font-weight: 600;
    transition: background-color 160ms cubic-bezier(0.2, 0, 0, 1),
                color 160ms cubic-bezier(0.2, 0, 0, 1);
}}

.cal-today-pill:hover {{
    background-color: @primary;
    color: @on_primary;
}}

.cal-month-label {{
    color: @on_surface;
    font-size: 13px;
    font-weight: 600;
}}

.cal-nav-btn {{
    background: transparent;
    border: none;
    box-shadow: none;
    border-radius: 14px;
    min-width: 28px;
    min-height: 28px;
    padding: 0;
    color: @on_surface;
    font-size: 15px;
    transition: background-color 160ms cubic-bezier(0.2, 0, 0, 1);
}}

.cal-nav-btn:hover {{
    background-color: @surface_container_highest;
}}

.cal-wd {{
    font-size: 10px;
    font-weight: 600;
    color: @on_surface_variant;
}}

.cal-wd-weekend {{
    font-size: 10px;
    font-weight: 600;
    color: alpha(@primary, 0.80);
}}

.cal-divider {{
    background-color: @glass_border;
}}

.cal-agenda-header {{
    font-size: 11px;
    font-weight: 600;
    color: @on_surface_variant;
}}

.cal-sync-btn {{
    background: transparent;
    border: none;
    box-shadow: none;
    border-radius: 12px;
    min-width: 24px;
    min-height: 24px;
    padding: 0;
    color: @on_surface_variant;
    font-size: 13px;
    transition: background-color 160ms cubic-bezier(0.2, 0, 0, 1),
                color 160ms cubic-bezier(0.2, 0, 0, 1);
}}

.cal-sync-btn:hover {{
    background-color: @surface_container_highest;
}}

.cal-sync-btn.syncing {{
    color: @primary;
}}

.cal-agenda-empty {{
    font-size: 11px;
    color: @on_surface_variant;
}}

.cal-event-card {{
    background-color: @surface_container_high;
    border: none;
    border-radius: 12px;
    padding: 8px;
}}

.cal-event-title {{
    font-size: 11px;
    font-weight: 600;
    color: @on_surface;
}}

.cal-event-sub {{
    font-size: 10px;
    color: @on_surface_variant;
}}

/* Notifications & Toasts */
.notif-group-card {{
    background-color: @surface_container_low;
    border: 1px solid @glass_border;
    border-radius: 18px;
    padding: 10px 12px;
}}

.notif-item-row {{
    background-color: @surface_container_high;
    border-radius: 12px;
    padding: 7px 9px;
}}

.notif-summary {{
    font-size: 12px;
    font-weight: 700;
    color: @on_surface;
}}

.toast-card {{
    background-color: @glass_surface_high;
    border: 1px solid @glass_border;
    border-radius: 24px;
    padding: 12px 14px;
}}

/* Keyboard Shade (1:1 port of KeyboardShade.qml) */
.kb-title {{
    color: @on_surface;
    font-size: 15px;
    font-weight: 600;
}}

.kb-gear-btn {{
    background: transparent;
    border: none;
    box-shadow: none;
    border-radius: 15px;
    min-width: 30px;
    min-height: 30px;
    padding: 0;
    color: @on_surface;
    font-size: 18px;
    transition: background-color 160ms cubic-bezier(0.2, 0, 0, 1);
}}

.kb-gear-btn:hover {{
    background-color: @surface_container_highest;
}}

/* OSD Pill (1:1 port of OsdPopup.qml) */
.osd-pill {{
    background-color: @glass_surface_high;
    border: 1px solid @glass_border;
    border-radius: 999px;
    padding: 0 16px;
}}

.osd-icon {{
    font-size: 16px;
    color: @primary;
}}

.osd-icon.muted {{
    color: @error;
}}

.osd-label {{
    font-size: 11px;
    font-weight: 600;
    color: @on_surface;
}}

/* System Tray Context Menu */
.tray-menu-card {{
    background-color: @glass_surface_high;
    border: 1px solid @glass_border;
    border-radius: 18px;
    padding: 8px;
}}

.tray-menu-item {{
    background: transparent;
    border: none;
    box-shadow: none;
    border-radius: 10px;
    padding: 5px 10px;
    min-height: 26px;
    color: @on_surface;
    font-size: 12px;
}}

.tray-menu-item:hover {{
    background-color: @primary_container;
    color: @on_primary_container;
}}

button.flat-icon {{
    background: transparent;
    border: none;
    box-shadow: none;
    padding: 0 6px;
    min-height: 20px;
    color: inherit;
}}
"#
    )
}
