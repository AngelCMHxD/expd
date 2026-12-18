import QtQuick
import QtQuick.Layouts
import "../../theme"

ColumnLayout {
    id: tabLayout
    required property var view
    visible: tabLayout.view.searching ? (Boolean(tabLayout.view.tabMatches.layout) || implicitHeight > 0.5) : (tabLayout.view.currentTab === "layout")
    Layout.fillWidth: true
    spacing: 0

    UmbrielCard {
        view: tabLayout.view
        title: "General Layout"

        SegRow {
            label: "Default layout mode"
            options: ["scrolling", "dwindle", "master", "stacking"]
            currentValue: tabLayout.view.val("layout", "mode", "scrolling")
            onSelected: v => tabLayout.view.setKey("layout", "mode", v)
        }

        StepperRow {
            label: "Window gap"
            value: tabLayout.view.val("layout", "gap", 8)
            step: 2; minVal: 0; maxVal: 100; suffix: " px"
            onValueChangedRequest: v => tabLayout.view.setKey("layout", "gap", Math.round(v))
        }

        SegRow {
            label: "Client maximize button"
            options: [{ id: "column", label: "Column" }, { id: "edges", label: "Edges" }]
            currentValue: tabLayout.view.val("layout", "client_maximize", "column")
            onSelected: v => tabLayout.view.setKey("layout", "client_maximize", v)
        }
    }

    UmbrielCard {
        view: tabLayout.view
        title: "Scrolling Layout"

        StepperRow {
            label: "Default column width"
            value: tabLayout.view.val("layout", "default_extent_fraction", 0.5)
            step: 0.05; minVal: 0.1; maxVal: 4.0; decimals: 2
            onValueChangedRequest: v => tabLayout.view.setKey("layout.scrolling", "default_extent_fraction", v)
        }

        SegRow {
            label: "Center focused column"
            options: ["never", "always", "on_overflow"]
            currentValue: tabLayout.view.val("layout", "center_focused", "never")
            onSelected: v => tabLayout.view.setKey("layout.scrolling", "center_focused", v)
        }

        ToggleRow {
            label: "Center underfull strip"
            checked: tabLayout.view.val("layout", "center_underfull_strip", true)
            onToggled: v => tabLayout.view.setKey("layout.scrolling", "center_underfull_strip", v)
        }

        ToggleRow {
            label: "Center on overview select"
            checked: tabLayout.view.val("layout", "center_on_overview_select", false)
            onToggled: v => tabLayout.view.setKey("layout.scrolling", "center_on_overview_select", v)
        }

        StepperRow {
            label: "Wheel scroll step"
            value: tabLayout.view.val("layout", "scroll_step", 60)
            step: 10; minVal: 10; maxVal: 400; suffix: " px"
            onValueChangedRequest: v => tabLayout.view.setKey("layout.scrolling", "scroll_step", Math.round(v))
        }
    }

    UmbrielCard {
        view: tabLayout.view
        title: "Master, Dwindle & Stacking"

        SegRow {
            label: "Master position"
            options: ["left", "right", "center"]
            currentValue: tabLayout.view.val("layout", "master_position", "left")
            onSelected: v => tabLayout.view.setKey("layout.master", "position", v)
        }

        StepperRow {
            label: "Master width fraction"
            value: tabLayout.view.val("layout", "master_width", 0.55)
            step: 0.05; minVal: 0.1; maxVal: 0.9; decimals: 2
            onValueChangedRequest: v => tabLayout.view.setKey("layout.master", "default_width_fraction", v)
        }

        ToggleRow {
            label: "New window becomes master"
            checked: tabLayout.view.val("layout", "master_new_becomes_master", false)
            onToggled: v => tabLayout.view.setKey("layout.master", "new_becomes_master", v)
        }

        ToggleRow {
            label: "Dwindle preserve split"
            checked: tabLayout.view.val("layout", "dwindle_preserve_split", false)
            onToggled: v => tabLayout.view.setKey("layout.dwindle", "preserve_split", v)
        }

        ToggleRow {
            label: "Stacking edge drop zones"
            checked: tabLayout.view.val("layout", "stacking_drop_zones", true)
            onToggled: v => tabLayout.view.setKey("layout.stacking", "drop_zones", v)
        }
    }

    UmbrielCard {
        view: tabLayout.view
        title: "Tab Groups"

        SegRow {
            label: "Default display"
            options: ["normal", "tabbed"]
            currentValue: tabLayout.view.val("layout", "tabs_default_display", "normal")
            onSelected: v => tabLayout.view.setKey("layout.tabs", "default_display", v)
        }

        SegRow {
            label: "New tab position"
            options: ["end", "after_active"]
            currentValue: tabLayout.view.val("layout", "tabs_new_position", "end")
            onSelected: v => tabLayout.view.setKey("layout.tabs", "new_tab_position", v)
        }

        ToggleRow {
            label: "Middle-click closes tab"
            checked: tabLayout.view.val("layout", "tabs_middle_click_closes", false)
            onToggled: v => tabLayout.view.setKey("layout.tabs", "middle_click_closes", v)
        }

        ToggleRow {
            label: "Scroll switches tabs"
            checked: tabLayout.view.val("layout", "tabs_scroll_switches", true)
            onToggled: v => tabLayout.view.setKey("layout.tabs", "scroll_switches_tabs", v)
        }
    }

    UmbrielCard {
        view: tabLayout.view
        title: "Extra Struts (Margins)"
        StepperRow {
            label: "Top strut"; value: tabLayout.view.val("layout", "struts_top", 0)
            step: 4; minVal: -100; maxVal: 200; suffix: " px"
            onValueChangedRequest: v => tabLayout.view.setKey("layout.struts", "top", Math.round(v))
        }
        StepperRow {
            label: "Bottom strut"; value: tabLayout.view.val("layout", "struts_bottom", 0)
            step: 4; minVal: -100; maxVal: 200; suffix: " px"
            onValueChangedRequest: v => tabLayout.view.setKey("layout.struts", "bottom", Math.round(v))
        }
        StepperRow {
            label: "Left strut"; value: tabLayout.view.val("layout", "struts_left", 0)
            step: 4; minVal: -100; maxVal: 200; suffix: " px"
            onValueChangedRequest: v => tabLayout.view.setKey("layout.struts", "left", Math.round(v))
        }
        StepperRow {
            label: "Right strut"; value: tabLayout.view.val("layout", "struts_right", 0)
            step: 4; minVal: -100; maxVal: 200; suffix: " px"
            onValueChangedRequest: v => tabLayout.view.setKey("layout.struts", "right", Math.round(v))
        }
    }
}
