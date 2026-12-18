import QtQuick
import QtQuick.Layouts
import "../../theme"

ColumnLayout {
    id: tabLooks
    required property var view
    visible: tabLooks.view.searching ? (Boolean(tabLooks.view.tabMatches.looks) || implicitHeight > 0.5) : (tabLooks.view.currentTab === "looks")
    Layout.fillWidth: true
    spacing: 0

    UmbrielCard {
        view: tabLooks.view
        title: "Windows & Borders"

        StepperRow {
            label: "Border width"; value: tabLooks.view.val("appearance", "border_width", 2)
            step: 1; minVal: 0; maxVal: 20; suffix: " px"
            onValueChangedRequest: v => tabLooks.view.setKey("appearance", "border_width", Math.round(v))
        }
        StepperRow {
            label: "Outer border width"; value: tabLooks.view.val("appearance", "outer_border_width", 0)
            step: 1; minVal: 0; maxVal: 20; suffix: " px"
            onValueChangedRequest: v => tabLooks.view.setKey("appearance", "outer_border_width", Math.round(v))
        }
        StepperRow {
            label: "Window corner radius"; value: tabLooks.view.val("appearance", "corner_radius", 10)
            step: 2; minVal: 0; maxVal: 48; suffix: " px"
            onValueChangedRequest: v => tabLooks.view.setKey("appearance", "corner_radius", Math.round(v))
        }
        StepperRow {
            label: "Drag opacity"; value: tabLooks.view.val("appearance", "drag_opacity", 0.75)
            step: 0.05; minVal: 0.1; maxVal: 1.0; decimals: 2
            onValueChangedRequest: v => tabLooks.view.setKey("appearance", "drag_opacity", v)
        }
        ToggleRow {
            label: "Prefer server-side decorations (no CSD)"
            checked: tabLooks.view.val("appearance", "prefer_no_csd", true)
            onToggled: v => tabLooks.view.setKey("appearance", "prefer_no_csd", v)
        }
        ToggleRow {
            label: "Opaque fullscreen"
            checked: tabLooks.view.val("appearance", "opaque_fullscreen", true)
            onToggled: v => tabLooks.view.setKey("appearance", "opaque_fullscreen", v)
        }
    }

    UmbrielCard {
        view: tabLooks.view
        title: "Blur"

        ToggleRow {
            label: "Enable blur"
            checked: tabLooks.view.val("appearance", "blur_enabled", true)
            onToggled: v => tabLooks.view.setKey("appearance.blur", "enabled", v)
        }
        StepperRow {
            label: "Blur radius"; value: tabLooks.view.val("appearance", "blur_radius", 5)
            step: 1; minVal: 0; maxVal: 100
            onValueChangedRequest: v => tabLooks.view.setKey("appearance.blur", "radius", Math.round(v))
        }
        StepperRow {
            label: "Blur passes"; value: tabLooks.view.val("appearance", "blur_passes", 2)
            step: 1; minVal: 0; maxVal: 8
            onValueChangedRequest: v => tabLooks.view.setKey("appearance.blur", "passes", Math.round(v))
        }
        StepperRow {
            label: "Blur noise"; value: tabLooks.view.val("appearance", "blur_noise", 0.02)
            step: 0.01; minVal: 0.0; maxVal: 1.0; decimals: 2
            onValueChangedRequest: v => tabLooks.view.setKey("appearance.blur", "noise", v)
        }
        StepperRow {
            label: "Blur brightness"; value: tabLooks.view.val("appearance", "blur_brightness", 0.9)
            step: 0.05; minVal: 0.0; maxVal: 2.0; decimals: 2
            onValueChangedRequest: v => tabLooks.view.setKey("appearance.blur", "brightness", v)
        }
        StepperRow {
            label: "Blur contrast"; value: tabLooks.view.val("appearance", "blur_contrast", 0.9)
            step: 0.05; minVal: 0.0; maxVal: 2.0; decimals: 2
            onValueChangedRequest: v => tabLooks.view.setKey("appearance.blur", "contrast", v)
        }
        StepperRow {
            label: "Blur saturation"; value: tabLooks.view.val("appearance", "blur_saturation", 1.1)
            step: 0.05; minVal: 0.0; maxVal: 2.0; decimals: 2
            onValueChangedRequest: v => tabLooks.view.setKey("appearance.blur", "saturation", v)
        }
        ToggleRow {
            label: "Optimized wallpaper blur"
            checked: tabLooks.view.val("appearance", "blur_optimized", true)
            onToggled: v => tabLooks.view.setKey("appearance.blur", "optimized", v)
        }
        ToggleRow {
            label: "Honor client blur requests"
            checked: tabLooks.view.val("appearance", "blur_client_requests", true)
            onToggled: v => tabLooks.view.setKey("appearance.blur", "client_requests", v)
        }
    }

    UmbrielCard {
        view: tabLooks.view
        title: "Shadows"
        ToggleRow {
            label: "Enable window shadows"
            checked: tabLooks.view.val("appearance", "shadow_enabled", true)
            onToggled: v => tabLooks.view.setKey("appearance.shadow", "enabled", v)
        }
        StepperRow {
            label: "Shadow softness"; value: tabLooks.view.val("appearance", "shadow_softness", 10)
            step: 2; minVal: 0; maxVal: 100
            onValueChangedRequest: v => tabLooks.view.setKey("appearance.shadow", "softness", Math.round(v))
        }
        StepperRow {
            label: "Shadow X offset"; value: tabLooks.view.val("appearance", "shadow_offset_x", 2)
            step: 1; minVal: -50; maxVal: 50; suffix: " px"
            onValueChangedRequest: v => tabLooks.view.setKey("appearance.shadow", "offset_x", Math.round(v))
        }
        StepperRow {
            label: "Shadow Y offset"; value: tabLooks.view.val("appearance", "shadow_offset_y", 2)
            step: 1; minVal: -50; maxVal: 50; suffix: " px"
            onValueChangedRequest: v => tabLooks.view.setKey("appearance.shadow", "offset_y", Math.round(v))
        }
    }

    UmbrielCard {
        view: tabLooks.view
        title: "Title Bar & Tab Bar"

        SegRow {
            label: "Title bar mode"
            options: ["off", "on", "negotiated", "forced"]
            currentValue: tabLooks.view.val("appearance", "title_bar_mode", "off")
            onSelected: v => tabLooks.view.setKey("appearance.title_bar", "mode", v)
        }
        StepperRow {
            label: "Title bar height"; value: tabLooks.view.val("appearance", "title_bar_height", 28)
            step: 2; minVal: 16; maxVal: 64; suffix: " px"
            onValueChangedRequest: v => tabLooks.view.setKey("appearance.title_bar", "height", Math.round(v))
        }
        SegRow {
            label: "Title bar buttons side"
            options: ["left", "right"]
            currentValue: tabLooks.view.val("appearance", "title_bar_button_position", "right")
            onSelected: v => tabLooks.view.setKey("appearance.title_bar", "button_position", v)
        }
        SegRow {
            label: "Title bar button glyphs"
            options: ["always", "hover", "never"]
            currentValue: tabLooks.view.val("appearance", "title_bar_button_glyph", "hover")
            onSelected: v => tabLooks.view.setKey("appearance.title_bar", "button_glyph", v)
        }
        ToggleRow {
            label: "Show tab group bar"
            checked: tabLooks.view.val("appearance", "tab_bar_visible", true)
            onToggled: v => tabLooks.view.setKey("appearance.tab_bar", "visible", v)
        }
        SegRow {
            label: "Tab bar style"
            options: ["titles", "indicator"]
            currentValue: tabLooks.view.val("appearance", "tab_bar_style", "titles")
            onSelected: v => tabLooks.view.setKey("appearance.tab_bar", "style", v)
        }
        SegRow {
            label: "Tab bar position"
            options: ["top", "bottom", "left", "right"]
            currentValue: tabLooks.view.val("appearance", "tab_bar_position", "top")
            onSelected: v => tabLooks.view.setKey("appearance.tab_bar", "position", v)
        }
    }
}
