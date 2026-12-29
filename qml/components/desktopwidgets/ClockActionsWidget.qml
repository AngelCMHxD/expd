import QtQuick
import QtQuick.Layouts
import "../../theme"

ColumnLayout {
    id: widgetRoot
    property bool editMode: false
    anchors.fill: parent
    anchors.margins: 18
    spacing: 10

    readonly property bool use24h: Boolean(Core.config && Core.config.use24hClock)
    readonly property int openWindows: {
        const list = (Core.umbriel && Core.umbriel.windows) ? Core.umbriel.windows : [];
        return list.length;
    }

    property string weekdayFull: ""
    property string dayNumber: ""
    property string timeShort: ""
    property string monthDay: ""

    function refreshClock() {
        const d = new Date();
        const days = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
        const months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        weekdayFull = days[d.getDay()];
        dayNumber = String(d.getDate());
        monthDay = months[d.getMonth()] + " " + d.getDate();
        let h = d.getHours();
        const m = String(d.getMinutes()).padStart(2, "0");
        if (use24h) {
            timeShort = String(h).padStart(2, "0") + ":" + m;
        } else {
            const ampm = h >= 12 ? "PM" : "AM";
            h = h % 12;
            if (h === 0) h = 12;
            timeShort = h + ":" + m + " " + ampm;
        }
    }

    onUse24hChanged: refreshClock()

    Timer {
        interval: 1000
        running: widgetRoot.visible
        repeat: true
        triggeredOnStart: true
        onTriggered: widgetRoot.refreshClock()
    }

    Text {
        Layout.alignment: Qt.AlignHCenter
        text: widgetRoot.weekdayFull
        color: Theme.fgSurfaceVariant
        font.family: Theme.fontSans
        font.pixelSize: 12
        font.weight: Font.Medium
    }

    Item {
        Layout.alignment: Qt.AlignHCenter
        Layout.preferredWidth: 132
        Layout.preferredHeight: 132

        Canvas {
            anchors.fill: parent
            property color fillColor: Theme.primaryContainer
            Behavior on fillColor { ColorAnimation { duration: Motion.medium } }
            onFillColorChanged: requestPaint()
            onWidthChanged: requestPaint()
            onPaint: {
                const ctx = getContext("2d");
                ctx.clearRect(0, 0, width, height);
                const cx = width / 2;
                const cy = height / 2;
                const baseR = Math.min(width, height) * 0.43;
                const amp = baseR * 0.095;
                const lobes = 10;
                const steps = 180;
                ctx.beginPath();
                for (let i = 0; i <= steps; i++) {
                    const t = (i / steps) * Math.PI * 2;
                    const r = baseR + amp * Math.cos(lobes * t);
                    const x = cx + r * Math.cos(t);
                    const y = cy + r * Math.sin(t);
                    if (i === 0) ctx.moveTo(x, y);
                    else ctx.lineTo(x, y);
                }
                ctx.closePath();
                ctx.fillStyle = fillColor;
                ctx.fill();
            }
        }

        Column {
            anchors.centerIn: parent
            spacing: -2
            Text {
                anchors.horizontalCenter: parent.horizontalCenter
                text: widgetRoot.dayNumber
                color: Theme.fgPrimaryContainer
                font.family: Theme.fontSans
                font.pixelSize: 42
                font.weight: Font.Bold
            }
            Text {
                anchors.horizontalCenter: parent.horizontalCenter
                text: widgetRoot.timeShort
                color: Theme.alpha(Theme.fgPrimaryContainer, 0.85)
                font.family: Theme.fontSans
                font.pixelSize: 13
                font.weight: Font.Medium
            }
        }
    }

    Text {
        Layout.alignment: Qt.AlignHCenter
        text: widgetRoot.monthDay + "  ·  " + widgetRoot.openWindows + " open"
        color: Theme.fgSurface
        font.family: Theme.fontSans
        font.pixelSize: 12
        font.weight: Font.Medium
    }

    Item { Layout.fillHeight: true }

    RowLayout {
        Layout.alignment: Qt.AlignHCenter
        spacing: 10
        enabled: !widgetRoot.editMode

        Rectangle {
            Layout.preferredWidth: 38; Layout.preferredHeight: 38
            radius: darkMouse.pressed ? 12 : 19
            color: darkMouse.containsMouse ? Theme.primaryContainer : Theme.surfaceContainerHigh
            scale: darkMouse.pressed ? 0.9 : 1.0
            Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping } }
            Behavior on radius { NumberAnimation { duration: Motion.fast } }
            Text { anchors.centerIn: parent; text: Theme.darkMode ? "󰖨" : "󰖔"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 16 }
            MouseArea {
                id: darkMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: Core.dispatch("config.set", { darkMode: !Theme.darkMode })
            }
        }

        Rectangle {
            Layout.preferredWidth: 38; Layout.preferredHeight: 38
            radius: dockBtnMouse.pressed ? 12 : 19
            color: dockBtnMouse.containsMouse ? Theme.primaryContainer : Theme.surfaceContainerHigh
            scale: dockBtnMouse.pressed ? 0.9 : 1.0
            Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping } }
            Behavior on radius { NumberAnimation { duration: Motion.fast } }
            Text { anchors.centerIn: parent; text: "󰘔"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 16 }
            MouseArea {
                id: dockBtnMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    const cur = (Core.config && Core.config.dockMode) ? Core.config.dockMode : "popup";
                    const next = cur === "popup" ? "always" : (cur === "always" ? "off" : "popup");
                    Core.dispatch("dock.setMode", { mode: next });
                }
            }
        }

        Rectangle {
            visible: !Core.umbriel || Core.umbriel.supportsOverview !== false
            Layout.preferredWidth: 38; Layout.preferredHeight: 38
            radius: ovMouse.pressed ? 12 : 19
            color: ovMouse.containsMouse ? Theme.primaryContainer : Theme.surfaceContainerHigh
            scale: ovMouse.pressed ? 0.9 : 1.0
            Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping } }
            Behavior on radius { NumberAnimation { duration: Motion.fast } }
            Text { anchors.centerIn: parent; text: "󰕰"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 16 }
            MouseArea {
                id: ovMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: Core.dispatch("umbriel.toggleOverview")
            }
        }
    }
}
