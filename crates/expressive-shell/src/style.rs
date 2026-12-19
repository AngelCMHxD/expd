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

/* TopBar Android-style top-to-bottom contrast scrim (flipped to bottom-to-top in side-by-side mode) */
.topbar-root {{
    background-image: linear-gradient(to bottom, @topbar_top 0%, @topbar_mid 58%, transparent 100%);
    padding: 0 14px;
}}

.topbar-root.bottom-bar {{
    background-image: linear-gradient(to top, @topbar_top 0%, @topbar_mid 58%, transparent 100%);
}}

button.topbar-pill {{
    background-color: transparent;
    border: none;
    box-shadow: none;
    border-radius: 999px;
    padding: 0 8px;
    margin: 0;
    min-height: 24px;
    color: @on_surface;
    transition: background-color 180ms cubic-bezier(0.2, 0, 0, 1),
                color 180ms cubic-bezier(0.2, 0, 0, 1);
}}

button.topbar-pill:hover {{
    background-color: alpha(@surface_container_high, 0.75);
}}

button.topbar-pill.active-pill {{
    background-color: @primary;
    color: @on_primary;
}}

button.topbar-pill.active-pill:hover {{
    background-color: alpha(@primary, 0.92);
}}

button.clock-pill {{
    padding: 0 8px;
    min-height: 26px;
}}

button.kb-pill {{
    padding: 0 6px;
    min-width: 24px;
    min-height: 24px;
    font-size: 10px;
    font-weight: 700;
}}

