import QtQuick
import QtQuick.Layouts
import Expressive 1.0
import "../theme"
import "topbar"

LayerWindow {
    id: barWin

    property string activeOverlay: ""
    signal toggleOverlay(string name)
    signal closeOverlay()

    layerVisible: true
    height: 34
    anchorTop: !Core.sideBySide
    anchorBottom: Core.sideBySide
    anchorLeft: true
    anchorRight: true
    exclusiveZone: 34
    layer: "top"
    keyboardFocus: "none"
    scope: "expressive-topbar"

    property string timeText: ""
    property string dateText: ""

    function updateClock() {
        const d = new Date();
        const use24 = Core.config && Core.config.use24hClock;
        let h = d.getHours();
        const m = String(d.getMinutes()).padStart(2, "0");
        if (use24) {
            timeText = String(h).padStart(2, "0") + ":" + m;
        } else {
            const ampm = h >= 12 ? "PM" : "AM";
            h = h % 12;
            if (h === 0) h = 12;
            timeText = h + ":" + m + " " + ampm;
        }
        const days = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
        const months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        dateText = days[d.getDay()] + ", " + months[d.getMonth()] + " " + d.getDate();
    }

    Timer {
        interval: 1000
        running: true
        repeat: true
        triggeredOnStart: true
        onTriggered: barWin.updateClock()
    }

    // Android-style top-to-bottom contrast scrim (flipped bottom-to-top in --side-by-side mode)
    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop {
                position: Core.sideBySide ? 1.0 : 0.0
                color: Theme.alpha(Theme.surface, Theme.darkMode ? 0.78 : 0.80)
                Behavior on color { ColorAnimation { duration: Motion.medium } }
            }
            GradientStop {
                position: Core.sideBySide ? 0.38 : 0.62
                color: Theme.alpha(Theme.surface, Theme.darkMode ? 0.42 : 0.44)
                Behavior on color { ColorAnimation { duration: Motion.medium } }
            }
            GradientStop {
                position: Core.sideBySide ? 0.0 : 1.0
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
            enabled: barWin.activeOverlay.length > 0
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            onClicked: barWin.closeOverlay()
        }

        // LEFT: Bare Android Desktop Clock + Date + live PSS badge
        RowLayout {
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            spacing: 8

            Rectangle {
                id: clockPill
                readonly property bool calOpen: barWin.activeOverlay === "calendar"
                Layout.preferredHeight: 26
                Layout.preferredWidth: clockRow.implicitWidth + 16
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
                        text: barWin.timeText
                        color: clockPill.calOpen ? Theme.fgPrimary : Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                        font.weight: Font.DemiBold
                        Behavior on color { ColorAnimation { duration: Motion.fast } }
                    }
                    Text {
                        text: barWin.dateText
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
                    onClicked: barWin.toggleOverlay("calendar")
                }
            }

            Text {
                visible: Core.stats && Number(Core.stats.pss || 0) > 0
                text: (Core.stats && Number(Core.stats.pss || 0) > 0)
                    ? ("PSS " + Number(Core.stats.pss).toFixed(1) + " MiB")
                    : ""
                color: Theme.alpha(Theme.fgSurfaceVariant, 0.72)
                font.family: Theme.fontMono
                font.pixelSize: 10
            }
        }

        // CENTER: Morphing Workspace Dots -> Active App-Icon Pill + Scratchpads
        TopBarCenterPill {}

        // RIGHT: Live Media Pill + Tray + Keyboard Layout + Bell + Status Cluster
        RowLayout {
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            spacing: 8

            TopBarMediaPill {
                barWin: barWin
            }

            TopBarTrayPill {}

            // Keyboard Layout Indicator (shown only when > 1 layout)
            Rectangle {
                id: kbPill
                readonly property var umb: Core.umbriel || ({})
                readonly property bool shown: Boolean(umb.hasMultipleLayouts)
                readonly property bool kbOpen: barWin.activeOverlay === "keyboard"
                visible: opacity > 0.01 || Layout.preferredWidth > 1
                opacity: shown ? 1.0 : 0.0
                scale: shown ? 1.0 : 0.75
                clip: true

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
                    text: String(kbPill.umb.currentLayoutCode || "")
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
                        if (mouse.button === Qt.RightButton) Core.dispatch("umbriel.nextKeyboardLayout");
                        else barWin.toggleOverlay("keyboard");
                    }
                }
            }

            // Notification Bell (exact v1 Canvas bell + unread dot)
            Rectangle {
                id: bellPill
                readonly property var n: Core.notifications || ({})
                readonly property bool dnd: Boolean(n.dnd)
                readonly property int unreadCount: Number(n.count || 0)
                readonly property bool notifOpen: barWin.activeOverlay === "notifications"

                Layout.preferredWidth: 24
                Layout.preferredHeight: 24
                radius: 12
                color: notifOpen
                    ? Theme.primary
                    : (bellMouse.containsMouse ? Theme.alpha(Theme.surfaceContainerHigh, 0.75) : "transparent")
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                Canvas {
                    anchors.centerIn: parent
                    width: 15
                    height: 15
                    property color iconColor: bellPill.notifOpen
                        ? Theme.fgPrimary
                        : (bellPill.dnd ? Theme.fgSurfaceVariant : Theme.fgSurface)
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

                Rectangle {
                    visible: bellPill.unreadCount > 0 && !bellPill.dnd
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
                    onClicked: barWin.toggleOverlay("notifications")
                }
            }

            TopBarStatusPill {
                barWin: barWin
            }
        }
    }
}
