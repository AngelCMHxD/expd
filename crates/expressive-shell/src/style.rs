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
    padding: 0 2px;
    min-height: 24px;
}}

button.tray-icon-btn {{
    background: transparent;
    border: none;
    box-shadow: none;
    border-radius: 999px;
    padding: 0;
    margin: 0;
    min-width: 22px;
    min-height: 22px;
}}

button.tray-icon-btn:hover {{
    background-color: @glass_surface_high;
}}

button.bell-pill {{
    padding: 0;
    margin: 0;
    min-width: 24px;
    min-height: 24px;
}}

/* Shared Morphing Shade Card (blurs automatically under Umbriel's `expressive-shade` rule!) */
.morph-card {{
    background-color: @glass_surface;
    border: 1px solid @glass_border;
    border-radius: 28px;
    transition: background-color 300ms cubic-bezier(0.2, 0, 0, 1),
                border-color 300ms cubic-bezier(0.2, 0, 0, 1);
}}

/* Media Shade */
.media-player-pill {{
    background-color: rgba(0, 0, 0, 0.22);
    border: 1px solid rgba(255, 255, 255, 0.18);
    border-radius: 15px;
    padding: 0 8px 0 6px;
    transition: background-color 160ms ease, border-color 160ms ease;
}}

.media-player-pill:hover {{
    background-color: rgba(255, 255, 255, 0.16);
}}

.media-player-pill.open {{
    background-color: rgba(255, 255, 255, 0.24);
    border-color: rgba(255, 255, 255, 0.45);
}}

.media-player-glyph {{
    color: #ffffff;
    font-size: 16px;
}}

.media-player-chevron {{
    color: rgba(255, 255, 255, 0.82);
    font-size: 12px;
}}

.media-output-pill {{
    background-color: rgba(0, 0, 0, 0.24);
    border: 1.2px solid rgba(255, 255, 255, 0.48);
    border-radius: 15px;
    padding: 0;
    box-shadow: none;
    transition: background-color 160ms ease;
}}

.media-output-pill:hover {{
    background-color: rgba(255, 255, 255, 0.18);
}}

.media-title {{
    font-size: 16px;
    font-weight: 700;
    color: #ffffff;
}}

.media-title.hovered {{
    text-decoration: underline;
}}

.media-jump-icon {{
    color: #ffffff;
    font-size: 14px;
}}

.media-artist {{
    font-size: 13px;
    font-weight: 500;
    color: rgba(255, 255, 255, 0.84);
}}

.media-transport-btn {{
    background: transparent;
    border: none;
    box-shadow: none;
    border-radius: 15px;
    min-width: 30px;
    min-height: 30px;
    padding: 0;
    transition: background-color 160ms ease;
}}

.media-transport-btn:hover {{
    background-color: rgba(255, 255, 255, 0.16);
}}

.media-dropdown {{
    background-color: alpha(@surface_container_high, 0.96);
    border: 1px solid @glass_border;
    border-radius: 16px;
    padding: 6px;
}}

.media-drop-row {{
    border-radius: 10px;
    padding: 0 8px;
    background-color: transparent;
    transition: background-color 150ms ease;
}}

.media-drop-row:hover {{
    background-color: @surface_container_highest;
}}

.media-drop-row.active {{
    background-color: alpha(@primary_container, 0.85);
}}

.media-drop-name {{
    font-size: 11px;
    font-weight: 600;
    color: @on_surface;
}}

.media-drop-row.active .media-drop-name {{
    color: @on_primary_container;
}}

.media-drop-track {{
    font-size: 10px;
    color: @on_surface_variant;
}}

.media-drop-row.active .media-drop-track {{
    color: alpha(@on_primary_container, 0.80);
}}

.media-drop-check {{
    color: @primary;
    font-size: 14px;
}}

/* Quick Settings & Shared Subpages */
.qs-title {{
    font-size: 14px;
    font-weight: 600;
    color: @on_surface;
}}

.qs-sub {{
    font-size: 11px;
    color: @on_surface_variant;
}}

.qs-section-label {{
    font-size: 11px;
    font-weight: 600;
    color: @on_surface_variant;
}}

button.qs-hdr-btn {{
    background: transparent;
    border: none;
    box-shadow: none;
    border-radius: 16px;
    padding: 0;
    margin: 0;
    min-width: 32px;
    min-height: 32px;
    color: @on_surface;
    transition: background-color 150ms cubic-bezier(0.2, 0, 0, 1);
}}

