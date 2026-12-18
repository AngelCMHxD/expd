import QtQuick
import QtQuick.Layouts
import "../../theme"

ColumnLayout {
    id: tabInput
    required property var view
    visible: tabInput.view.searching ? (Boolean(tabInput.view.tabMatches.input) || implicitHeight > 0.5) : (tabInput.view.currentTab === "input")
    Layout.fillWidth: true
    spacing: 0

    UmbrielCard {
        view: tabInput.view
        title: "Focus & Pointer"

        SegRow {
            label: "Focus follows mouse"
            options: ["off", "sloppy", "always"]
            currentValue: tabInput.view.val("input", "follows_mouse", "off")
            onSelected: v => tabInput.view.setKey("input.focus", "follows_mouse", v)
        }
        ToggleRow {
            label: "Hover raises focused window"
            checked: tabInput.view.val("input", "hover_raises", true)
            onToggled: v => tabInput.view.setKey("input.focus", "hover_raises", v)
        }
        ToggleRow {
            label: "Refocus raises window"
            checked: tabInput.view.val("input", "refocus_raises", true)
            onToggled: v => tabInput.view.setKey("input.focus", "refocus_raises", v)
        }
        ToggleRow {
            label: "Cursor follows focus"
            checked: tabInput.view.val("input", "cursor_follows_focus", false)
            onToggled: v => tabInput.view.setKey("input.cursor", "follows_focus", v)
        }
        ToggleRow {
            label: "Middle-click paste"
            checked: tabInput.view.val("input", "middle_click_paste", true)
            onToggled: v => tabInput.view.setKey("input", "middle_click_paste", v)
        }
        ToggleRow {
            label: "Client window drag"
            checked: tabInput.view.val("input", "client_window_drag", true)
            onToggled: v => tabInput.view.setKey("input", "client_window_drag", v)
        }
        SegRow {
            label: "Window drag toggle"
            options: ["none", "floating", "pinned"]
            currentValue: tabInput.view.val("input", "window_drag_toggle", "none")
            onSelected: v => tabInput.view.setKey("input", "window_drag_toggle", v)
        }
        SegRow {
            label: "Mod + Right double-click"
            options: ["none", "maximize"]
            currentValue: tabInput.view.val("input", "mod_right_double_click", "none")
            onSelected: v => tabInput.view.setKey("input", "mod_right_double_click", v)
        }
    }

    UmbrielCard {
        view: tabInput.view
        title: "Keyboard"

        ToggleRow {
            label: "Enable NumLock on connect"
            checked: tabInput.view.val("input", "numlock_toggle", false)
            onToggled: v => tabInput.view.setKey("input.keyboard", "numlock_toggle", v)
        }
        StepperRow {
            label: "Key repeat delay"
            value: tabInput.view.val("input", "repeat_delay", 600)
            step: 50; minVal: 100; maxVal: 2000; suffix: " ms"
            onValueChangedRequest: v => tabInput.view.setKey("input.keyboard", "repeat_delay", Math.round(v))
        }
        StepperRow {
            label: "Key repeat rate"
            value: tabInput.view.val("input", "repeat_rate", 25)
            step: 5; minVal: 5; maxVal: 120; suffix: "/s"
            onValueChangedRequest: v => tabInput.view.setKey("input.keyboard", "repeat_rate", Math.round(v))
        }
        SegRow {
            label: "Track keyboard layout"
            options: ["global", "window"]
            currentValue: tabInput.view.val("input", "track_layout", "global")
            onSelected: v => tabInput.view.setKey("input.keyboard", "track_layout", v)
        }
    }

    UmbrielCard {
        view: tabInput.view
        title: "Touchpad"

        ToggleRow {
            label: "Touchpad enabled"
            checked: tabInput.view.val("input", "tp_enabled", true)
            onToggled: v => tabInput.view.setKey("input.touchpad", "enabled", v)
        }
        ToggleRow {
            label: "Natural scroll"
            checked: tabInput.view.val("input", "tp_natural_scroll", false)
            onToggled: v => tabInput.view.setKey("input.touchpad", "natural_scroll", v)
        }
        ToggleRow {
            label: "Tap to click"
            checked: tabInput.view.val("input", "tp_tap", true)
            onToggled: v => tabInput.view.setKey("input.touchpad", "tap", v)
        }
        ToggleRow {
            label: "Disable while typing"
            checked: tabInput.view.val("input", "tp_dwt", true)
            onToggled: v => tabInput.view.setKey("input.touchpad", "disable_while_typing", v)
        }
        ToggleRow {
            label: "Disable on external mouse"
            checked: tabInput.view.val("input", "tp_disable_ext", false)
            onToggled: v => tabInput.view.setKey("input.touchpad", "disable_on_external_mouse", v)
        }
        SegRow {
            label: "Click method"
            options: ["button_areas", "clickfinger"]
            currentValue: tabInput.view.val("input", "tp_click_method", "button_areas")
            onSelected: v => tabInput.view.setKey("input.touchpad", "click_method", v)
        }
        SegRow {
            label: "Scroll method"
            options: ["two_finger", "edge", "none"]
            currentValue: tabInput.view.val("input", "tp_scroll_method", "two_finger")
            onSelected: v => tabInput.view.setKey("input.touchpad", "scroll_method", v)
        }
        SegRow {
            label: "Touchpad acceleration"
            options: ["adaptive", "flat"]
            currentValue: tabInput.view.val("input", "tp_accel", "adaptive")
            onSelected: v => tabInput.view.setKey("input.touchpad", "accel_profile", v)
        }
        StepperRow {
            label: "Touchpad sensitivity"
            value: tabInput.view.val("input", "tp_sensitivity", 0.0)
            step: 0.1; minVal: -1.0; maxVal: 1.0; decimals: 1
            onValueChangedRequest: v => tabInput.view.setKey("input.touchpad", "sensitivity", v)
        }
    }

    UmbrielCard {
        view: tabInput.view
        title: "Mouse & Cursor"

        ToggleRow {
            label: "Mouse natural scroll"
            checked: tabInput.view.val("input", "mouse_natural_scroll", false)
            onToggled: v => tabInput.view.setKey("input.mouse", "natural_scroll", v)
        }
        SegRow {
            label: "Mouse acceleration"
            options: ["adaptive", "flat"]
            currentValue: tabInput.view.val("input", "mouse_accel", "adaptive")
            onSelected: v => tabInput.view.setKey("input.mouse", "accel_profile", v)
        }
        StepperRow {
            label: "Mouse sensitivity"
            value: tabInput.view.val("input", "mouse_sensitivity", 0.0)
            step: 0.1; minVal: -1.0; maxVal: 1.0; decimals: 1
            onValueChangedRequest: v => tabInput.view.setKey("input.mouse", "sensitivity", v)
        }
        StepperRow {
            label: "Cursor size"
            value: tabInput.view.val("input", "cursor_size", 24)
            step: 2; minVal: 12; maxVal: 96; suffix: " px"
            onValueChangedRequest: v => tabInput.view.setKey("input.cursor", "size", Math.round(v))
        }
        ToggleRow {
            label: "Hardware cursor"
            checked: tabInput.view.val("input", "cursor_hardware", true)
            onToggled: v => tabInput.view.setKey("input.cursor", "hardware_cursor", v)
        }
        ToggleRow {
            label: "Hide cursor while typing"
            checked: tabInput.view.val("input", "cursor_hide_typing", false)
            onToggled: v => tabInput.view.setKey("input.cursor", "hide_when_typing", v)
        }
    }
}
