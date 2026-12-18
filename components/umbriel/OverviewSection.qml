import QtQuick
import QtQuick.Layouts
import "../../theme"

ColumnLayout {
    id: tabOverview
    required property var view
    visible: tabOverview.view.searching ? (Boolean(tabOverview.view.tabMatches.overview) || implicitHeight > 0.5) : (tabOverview.view.currentTab === "overview")
    Layout.fillWidth: true
    spacing: 0

    UmbrielCard {
        view: tabOverview.view
        title: "Workspace Overview"

        StepperRow {
            label: "Overview zoom"
            value: tabOverview.view.val("overview", "zoom", 0.5)
            step: 0.05; minVal: 0.1; maxVal: 0.75; decimals: 2
            onValueChangedRequest: v => tabOverview.view.setKey("overview", "zoom", v)
        }
        ToggleRow {
            label: "Blur overview background"
            checked: tabOverview.view.val("overview", "background_blur", true)
            onToggled: v => tabOverview.view.setKey("overview", "background_blur", v)
        }
        ToggleRow {
            label: "Show window titles"
            checked: tabOverview.view.val("overview", "titles", true)
            onToggled: v => tabOverview.view.setKey("overview", "titles", v)
        }
        ToggleRow {
            label: "Show close buttons"
            checked: tabOverview.view.val("overview", "close_buttons", true)
            onToggled: v => tabOverview.view.setKey("overview", "close_buttons", v)
        }
        ToggleRow {
            label: "Show shortcut badges"
            checked: tabOverview.view.val("overview", "shortcuts", true)
            onToggled: v => tabOverview.view.setKey("overview", "shortcuts", v)
        }
        ToggleRow {
            label: "Show workspace wallpaper"
            checked: tabOverview.view.val("overview", "workspace_wallpaper", true)
            onToggled: v => tabOverview.view.setKey("overview", "workspace_wallpaper", v)
        }
        ToggleRow {
            label: "Spread across all outputs"
            checked: tabOverview.view.val("overview", "spread_all_outputs", true)
            onToggled: v => tabOverview.view.setKey("overview.spread", "all_outputs", v)
        }
        ToggleRow {
            label: "Spread across all workspaces"
            checked: tabOverview.view.val("overview", "spread_all_workspaces", true)
            onToggled: v => tabOverview.view.setKey("overview.spread", "all_workspaces", v)
        }
    }

    UmbrielCard {
        view: tabOverview.view
        title: "Hot Corners"

        ToggleRow {
            label: "Top-left hot corner"
            checked: tabOverview.view.val("overview", "tl_enabled", false)
            onToggled: v => tabOverview.view.setKey("hot_corners.top_left", "enabled", v)
        }
        StepperRow {
            label: "Top-left delay"
            value: tabOverview.view.val("overview", "tl_delay_ms", 500)
            step: 50; minVal: 0; maxVal: 2000; suffix: " ms"
            onValueChangedRequest: v => tabOverview.view.setKey("hot_corners.top_left", "delay_ms", Math.round(v))
        }
        ToggleRow {
            label: "Top-right hot corner"
            checked: tabOverview.view.val("overview", "tr_enabled", false)
            onToggled: v => tabOverview.view.setKey("hot_corners.top_right", "enabled", v)
        }
        ToggleRow {
            label: "Bottom-left hot corner"
            checked: tabOverview.view.val("overview", "bl_enabled", false)
            onToggled: v => tabOverview.view.setKey("hot_corners.bottom_left", "enabled", v)
        }
        ToggleRow {
            label: "Bottom-right hot corner"
            checked: tabOverview.view.val("overview", "br_enabled", false)
            onToggled: v => tabOverview.view.setKey("hot_corners.bottom_right", "enabled", v)
        }
    }
}