button.qs-hdr-btn:hover {{
    background-color: @surface_container_highest;
}}

button.qs-power-btn {{
    background: transparent;
    border: none;
    box-shadow: none;
    border-radius: 16px;
    padding: 0 9px;
    margin: 0;
    min-height: 32px;
    color: @on_surface;
    transition: background-color 150ms cubic-bezier(0.2, 0, 0, 1);
}}

button.qs-power-btn:hover {{
    background-color: @surface_container_highest;
}}

.qs-power-chev {{
    color: @on_surface_variant;
    font-size: 12px;
}}

button.qs-circle-btn {{
    background-color: @surface_container_high;
    color: @on_surface;
    border: none;
    box-shadow: none;
    border-radius: 17px;
    padding: 0;
    margin: 0;
    min-width: 34px;
    min-height: 34px;
    transition: background-color 160ms cubic-bezier(0.2, 0, 0, 1),
                color 160ms cubic-bezier(0.2, 0, 0, 1);
}}

button.qs-circle-btn:hover {{
    background-color: @surface_container_highest;
}}

button.qs-circle-btn.active {{
    background-color: @primary_container;
    color: @on_primary_container;
}}

button.qs-circle-btn.active:hover {{
    background-color: alpha(@primary_container, 0.90);
}}

button.qs-circle-btn.danger {{
    background-color: @error;
    color: @surface;
}}

button.qs-sub-hdr-btn {{
    background-color: @surface_container_high;
    color: @on_surface;
    border: none;
    box-shadow: none;
    border-radius: 16px;
    padding: 0;
    margin: 0;
    min-width: 32px;
    min-height: 32px;
    transition: background-color 150ms cubic-bezier(0.2, 0, 0, 1);
}}

button.qs-sub-hdr-btn:hover {{
    background-color: @surface_container_highest;
}}

.tile-title {{
    font-size: 12px;
    font-weight: 600;
}}

.tile-sub {{
    font-size: 10px;
    color: @on_surface_variant;
}}

/* M3E SplitTile: full pill (31px) when inactive -> expressive rounded-rect (20px) in primaryContainer when active */
.qs-split-tile {{
    background-color: @surface_container_high;
    color: @on_surface;
    border: none;
    border-radius: 31px;
    min-height: 62px;
    padding: 0 11px 0 8px;
    transition: background-color 180ms cubic-bezier(0.2, 0, 0, 1),
                color 180ms cubic-bezier(0.2, 0, 0, 1),
                border-radius 260ms cubic-bezier(0.2, 0.9, 0.3, 1.15);
}}

.qs-split-tile:hover {{
    background-color: @surface_container_highest;
}}

.qs-split-tile.active {{
    background-color: @primary_container;
    color: @on_primary_container;
    border-radius: 20px;
}}

.qs-split-tile.active:hover {{
    background-color: alpha(@primary_container, 0.92);
}}

.qs-split-tile.active .tile-sub {{
    color: alpha(@on_primary_container, 0.78);
}}

.qs-split-chev {{
    color: @on_surface_variant;
    font-size: 14px;
}}

.qs-split-tile.active .qs-split-chev {{
    color: alpha(@on_primary_container, 0.72);
}}

/* Concentric left toggle circle/squircle inside SplitTile */
button.qs-split-icon-btn {{
    background-color: @surface_container_highest;
    color: @on_surface;
    border: none;
    box-shadow: none;
    border-radius: 23px;
    padding: 0;
    margin: 0;
    min-width: 46px;
    min-height: 46px;
    transition: background-color 160ms cubic-bezier(0.2, 0, 0, 1),
                color 160ms cubic-bezier(0.2, 0, 0, 1),
                border-radius 260ms cubic-bezier(0.2, 0.9, 0.3, 1.15);
}}

button.qs-split-icon-btn:hover {{
    background-color: @outline_variant;
}}

.qs-split-tile.active button.qs-split-icon-btn {{
    background-color: alpha(@primary, 0.24);
    color: @on_primary_container;
    border-radius: 12px;
}}

.qs-split-tile.active button.qs-split-icon-btn:hover {{
    background-color: @primary;
    color: @on_primary;
}}

