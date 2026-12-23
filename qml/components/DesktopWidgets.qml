import QtQuick
import Expressive 1.0
import "../theme"
import "desktopwidgets"

// M3 Expressive Desktop Widgets on the wallpaper layer:
// - Normal mode: tight per-widget bottom-layer LayerWindows with input mask
// - Edit mode: fullscreen overlay editor with snap grid & floating toolbar
QtObject {
    id: root

    property bool editing: false
    readonly property var widgetsList: (Core.config && Core.config.desktopWidgets) ? Core.config.desktopWidgets : []
    readonly property bool widgetsVisible: Boolean(Core.config && Core.config.desktopWidgetsVisible)
    readonly property bool needsSysmon: {
        if (!widgetsVisible && !editing) return false;
        for (let i = 0; i < widgetsList.length; i++) {
            const t = String(widgetsList[i].type || "");
            if (t === "sysmon" || t === "storage") return true;
        }
        return false;
    }

    property bool _widgetsMounted: widgetsVisible
    property bool _sysmonRunning: false

    onWidgetsVisibleChanged: {
        if (widgetsVisible) {
            unmountTimer.stop();
            _widgetsMounted = true;
        } else {
            editing = false;
            unmountTimer.restart();
        }
    }

    onNeedsSysmonChanged: {
        if (needsSysmon && !_sysmonRunning) {
            _sysmonRunning = true;
            Core.dispatch("sysmon.widgetsStart");
        } else if (!needsSysmon && _sysmonRunning) {
            _sysmonRunning = false;
            Core.dispatch("sysmon.widgetsStop");
        }
    }

    Component.onCompleted: {
        if (needsSysmon) {
            _sysmonRunning = true;
            Core.dispatch("sysmon.widgetsStart");
        }
    }

    Component.onDestruction: {
        if (_sysmonRunning) {
            Core.dispatch("sysmon.widgetsStop");
        }
    }

    property Timer unmountTimer: Timer {
        interval: 220
        onTriggered: {
            if (!root.widgetsVisible) root._widgetsMounted = false;
        }
    }

    property var widgetWindows: Instantiator {
        model: (root._widgetsMounted && !root.editing) ? root.widgetsList : []

        delegate: LayerWindow {
            id: staticWin
            required property var modelData
            required property int index

            readonly property int pad: 18
            property bool _entered: false
            property bool _animReady: false
            property bool _barsRevealed: false
            readonly property bool _showing: root.widgetsVisible && _entered

            layerVisible: true
            anchorTop: true
            anchorLeft: true
            marginTop: Math.round(Number(modelData.y || 52)) - pad
            marginLeft: Math.round(Number(modelData.x || 24)) - pad
            width: body.width + pad * 2
            height: body.height + pad * 2
            exclusiveZone: 0
            layer: "bottom"
            keyboardFocus: "none"
            scope: "expressive-widget"
            maskEnabled: true
            maskRect: Qt.rect(pad, pad, body.width, body.height)

            on_ShowingChanged: {
                if (_showing) {
                    barsRevealTimer.restart();
                } else {
                    barsRevealTimer.stop();
                    _barsRevealed = false;
                }
            }

            Component.onCompleted: {
                _animReady = true;
                enterTimer.start();
            }

            Timer {
                id: enterTimer
                interval: 24 + Math.min(staticWin.index, 6) * 38
                running: false
                onTriggered: staticWin._entered = true
            }

            Timer {
                id: barsRevealTimer
                interval: 110
                running: false
                onTriggered: if (staticWin._showing) staticWin._barsRevealed = true
            }

            WidgetBody {
                id: body
                widgetData: staticWin.modelData
                editMode: false
                barsRevealed: staticWin._barsRevealed
                property real slideY: staticWin._showing ? 0 : 14
                x: staticWin.pad
                y: staticWin.pad + slideY
                opacity: staticWin._showing ? 1.0 : 0.0
                scale: staticWin._showing ? 1.0 : 0.88
                transformOrigin: Item.Center
                onRequestEdit: root.editing = true

                Behavior on opacity {
                    enabled: staticWin._animReady
                    NumberAnimation {
                        duration: staticWin._showing ? 220 : 150
                        easing.type: staticWin._showing ? Easing.OutCubic : Easing.InQuad
                    }
                }
                Behavior on scale {
                    enabled: staticWin._animReady
                    SpringAnimation {
                        spring: Motion.popSpring
                        damping: Motion.popDamping
                    }
                }
                Behavior on slideY {
                    enabled: staticWin._animReady
                    SpringAnimation {
                        spring: Motion.popSpring
                        damping: Motion.popDamping
                    }
                }
            }
        }
    }

    property var editorWin: DesktopWidgetEditor {
        active: root.widgetsVisible && root.editing
        onDoneRequested: root.editing = false
    }
}