button.status-pill {{
    padding: 0 7px;
    min-height: 24px;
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

.clock-time {{
    font-size: 12px;
    font-weight: 600;
    color: @on_surface;
}}

.clock-date {{
    font-size: 12px;
    font-weight: 500;
    color: @on_surface_variant;
}}

button.clock-pill.active-pill .clock-time {{
    color: @on_primary;
}}

button.clock-pill.active-pill .clock-date {{
    color: alpha(@on_primary, 0.85);
}}

.ram-badge {{
    font-family: "{font_mono}", monospace;
    font-size: 10px;
    font-weight: 600;
    color: alpha(@on_surface_variant, 0.72);
    background-color: transparent;
    border: none;
    padding: 0 4px;
    min-height: 20px;
}}

.tray-pill {{
    background-color: transparent;
    border: none;
    padding: 0;
    min-height: 24px;
}}

button.tray-icon-btn {{
    background-color: transparent;
    border: none;
    box-shadow: none;
    border-radius: 999px;
    padding: 0;
    margin: 0;
    min-width: 22px;
    min-height: 22px;
    transition: background-color 160ms cubic-bezier(0.2, 0, 0, 1);
}}

button.tray-icon-btn:hover {{
    background-color: alpha(@surface_container_high, 0.75);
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

/* Notifications Shade (Android 17 M3E Grouped Stack) & Toasts */
.notif-empty-card {{
    background-color: @surface_container_high;
    border: none;
    border-radius: 22px;
    padding: 0 16px;
}}

.notif-empty-title {{
    font-size: 13px;
    font-weight: 600;
    color: @on_surface;
}}

.notif-empty-sub {{
    font-size: 11px;
    color: @on_surface_variant;
}}

.notif-stack-clip {{
    border-radius: 22px;
}}

.notif-card {{
    background-color: @surface_container_high;
    border: none;
    border-radius: 6px;
    transition: background-color 150ms cubic-bezier(0.2, 0, 0, 1),
                border-radius 180ms cubic-bezier(0.2, 0, 0, 1);
}}

.notif-card.first {{
    border-top-left-radius: 22px;
    border-top-right-radius: 22px;
}}

.notif-card.last {{
    border-bottom-left-radius: 22px;
    border-bottom-right-radius: 22px;
}}

.notif-card:hover {{
    background-color: @surface_container_highest;
}}

.notif-card.expanded:hover {{
    background-color: @surface_container_high;
}}

.notif-single-row {{
    padding: 12px 12px 12px 14px;
}}

.notif-grp-hdr {{
    padding: 12px 12px 12px 14px;
}}

.notif-card.expanded .notif-grp-hdr {{
    min-height: 56px;
    padding: 10px 12px 10px 14px;
}}

.notif-app-circle {{
    background-color: @primary_container;
    color: @on_primary_container;
    border-radius: 18px;
    min-width: 36px;
    min-height: 36px;
}}

.notif-corner-badge {{
    background-color: @surface_container_high;
    border: 1.5px solid @surface_container_high;
    border-radius: 8px;
    min-width: 16px;
    min-height: 16px;
}}

.notif-grp-title {{
    font-size: 11px;
    font-weight: 500;
    color: @on_surface_variant;
}}

.notif-card.expanded .notif-grp-title {{
    font-size: 12px;
}}

.notif-summary {{
    font-size: 12px;
    font-weight: 600;
    color: @on_surface;
}}

.notif-meta {{
    font-size: 11px;
    color: @on_surface_variant;
}}

.notif-body {{
    font-size: 11px;
    color: @on_surface_variant;
}}

.notif-preview-line {{
    font-size: 11px;
    color: @on_surface;
}}

.notif-hairline {{
    background-color: alpha(@on_surface, 0.08);
    min-height: 1px;
}}

.notif-child-row {{
    padding: 11px 12px 11px 14px;
    background-color: transparent;
    transition: background-color 140ms cubic-bezier(0.2, 0, 0, 1);
}}

.notif-child-row:hover {{
    background-color: alpha(@on_surface, 0.05);
}}

button.notif-icon-pill {{
    background-color: alpha(@on_surface, 0.10);
    color: @on_surface_variant;
    border: none;
    box-shadow: none;
    border-radius: 12px;
    padding: 0;
    margin: 0;
    min-width: 24px;
    min-height: 24px;
    transition: background-color 150ms cubic-bezier(0.2, 0, 0, 1),
                color 150ms cubic-bezier(0.2, 0, 0, 1),
                opacity 120ms ease;
}}

button.notif-icon-pill:hover {{
    background-color: @surface_container_highest;
    color: @on_surface;
}}

button.notif-icon-pill-sm {{
    background-color: alpha(@on_surface, 0.10);
    color: @on_surface_variant;
    border: none;
    box-shadow: none;
    border-radius: 11px;
    padding: 0;
    margin: 0;
    min-width: 22px;
    min-height: 22px;
    transition: background-color 150ms cubic-bezier(0.2, 0, 0, 1),
                color 150ms cubic-bezier(0.2, 0, 0, 1),
                opacity 120ms ease;
}}

button.notif-hover-x {{
    opacity: 0;
}}

.notif-card:hover button.notif-hover-x,
.notif-grp-hdr:hover button.notif-hover-x,
.notif-child-row:hover button.notif-hover-x,
button.notif-hover-x:hover {{
    opacity: 1;
}}

.notif-card.expanded button.notif-hover-x {{
    opacity: 0;
}}

.notif-card.expanded .notif-grp-hdr:hover button.notif-hover-x,
.notif-card.expanded .notif-child-row:hover button.notif-hover-x,
.notif-card.expanded button.notif-hover-x:hover {{
    opacity: 1;
}}

button.notif-hover-x:hover {{
    background-color: @primary_container;
    color: @on_primary_container;
}}

button.notif-count-pill {{
    background-color: alpha(@on_surface, 0.12);
    color: @on_surface;
    border: none;
    box-shadow: none;
    border-radius: 11px;
    padding: 0 7px;
    margin: 0;
    min-height: 22px;
    transition: background-color 150ms cubic-bezier(0.2, 0, 0, 1),
                color 150ms cubic-bezier(0.2, 0, 0, 1);
}}

button.notif-count-pill:hover {{
    background-color: @primary_container;
    color: @on_primary_container;
}}

.notif-count-num {{
    font-size: 10px;
    font-weight: 600;
}}

.notif-big-img {{
    border-radius: 14px;
    background-color: @surface_container_highest;
}}

button.notif-action-link {{
    background: transparent;
    border: none;
    box-shadow: none;
    padding: 2px 0;
    margin: 0;
    min-height: 20px;
    color: @primary;
    font-size: 12px;
    font-weight: 600;
    transition: color 140ms cubic-bezier(0.2, 0, 0, 1);
}}

button.notif-action-link:hover {{
    color: @on_surface;
}}

.notif-overflow-lip {{
    background-color: @glass_surface;
    padding-top: 3px;
}}

button.notif-overflow-pill {{
    background-color: @surface_container_high;
    border: none;
    box-shadow: none;
    border-radius: 20px;
    padding: 0;
    margin: 0;
    min-height: 40px;
    transition: background-color 150ms cubic-bezier(0.2, 0, 0, 1);
}}

button.notif-overflow-pill:hover {{
    background-color: @surface_container_highest;
}}

.notif-shelf-fallback {{
    color: @on_surface_variant;
}}

button.notif-bar-circle {{
    background-color: @surface_container_high;
    color: @on_surface;
    border: none;
    box-shadow: none;
    border-radius: 19px;
    padding: 0;
    margin: 0;
    min-width: 48px;
    min-height: 38px;
    transition: background-color 160ms cubic-bezier(0.2, 0, 0, 1),
                color 160ms cubic-bezier(0.2, 0, 0, 1);
}}

button.notif-bar-circle:hover {{
    background-color: @surface_container_highest;
}}

button.notif-bar-circle.active {{
    background-color: @primary;
    color: @on_primary;
}}

button.notif-bar-circle.active:hover {{
    background-color: alpha(@primary, 0.90);
}}

button.notif-clear-pill {{
    background-color: @surface_container_high;
    color: @on_surface;
    border: none;
    box-shadow: none;
    border-radius: 19px;
    padding: 0 16px;
    margin: 0;
    min-height: 38px;
    font-size: 12px;
    font-weight: 600;
    transition: background-color 160ms cubic-bezier(0.2, 0, 0, 1),
                opacity 160ms ease;
}}

button.notif-clear-pill:hover {{
    background-color: @surface_container_highest;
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

/* ========================================================================= */
/* Milestone 3: Reset libadwaita FlowBox child chrome (no double hover bg!)  */
/* ========================================================================= */
flowbox,
flowboxchild,
flowboxchild:hover,
flowboxchild:active,
flowboxchild:selected,
flowboxchild:focus {{
    background-color: transparent;
    background-image: none;
    border: none;
    box-shadow: none;
    outline: none;
    padding: 0;
    margin: 0;
}}

/* ========================================================================= */
/* Milestone 3: Session Overlay                                              */
/* ========================================================================= */
.sess-title {{
    font-size: 14px;
    font-weight: 600;
    color: @on_surface;
}}

.sess-hint {{
    font-size: 11px;
    color: @on_surface_variant;
}}

button.sess-card {{
    background-color: @surface_container_high;
    background-image: none;
    color: @on_surface;
    border: none;
    box-shadow: none;
    border-radius: 18px;
    padding: 12px 8px;
    margin: 0;
    transition: background-color 140ms cubic-bezier(0.2, 0, 0, 1),
                color 140ms cubic-bezier(0.2, 0, 0, 1),
                border-radius 160ms cubic-bezier(0.2, 0, 0, 1);
}}

button.sess-card:hover {{
    background-color: @primary_container;
    background-image: none;
    color: @on_primary_container;
    border-radius: 24px;
}}

button.sess-card.danger:hover {{
    background-color: @error;
    background-image: none;
    color: @on_error;
    border-radius: 24px;
}}

.sess-card-label {{
    font-size: 12px;
    font-weight: 500;
}}

.sess-keycap {{
    background-color: @surface_container_highest;
    color: @on_surface_variant;
    border: none;
    border-radius: 6px;
    font-size: 10px;
    font-weight: 700;
    transition: background-color 140ms ease, color 140ms ease;
}}

button.sess-card:hover .sess-keycap {{
    background-color: alpha(@on_primary_container, 0.20);
    color: @on_primary_container;
}}

button.sess-card.danger:hover .sess-keycap {{
    background-color: alpha(@on_error, 0.20);
    color: @on_error;
}}

/* ========================================================================= */
/* Milestone 3: Wallpaper Picker                                             */
/* ========================================================================= */
.wp-title {{
    font-size: 15px;
    font-weight: 600;
    color: @on_surface;
}}

button.wp-toggle-pill {{
    background-color: @surface_container_high;
    background-image: none;
    color: @on_surface_variant;
    border: none;
    box-shadow: none;
    border-radius: 9px;
    padding: 0 10px;
    margin: 0;
    min-height: 30px;
    transition: background-color 140ms cubic-bezier(0.2, 0, 0, 1),
                color 140ms cubic-bezier(0.2, 0, 0, 1),
                border-radius 180ms cubic-bezier(0.2, 0, 0, 1);
}}

button.wp-toggle-pill:hover {{
    background-color: @surface_container_highest;
    background-image: none;
    color: @on_surface;
}}

button.wp-toggle-pill.active {{
    background-color: @primary_container;
    background-image: none;
    color: @on_primary_container;
    border-radius: 15px;
}}

.wp-pill-lbl {{
    font-size: 11px;
    font-weight: 500;
}}

button.wp-shuffle-btn {{
    background-color: @surface_container_high;
    background-image: none;
    color: @on_surface;
    border: none;
    box-shadow: none;
    border-radius: 15px;
    padding: 0;
    margin: 0;
    min-width: 30px;
    min-height: 30px;
    transition: background-color 140ms cubic-bezier(0.2, 0, 0, 1),
                color 140ms cubic-bezier(0.2, 0, 0, 1);
}}

button.wp-shuffle-btn:hover {{
    background-color: @primary;
    background-image: none;
    color: @on_primary;
}}

button.wp-thumb-card {{
    background-color: @surface_container_high;
    background-image: none;
    border: 1px solid @glass_border;
    box-shadow: none;
    border-radius: 14px;
    padding: 0;
    margin: 0;
    transition: border-color 140ms cubic-bezier(0.2, 0, 0, 1);
}}

button.wp-thumb-card:hover {{
    background-image: none;
    border-color: alpha(@primary, 0.55);
}}

button.wp-thumb-card.active {{
    border: 2.5px solid @primary;
}}

.wp-gif-badge {{
    background-color: alpha(@surface, 0.78);
    color: @primary;
    border: none;
    border-radius: 6px;
    padding: 2px 6px;
    font-size: 9px;
    font-weight: 700;
}}

.wp-check-badge {{
    background-color: @primary;
    color: @on_primary;
    border-radius: 11px;
}}

.wp-thumb-name {{
    background-color: alpha(@surface, 0.72);
    color: @on_surface;
    font-size: 11px;
    font-weight: 500;
    min-height: 26px;
    padding: 0 10px;
}}

.wp-empty {{
    color: @on_surface_variant;
    font-size: 13px;
}}

/* ========================================================================= */
/* Milestone 3: Unified Launcher + Bangs + Calculator                        */
/* ========================================================================= */
.launcher-search-bar {{
    background-color: @surface_container_high;
    border: 1px solid @glass_border;
    border-radius: 23px;
    min-height: 46px;
    padding: 0 10px 0 16px;
    transition: border-color 140ms cubic-bezier(0.2, 0, 0, 1);
}}

.launcher-search-bar:focus-within {{
    border: 1.5px solid @primary;
}}

entry.launcher-entry {{
    background: transparent;
    background-image: none;
    border: none;
    box-shadow: none;
    outline: none;
    color: @on_surface;
    font-size: 14px;
    font-weight: 400;
    padding: 0;
    min-height: 36px;
}}

.launcher-mode-icon {{
    color: @primary;
}}

.launcher-mode-badge {{
    background-color: @primary_container;
    color: @on_primary_container;
    border-radius: 11px;
    padding: 2px 8px;
    font-size: 10px;
    font-weight: 700;
}}

button.launcher-bar-btn {{
    background-color: transparent;
    background-image: none;
    color: @on_surface_variant;
    border: none;
    box-shadow: none;
    border-radius: 15px;
    padding: 0;
    margin: 0;
    min-width: 30px;
    min-height: 30px;
    transition: background-color 140ms cubic-bezier(0.2, 0, 0, 1),
                color 140ms cubic-bezier(0.2, 0, 0, 1);
}}

button.launcher-bar-btn:hover {{
    background-color: @surface_container_highest;
    background-image: none;
    color: @on_surface;
}}

button.launcher-cat-chip {{
    background-color: @surface_container_high;
    background-image: none;
    color: @on_surface_variant;
    border: 1px solid transparent;
    box-shadow: none;
    border-radius: 14px;
    padding: 0 11px;
    margin: 0;
    min-height: 28px;
    font-size: 11px;
    font-weight: 500;
    transition: background-color 140ms cubic-bezier(0.2, 0, 0, 1),
                color 140ms cubic-bezier(0.2, 0, 0, 1);
}}

button.launcher-cat-chip:hover {{
    background-color: @surface_container_highest;
    background-image: none;
    color: @on_surface;
}}

button.launcher-cat-chip.active {{
    background-color: @primary_container;
    background-image: none;
    color: @on_primary_container;
    font-weight: 600;
    border-color: alpha(@primary, 0.40);
}}

button.launcher-grid-item {{
    background-color: transparent;
    background-image: none;
    color: @on_surface;
    border: none;
    box-shadow: none;
    border-radius: 14px;
    padding: 6px 4px;
    margin: 2px;
    transition: background-color 140ms cubic-bezier(0.2, 0, 0, 1),
                color 140ms cubic-bezier(0.2, 0, 0, 1);
}}

button.launcher-grid-item:hover {{
    background-color: alpha(@surface_container_high, 0.80);
    background-image: none;
}}

button.launcher-grid-item.selected,
button.launcher-grid-item.selected:hover {{
    background-color: alpha(@primary_container, 0.85);
    background-image: none;
    color: @on_primary_container;
}}

.launcher-grid-label {{
    font-size: 11px;
    font-weight: 400;
}}

button.launcher-grid-item.selected .launcher-grid-label {{
    font-weight: 600;
}}

button.launcher-row {{
    background-color: transparent;
    background-image: none;
    color: @on_surface;
    border: none;
    box-shadow: none;
    border-radius: 14px;
    padding: 4px 12px;
    margin: 0;
    transition: background-color 140ms cubic-bezier(0.2, 0, 0, 1),
                color 140ms cubic-bezier(0.2, 0, 0, 1);
}}

button.launcher-row:hover {{
    background-color: alpha(@surface_container_high, 0.80);
    background-image: none;
}}

button.launcher-row.selected,
button.launcher-row.selected:hover {{
    background-color: alpha(@primary_container, 0.85);
    background-image: none;
    color: @on_primary_container;
}}

.launcher-row-title {{
    font-size: 13px;
    font-weight: 600;
}}

.launcher-row-sub {{
    font-size: 11px;
    color: @on_surface_variant;
}}

button.launcher-row.selected .launcher-row-sub {{
    color: alpha(@on_primary_container, 0.80);
}}

.launcher-row-badge {{
    background-color: alpha(@surface_container_highest, 0.80);
    color: @on_surface_variant;
    border-radius: 10px;
    padding: 2px 8px;
    font-size: 10px;
    font-weight: 500;
}}

button.launcher-row.selected .launcher-row-badge {{
    background-color: alpha(@primary, 0.22);
    color: @on_primary_container;
}}

.launcher-vec-badge {{
    background-color: @surface_container_highest;
    color: @primary;
    border-radius: 10px;
}}

.launcher-monogram {{
    background-color: @primary_container;
    color: @on_primary_container;
    border-radius: 12px;
    font-size: 17px;
    font-weight: 700;
}}

.launcher-footer-bar {{
    background-color: alpha(@surface_container_high, 0.60);
    border-radius: 12px;
    min-height: 32px;
    padding: 0 8px 0 12px;
}}

.launcher-footer {{
    font-size: 11px;
    color: @on_surface_variant;
}}

button.launcher-footer-btn {{
    background-color: transparent;
    background-image: none;
    color: @on_surface_variant;
    border: none;
    box-shadow: none;
    border-radius: 12px;
    padding: 0;
    margin: 0;
    min-width: 24px;
    min-height: 24px;
    transition: background-color 140ms cubic-bezier(0.2, 0, 0, 1),
                color 140ms cubic-bezier(0.2, 0, 0, 1);
}}

button.launcher-footer-btn:hover {{
    background-color: @surface_container_highest;
    background-image: none;
    color: @on_surface;
}}

/* ========================================================================= */
/* Milestone 3: Bottom Dock                                                  */
/* ========================================================================= */
.dock-surface {{
    background-color: @glass_surface;
    border: 1px solid @glass_border;
    transition: border-color 140ms cubic-bezier(0.2, 0, 0, 1);
}}

.dock-surface.popup {{
    border-radius: 27px;
}}

.dock-surface.fixed {{
    border-radius: 0px;
    border-left: none;
    border-right: none;
    border-bottom: none;
}}

.dock-surface.drop-active {{
    border: 1.5px solid @primary;
}}

button.dock-launcher-btn {{
    background-color: @primary;
    background-image: none;
    color: @on_primary;
    border: none;
    box-shadow: none;
    border-radius: 17px;
    padding: 0;
    margin: 0;
    transition: background-color 140ms cubic-bezier(0.2, 0, 0, 1),
                border-radius 140ms cubic-bezier(0.2, 0, 0, 1);
}}

button.dock-launcher-btn:hover {{
    background-color: alpha(@primary, 0.90);
    background-image: none;
}}

.dock-divider {{
    background-color: alpha(@outline_variant, 0.70);
}}

button.dock-app-btn {{
    background-color: transparent;
    background-image: none;
    border: none;
    box-shadow: none;
    border-radius: 17px;
    padding: 0;
    margin: 0;
    transition: background-color 140ms cubic-bezier(0.2, 0, 0, 1),
                border-radius 140ms cubic-bezier(0.2, 0, 0, 1);
}}

button.dock-app-btn:hover {{
    background-color: @surface_container_high;
    background-image: none;
    border-radius: 12px;
}}

button.dock-app-btn.focused,
button.dock-app-btn.focused:hover {{
    background-color: @primary_container;
    background-image: none;
    border-radius: 12px;
}}

.dock-count-badge {{
    background-color: @surface_container_highest;
    color: @on_surface;
    border: 1px solid @glass_border;
    border-radius: 7.5px;
    font-size: 9px;
    font-weight: 700;
}}

.dock-count-badge.focused {{
    background-color: @primary;
    color: @on_primary;
}}

.dock-dot {{
    border-radius: 2px;
}}

.dock-dot-active {{
    background-color: @primary;
}}

.dock-dot-dim {{
    background-color: @on_surface_variant;
}}

.dock-drop-indicator {{
    background-color: @primary;
    border-radius: 2px;
}}

.dock-monogram {{
    background-color: @primary_container;
    color: @on_primary_container;
    border-radius: 7px;
    font-size: 11px;
    font-weight: 700;
}}
"#
    )
}