/* M3E WideTile: full pill (29px) when inactive -> expressive squircle (18px) in primary when active */
button.qs-wide-tile {{
    background-color: @surface_container_high;
    color: @on_surface;
    border: none;
    box-shadow: none;
    border-radius: 29px;
    padding: 0 14px 0 15px;
    margin: 0;
    min-height: 58px;
    transition: background-color 180ms cubic-bezier(0.2, 0, 0, 1),
                color 180ms cubic-bezier(0.2, 0, 0, 1),
                border-radius 260ms cubic-bezier(0.2, 0.9, 0.3, 1.15);
}}

button.qs-wide-tile:hover {{
    background-color: @surface_container_highest;
}}

button.qs-wide-tile.active {{
    background-color: @primary;
    color: @on_primary;
    border-radius: 18px;
}}

button.qs-wide-tile.active:hover {{
    background-color: alpha(@primary, 0.92);
}}

button.qs-wide-tile.active .tile-sub {{
    color: alpha(@on_primary, 0.78);
}}

.qs-wide-icon {{
    font-size: 18px;
}}

.qs-footer-text {{
    font-size: 10px;
    font-weight: 500;
    color: @on_surface_variant;
}}

.mini-chip {{
    background-color: @surface_container_high;
    color: @on_surface;
    border: none;
    box-shadow: none;
    border-radius: 999px;
    padding: 2px 10px;
    min-height: 24px;
    font-size: 10px;
    font-weight: 600;
}}

.mini-chip.active {{
    background-color: @primary;
    color: @on_primary;
}}

button.list-row,
.list-row {{
    background-color: @surface_container_high;
    color: @on_surface;
    border: none;
    box-shadow: none;
    border-radius: 16px;
    padding: 9px 12px;
    font-size: 12px;
    transition: background-color 150ms cubic-bezier(0.2, 0, 0, 1);
}}

button.list-row:hover {{
    background-color: @surface_container_highest;
}}

button.list-row.active,
.list-row.active {{
    background-color: @primary_container;
    color: @on_primary_container;
}}

.qs-pw-entry {{
    background-color: @surface_container_high;
    color: @on_surface;
    border: 1px solid @glass_border;
    border-radius: 14px;
    min-height: 36px;
}}

.floating-tooltip {{
    background-color: @surface_container_highest;
    color: @on_surface;
    border: 1px solid @glass_border;
    border-radius: 8px;
    min-height: 22px;
    padding: 0;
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

/* Shared Reusable M3 Expressive Context Menu (Tray, Dock, Launcher, Desktop) */
.ctx-menu-card {{
    background-color: @glass_surface_high;
    border: 1px solid @glass_border;
    border-radius: 18px;
    padding: 6px;
}}

.ctx-menu-row {{
    background-color: transparent;
    border-radius: 11px;
    padding: 0 10px;
    color: @on_surface;
    transition: background-color 160ms cubic-bezier(0.2, 0, 0, 1),
                color 160ms cubic-bezier(0.2, 0, 0, 1);
}}

.ctx-menu-row:hover {{
    background-color: @surface_container_highest;
}}

.ctx-menu-row.disabled {{
    color: alpha(@on_surface_variant, 0.50);
}}

.ctx-menu-row.disabled:hover {{
    background-color: transparent;
}}

.ctx-menu-row.accent:hover {{
    background-color: @primary_container;
    color: @on_primary_container;
}}

.ctx-menu-row.danger:hover {{
    background-color: alpha(@error, 0.16);
    color: @error;
}}

.ctx-menu-row.danger-outlined {{
    background-color: rgba(239, 68, 68, 0.12);
    border: 1px solid rgba(239, 68, 68, 0.30);
    color: #f87171;
}}

.ctx-menu-row.danger-outlined:hover {{
    background-color: rgba(239, 68, 68, 0.30);
    border-color: rgba(239, 68, 68, 0.60);
    color: #fecaca;
}}

.ctx-menu-label {{
    font-size: 12px;
    font-weight: 500;
}}

.ctx-menu-icon {{
    font-size: 15px;
}}

.ctx-menu-check {{
    color: @primary;
    font-size: 14px;
}}

.ctx-menu-chevron {{
    color: @on_surface_variant;
    font-size: 14px;
}}

.ctx-menu-back-glyph {{
    color: @primary;
    font-size: 14px;
}}

.ctx-menu-back-label {{
    color: @primary;
    font-size: 12px;
    font-weight: 600;
}}

.ctx-menu-sep {{
    background-color: @glass_border;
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
