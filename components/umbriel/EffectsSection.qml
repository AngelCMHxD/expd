import QtQuick
import QtQuick.Layouts
import "../../theme"

ColumnLayout {
    id: tabEffects
    required property var view
    visible: tabEffects.view.searching ? (Boolean(tabEffects.view.tabMatches.effects) || implicitHeight > 0.5) : (tabEffects.view.currentTab === "effects")
    Layout.fillWidth: true
    spacing: 0

    UmbrielCard {
        view: tabEffects.view
        title: "Shader Effects"

        SegRow {
            label: "Border effect"
            options: {
                const effs = (tabEffects.view.cfgData.available_effects && tabEffects.view.cfgData.available_effects.border) || [];
                return [{ id: "", label: "None" }, ...effs.map(e => ({ id: e, label: e }))];
            }
            currentValue: tabEffects.view.val("effects", "border", "")
            onSelected: v => tabEffects.view.sendPatch({ action: "set_effect", kind: "border", name: v })
        }

        ToggleRow {
            label: "Draw border effect on unfocused windows"
            checked: tabEffects.view.val("effects", "border_unfocused", false)
            onToggled: v => tabEffects.view.setKey("effects", "border_unfocused", v)
        }

        SegRow {
            label: "Cursor effect"
            options: {
                const effs = (tabEffects.view.cfgData.available_effects && tabEffects.view.cfgData.available_effects.cursor) || [];
                return [{ id: "", label: "None" }, ...effs.map(e => ({ id: e, label: e }))];
            }
            currentValue: tabEffects.view.val("effects", "cursor", "")
            onSelected: v => tabEffects.view.sendPatch({ action: "set_effect", kind: "cursor", name: v })
        }

        SegRow {
            label: "Window effect"
            options: {
                const effs = (tabEffects.view.cfgData.available_effects && tabEffects.view.cfgData.available_effects.window) || [];
                return [{ id: "", label: "None" }, ...effs.map(e => ({ id: e, label: e }))];
            }
            currentValue: tabEffects.view.val("effects", "window", "")
            onSelected: v => tabEffects.view.sendPatch({ action: "set_effect", kind: "window", name: v })
        }

        SegRow {
            label: "Screen effect"
            options: {
                const effs = (tabEffects.view.cfgData.available_effects && tabEffects.view.cfgData.available_effects.screen) || [];
                return [{ id: "", label: "None" }, ...effs.map(e => ({ id: e, label: e }))];
            }
            currentValue: tabEffects.view.val("effects", "screen", "")
            onSelected: v => tabEffects.view.sendPatch({ action: "set_effect", kind: "screen", name: v })
        }

        ToggleRow {
            label: "Include effects in screen captures"
            checked: tabEffects.view.val("effects", "in_capture", false)
            onToggled: v => tabEffects.view.setKey("effects", "in_capture", v)
        }

        StepperRow {
            label: "Effects max FPS (0 = monitor Hz)"
            value: tabEffects.view.val("effects", "max_fps", 0)
            step: 15; minVal: 0; maxVal: 240
            onValueChangedRequest: v => tabEffects.view.setKey("effects", "max_fps", Math.round(v))
        }
    }

    UmbrielCard {
        view: tabEffects.view
        title: "Animations & Physics"

        ToggleRow {
            label: "Enable animations"
            checked: tabEffects.view.val("effects", "anim_enabled", true)
            onToggled: v => tabEffects.view.setKey("animation", "enabled", v)
        }

        StepperRow {
            label: "Default animation duration"
            value: tabEffects.view.val("effects", "anim_duration_ms", 250)
            step: 25; minVal: 50; maxVal: 1500; suffix: " ms"
            onValueChangedRequest: v => tabEffects.view.setKey("animation", "duration_ms", Math.round(v))
        }

        SegRow {
            label: "Window open style"
            options: ["popin", "zoom", "slide", "fade", "none"]
            currentValue: tabEffects.view.val("effects", "windows_in_style", "popin")
            onSelected: v => tabEffects.view.setKey("animation.windows_in", "style", v)
        }

        SegRow {
            label: "Window close style"
            options: ["popin", "zoom", "slide", "fade"]
            currentValue: tabEffects.view.val("effects", "windows_out_style", "popin")
            onSelected: v => tabEffects.view.setKey("animation.windows_out", "style", v)
        }

        SegRow {
            label: "Workspace switch style"
            options: ["slide", "reveal"]
            currentValue: tabEffects.view.val("effects", "workspace_style", "slide")
            onSelected: v => tabEffects.view.sendPatch({ action: "set_workspace_style", style: v })
        }

        ToggleRow {
            label: "Elastic window drag physics"
            subtitle: "Wobbly jelly deformation while dragging windows"
            checked: tabEffects.view.val("effects", "drag_physics", false)
            onToggled: v => tabEffects.view.setKey("animation.windows_drag", "physics", v)
        }

        ToggleRow {
            label: "Dim unfocused windows"
            checked: tabEffects.view.val("effects", "dim_unfocused_enabled", false)
            onToggled: v => tabEffects.view.setKey("animation.dim_unfocused", "enabled", v)
        }

        StepperRow {
            label: "Unfocused dim strength"
            value: tabEffects.view.val("effects", "dim_unfocused_dim", 0.0)
            step: 0.05; minVal: 0.0; maxVal: 1.0; decimals: 2
            onValueChangedRequest: v => tabEffects.view.setKey("animation.dim_unfocused", "dim", v)
        }

        StepperRow {
            label: "Modal dialog backdrop dim"
            value: tabEffects.view.val("effects", "dialogs_dim", 0.3)
            step: 0.05; minVal: 0.0; maxVal: 1.0; decimals: 2
            onValueChangedRequest: v => tabEffects.view.setKey("animation.dialogs", "dim", v)
        }

        StepperRow {
            label: "Scratchpad backdrop dim"
            value: tabEffects.view.val("effects", "scratchpad_dim", 0.8)
            step: 0.05; minVal: 0.0; maxVal: 1.0; decimals: 2
            onValueChangedRequest: v => tabEffects.view.setKey("animation.scratchpad", "dim", v)
        }

        ToggleRow {
            label: "Blur scratchpad backdrop"
            checked: tabEffects.view.val("effects", "scratchpad_blur", false)
            onToggled: v => tabEffects.view.setKey("animation.scratchpad", "blur", v)
        }
    }
}
