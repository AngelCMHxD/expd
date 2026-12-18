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

/* Workspace center pill */
.ws-container {{
    background-color: @glass_surface;
    border: 1px solid @glass_border;
    border-radius: 999px;
    padding: 2px 6px;
    min-height: 24px;
    transition: background-color 280ms cubic-bezier(0.2, 0, 0, 1),
                border-color 280ms cubic-bezier(0.2, 0, 0, 1);
}}

.ws-pill {{
    background-color: @surface_container_highest;
    color: @on_surface_variant;
    border-radius: 999px;
    min-height: 18px;
    padding: 0;
    border: none;
    box-shadow: none;
    font-size: 11px;
    font-weight: 700;
    transition: background-color 220ms cubic-bezier(0.2, 0, 0, 1),
                color 220ms cubic-bezier(0.2, 0, 0, 1);
}}

.ws-pill.occupied {{
    background-color: @secondary_container;
    color: @on_secondary_container;
}}

.ws-pill.active {{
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

/* Shared Morphing Shade Card (blurs automatically under Umbriel's `expressive-shade` rule!) */
.morph-card {{
    background-color: @glass_surface;
    border: 1px solid @glass_border;
    border-radius: 26px;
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

/* Mini Quick Settings inner styling */
.qs-title {{
    font-size: 14px;
    font-weight: 700;
    color: @on_surface;
}}

.qs-sub {{
    font-size: 11px;
    color: @on_surface_variant;
}}

.qs-tile {{
    background-color: @surface_container_high;
    color: @on_surface;
    border: 1px solid @glass_border;
    border-radius: 18px;
    padding: 10px 14px;
    min-height: 52px;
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
    border-radius: 24px;
}}

.qs-stat-box {{
    background-color: @surface_container_low;
    border: 1px solid @glass_border;
    border-radius: 14px;
    padding: 8px 12px;
}}

button.flat-icon {{
    background: transparent;
    border: none;
    box-shadow: none;
    padding: 0 6px;
    min-height: 22px;
    color: inherit;
}}
"#
    )
}
