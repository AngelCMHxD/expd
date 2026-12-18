import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Wayland
import Quickshell.Widgets
import Quickshell.Services.SystemTray
import "../theme"
import "../services"
import "topbar"

PanelWindow {
    id: bar

    required property var modelData
    screen: modelData

    anchors {
        top: true
        left: true
        right: true
    }

    implicitHeight: 34
    exclusiveZone: 34
    color: "transparent"

    WlrLayershell.namespace: "expressive-topbar"
    WlrLayershell.layer: WlrLayer.Top

    readonly property string outputName: modelData ? modelData.name : ""
    readonly property bool isMaximized: Umbriel.hasMaximizedOnOutput(outputName)


    // Android-style top-to-bottom contrast scrim (keeps bare status text legible even over bright wallpapers)
    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop {
                position: 0.0
                color: bar.isMaximized
                    ? Theme.alpha(Theme.surface, ShellState.darkMode ? 0.85 : 0.88)
                    : Theme.alpha(Theme.surface, ShellState.darkMode ? 0.78 : 0.80)
                Behavior on color { ColorAnimation { duration: Motion.medium } }
            }
            GradientStop {
                position: 0.62
                color: bar.isMaximized
                    ? Theme.alpha(Theme.surface, ShellState.darkMode ? 0.56 : 0.60)
                    : Theme.alpha(Theme.surface, ShellState.darkMode ? 0.42 : 0.44)
                Behavior on color { ColorAnimation { duration: Motion.medium } }
            }
            GradientStop {
                position: 1.0
                color: "transparent"
            }
        }
    }

    Item {
        anchors.fill: parent
        anchors.leftMargin: 14
        anchors.rightMargin: 14

        // Clicking empty space on the top bar closes any open shade
        MouseArea {
            anchors.fill: parent
            enabled: ShellState.activeOverlay.length > 0
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            onClicked: ShellState.closeOverlay()
        }

        // =====================================================================
        // LEFT: Bare Android Desktop Clock + Date (opens Notifications & Calendar shade)
        // =====================================================================
        Rectangle {
            id: clockPill
            readonly property bool calOpen: ShellState.activeOverlay === "calendar" && Umbriel.isOverlayOutput(modelData)
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            height: 26
            width: clockRow.implicitWidth + 16
            radius: Theme.radiusPill
            color: calOpen
                ? Theme.primary
                : (clockMouse.containsMouse ? Theme.alpha(Theme.surfaceContainerHigh, 0.75) : "transparent")

            Behavior on color { ColorAnimation { duration: Motion.fast } }

            RowLayout {
                id: clockRow
                anchors.centerIn: parent
                spacing: 8

                Text {
                    text: SystemStatus.timeShort
                    color: clockPill.calOpen ? Theme.fgPrimary : Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.DemiBold
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                }

                Text {
                    text: SystemStatus.dateShort
                    color: clockPill.calOpen ? Theme.alpha(Theme.fgPrimary, 0.85) : Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.Medium
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                }
            }

            MouseArea {
                id: clockMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: ShellState.toggleOverlay("calendar", modelData.name)
            }
        }

        // =====================================================================
        // CENTER: Morphing Workspace Dots -> Active App-Icon Pill
        // =====================================================================
        TopBarCenterPill {
            barWin: bar
        }

        // =====================================================================
        // RIGHT: Expressive Shell Live Media Pill + Discord Pill + Android 17 Status Icons
        // =====================================================================
        RowLayout {
            id: rightRow
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            spacing: 8

            function syncOrder() {
                const map = {
                    "media": mediaPill,
                    "tray": trayRow,
                    "keyboard": kbPill,
                    "notifications": bellPill,
                    "status": statusPill
                };
                const desired = [];
                for (const id of ShellState.topBarItems) {
                    if (map[id]) desired.push(map[id]);
                }
                const current = [];
                for (let i = 0; i < rightRow.children.length; i++) {
                    const ch = rightRow.children[i];
                    if (desired.indexOf(ch) !== -1) current.push(ch);
                }
                let same = current.length === desired.length;
                for (let i = 0; same && i < desired.length; i++) {
                    if (current[i] !== desired[i]) same = false;
                }
                if (same) return;
                for (const item of desired) {
                    item.parent = null;
                    item.parent = rightRow;
                }
            }

            Component.onCompleted: syncOrder()

            Connections {
                target: ShellState
                function onTopBarItemsChanged() { rightRow.syncOrder(); }
            }

            // Expressive Shell Live Media Pill (stays visible when paused in dark style; left circle toggles play/pause)
            TopBarMediaPill {
                id: mediaPill
                barWin: bar
            }

            TopBarTrayPill {
                id: trayRow
            }

            // Expressive Shell Keyboard Layout Indicator (shown only when > 1 layout is configured)
            Rectangle {
                id: kbPill
                readonly property bool shown: ShellState.isTopBarItemEnabled("keyboard") && Umbriel.hasMultipleKeyboardLayouts
                visible: opacity > 0.01 || Layout.preferredWidth > 1
                opacity: shown ? 1.0 : 0.0
                scale: shown ? 1.0 : 0.75
                clip: true
                readonly property bool kbOpen: ShellState.activeOverlay === "keyboard" && Umbriel.isOverlayOutput(modelData)

                Layout.preferredWidth: shown ? Math.max(24, kbCodeTxt.implicitWidth + 10) : 0
                Layout.preferredHeight: 24
                radius: 12
                color: kbOpen
                    ? Theme.primary
                    : (kbBarMouse.containsMouse ? Theme.alpha(Theme.surfaceContainerHigh, 0.75) : "transparent")

                Behavior on Layout.preferredWidth { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.5 } }
                Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }
                Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.01 } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                Text {
                    id: kbCodeTxt
                    anchors.centerIn: parent
                    text: Umbriel.currentKeyboardLayoutCode
                    color: kbPill.kbOpen ? Theme.fgPrimary : Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                    font.weight: Font.Bold
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                }

                MouseArea {
                    id: kbBarMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                    onClicked: mouse => {
                        if (mouse.button === Qt.RightButton) {
                            Umbriel.nextKeyboardLayout();
                        } else {
                            ShellState.toggleOverlay("keyboard", modelData.name);
                        }
                    }
                }
            }

            // Notification Bell icon with unread dot (Expressive Shell style, highlights in primary circle when open)
            Rectangle {
                id: bellPill
                readonly property bool shown: ShellState.isTopBarItemEnabled("notifications")
                visible: opacity > 0.01 || Layout.preferredWidth > 1
                opacity: shown ? 1.0 : 0.0
                scale: shown ? 1.0 : 0.75
                clip: true
                readonly property bool notifOpen: ShellState.activeOverlay === "notifications" && Umbriel.isOverlayOutput(modelData)

                Layout.preferredWidth: shown ? 24 : 0
                Layout.preferredHeight: 24
                radius: 12
                color: notifOpen
                    ? Theme.primary
                    : (bellMouse.containsMouse ? Theme.alpha(Theme.surfaceContainerHigh, 0.75) : "transparent")

                Behavior on Layout.preferredWidth { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.5 } }
                Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }
                Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.01 } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                Canvas {
                    id: bellCanvas
                    anchors.centerIn: parent
                    width: 15
                    height: 15
                    property color iconColor: bellPill.notifOpen
                        ? Theme.fgPrimary
                        : (ShellState.dnd ? Theme.fgSurfaceVariant : Theme.fgSurface)
                    Behavior on iconColor { ColorAnimation { duration: Motion.fast } }
                    onIconColorChanged: requestPaint()
                    Component.onCompleted: requestPaint()
                    onPaint: {
                        const ctx = getContext("2d");
                        ctx.clearRect(0, 0, width, height);
                        ctx.fillStyle = iconColor;
                        ctx.beginPath();
                        ctx.arc(7.5, 6.2, 4.1, Math.PI, 0, false);
                        ctx.lineTo(12.2, 10.6);
                        ctx.lineTo(13.2, 11.6);
                        ctx.lineTo(1.8, 11.6);
                        ctx.lineTo(2.8, 10.6);
                        ctx.closePath();
                        ctx.fill();
                        ctx.beginPath();
                        ctx.arc(7.5, 12.6, 1.5, 0, Math.PI * 2);
                        ctx.fill();
                    }
                }

                // Unread dot badge in top-right of bell
                Rectangle {
                    visible: Notifications.count > 0 && !ShellState.dnd
                    anchors.top: parent.top
                    anchors.right: parent.right
                    anchors.topMargin: 3
                    anchors.rightMargin: 3
                    width: 5
                    height: 5
                    radius: 2.5
                    color: bellPill.notifOpen ? Theme.fgPrimary : Theme.primary
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                }

                MouseArea {
                    id: bellMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: ShellState.toggleOverlay("notifications", modelData.name)
                }
            }

            // Expressive Shell / Android 17 Status Cluster (opens Quick Settings; right-click cycles dock)

            TopBarStatusPill {
                id: statusPill
            }
        }
    }
}
