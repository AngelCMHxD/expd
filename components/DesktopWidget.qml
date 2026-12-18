import QtQuick
import Quickshell
import Quickshell.Wayland
import "../theme"
import "../services"
import "desktopwidgets"

// M3 Expressive Desktop Widgets on the wallpaper layer
// - Normal mode: tight per-widget PanelWindows (never blocks wallpaper clicks)
// - Edit mode (ShellState.editingDesktopWidgets): fullscreen editor with snap grid & toolbar
Scope {
    id: root
    required property var modelData

    // Smooth mount/unmount lifecycle so desktop widgets animate in (on startup, toggle on,
    // or exiting edit mode) and animate out (on toggle off) without flashing first.
    property bool _widgetsShown: ShellState.ready && ShellState.desktopWidgetsVisible
    property bool _widgetsMounted: _widgetsShown

    on_WidgetsShownChanged: {
        if (_widgetsShown) {
            unmountTimer.stop();
            _widgetsMounted = true;
        } else {
            unmountTimer.restart();
        }
    }

    Timer {
        id: unmountTimer
        interval: 220
        onTriggered: {
            if (!root._widgetsShown) root._widgetsMounted = false;
        }
    }

    // Normal mode: tight per-widget PanelWindows (non-editable)
    Variants {
        model: (root._widgetsMounted && !ShellState.editingDesktopWidgets) ? ShellState.desktopWidgets : []

        delegate: PanelWindow {
            id: staticWin
            required property var modelData
            screen: root.modelData
            visible: true

            readonly property int pad: 18
            readonly property int widgetIndex: {
                const list = ShellState.desktopWidgets || [];
                for (let i = 0; i < list.length; i++) {
                    if (list[i] && list[i].uid === staticWin.modelData.uid) return i;
                }
                return 0;
            }
            property bool _entered: false
            property bool _animReady: false
            property bool _barsRevealed: false
            readonly property bool _showing: root._widgetsShown && _entered

            on_ShowingChanged: {
                if (_showing) {
                    barsRevealTimer.restart();
                } else {
                    barsRevealTimer.stop();
                    _barsRevealed = false;
                }
            }

            Component.onCompleted: {
                staticWin._animReady = true;
                enterTimer.start();
            }

            // Wait one frame (+ subtle stagger) so Wayland maps the transparent surface
            // before starting the M3 Expressive entrance animation.
            Timer {
                id: enterTimer
                interval: 24 + Math.min(staticWin.widgetIndex, 6) * 38
                running: false
                onTriggered: staticWin._entered = true
            }

            // Fill progress bars right as the widget card settles in
            Timer {
                id: barsRevealTimer
                interval: 110
                running: false
                onTriggered: if (staticWin._showing) staticWin._barsRevealed = true
            }

            anchors { top: true; left: true }
            margins {
                top: Math.round(Number(modelData.y || 52)) - pad
                left: Math.round(Number(modelData.x || 24)) - pad
            }

            implicitWidth: body.width + pad * 2
            implicitHeight: body.height + pad * 2
            exclusiveZone: 0
            color: "transparent"
            mask: Region { item: body }

            WlrLayershell.namespace: "expressive-widget"
            WlrLayershell.layer: WlrLayer.Bottom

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
                        spring: Motion.spatialSpring
                        damping: Motion.spatialDamping
                    }
                }
                Behavior on slideY {
                    enabled: staticWin._animReady
                    SpringAnimation {
                        spring: Motion.spatialSpring
                        damping: Motion.spatialDamping
                    }
                }
            }
        }
    }

    // Edit mode: fullscreen Desktop Widgets Editor with alignment grid & toolbar
    DesktopWidgetEditor {
        screenModelData: root.modelData
    }
}
