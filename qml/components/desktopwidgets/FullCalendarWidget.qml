import QtQuick
import QtQuick.Layouts
import "../../theme"

ColumnLayout {
    id: calWCol
    property bool editMode: false
    anchors.fill: parent
    anchors.margins: 14
    spacing: 6
    enabled: !calWCol.editMode

    property int currentYear: new Date().getFullYear()
    property int currentMonth: new Date().getMonth()
    property int currentDay: new Date().getDate()
    property int viewYear: currentYear
    property int viewMonth: currentMonth
    property int slideDir: 1
    readonly property bool isCurrentMonth: viewYear === currentYear && viewMonth === currentMonth

    function dateKey(y, m, d) {
        return y + "-" + String(m + 1).padStart(2, "0") + "-" + String(d).padStart(2, "0");
    }

    function eventsForDate(y, m, d) {
        const list = (Core.calendar && Core.calendar.events) ? Core.calendar.events : [];
        const key = dateKey(y, m, d);
        const out = [];
        for (let i = 0; i < list.length; i++) {
            if (list[i].date === key) out.push(list[i]);
        }
        return out;
    }

    function refreshToday() {
        const n = new Date();
        currentYear = n.getFullYear();
        currentMonth = n.getMonth();
        currentDay = n.getDate();
    }

    Timer {
        interval: 60000
        running: calWCol.visible
        repeat: true
        onTriggered: calWCol.refreshToday()
    }

    readonly property var cells: {
        const first = new Date(viewYear, viewMonth, 1);
        const startDay = first.getDay();
        const daysInMonth = new Date(viewYear, viewMonth + 1, 0).getDate();
        const prevDays = new Date(viewYear, viewMonth, 0).getDate();
        const out = [];
        for (let i = startDay - 1; i >= 0; i--) {
            out.push({ day: prevDays - i, inMonth: false, isToday: false, col: out.length % 7 });
        }
        for (let d = 1; d <= daysInMonth; d++) {
            out.push({ day: d, inMonth: true, isToday: isCurrentMonth && d === currentDay, col: out.length % 7 });
        }
        while (out.length % 7 !== 0) {
            out.push({ day: out.length - (startDay + daysInMonth) + 1, inMonth: false, isToday: false, col: out.length % 7 });
        }
        return out;
    }

    function stepMonth(delta) {
        slideDir = delta >= 0 ? 1 : -1;
        let m = viewMonth + delta;
        let y = viewYear;
        if (m < 0) { m = 11; y -= 1; }
        else if (m > 11) { m = 0; y += 1; }
        viewYear = y;
        viewMonth = m;
        calWSlideAnim.restart();
    }

    function jumpToday() {
        refreshToday();
        const curVal = viewYear * 12 + viewMonth;
        const nowVal = currentYear * 12 + currentMonth;
        slideDir = nowVal >= curVal ? 1 : -1;
        viewYear = currentYear;
        viewMonth = currentMonth;
        calWSlideAnim.restart();
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: 4
        Text {
            Layout.fillWidth: true
            text: Qt.formatDate(new Date(calWCol.viewYear, calWCol.viewMonth, 1), "MMMM yyyy")
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 12
            font.weight: Font.DemiBold
        }
        Rectangle {
            readonly property bool shown: !calWCol.isCurrentMonth
            visible: opacity > 0.01
            opacity: shown ? 1.0 : 0.0
            Layout.preferredHeight: 20; Layout.preferredWidth: cwTodTxt.implicitWidth + 12; radius: 10
            color: cwTodM.containsMouse ? Theme.primary : Theme.primaryContainer
            scale: shown ? (cwTodM.pressed ? 0.92 : 1.0) : 0.72
            Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutQuad } }
            Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping } }
            Behavior on color { ColorAnimation { duration: Motion.fast } }
            Text { id: cwTodTxt; anchors.centerIn: parent; text: "Today"; color: cwTodM.containsMouse ? Theme.fgPrimary : Theme.fgPrimaryContainer; font.family: Theme.fontSans; font.pixelSize: 9; font.weight: Font.DemiBold }
            MouseArea {
                id: cwTodM; anchors.fill: parent; enabled: parent.shown; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                onClicked: calWCol.jumpToday()
            }
        }
        Rectangle {
            Layout.preferredWidth: 22; Layout.preferredHeight: 22; radius: 11
            color: cwPrevM.containsMouse ? Theme.surfaceContainerHighest : Theme.alpha(Theme.surfaceContainerHighest, 0.0)
            scale: cwPrevM.pressed ? 0.88 : 1.0
            Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping } }
            Behavior on color { ColorAnimation { duration: Motion.fast } }
            Text { anchors.centerIn: parent; text: "󰅁"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 13 }
            MouseArea { id: cwPrevM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: calWCol.stepMonth(-1) }
        }
        Rectangle {
            Layout.preferredWidth: 22; Layout.preferredHeight: 22; radius: 11
            color: cwNextM.containsMouse ? Theme.surfaceContainerHighest : Theme.alpha(Theme.surfaceContainerHighest, 0.0)
            scale: cwNextM.pressed ? 0.88 : 1.0
            Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping } }
            Behavior on color { ColorAnimation { duration: Motion.fast } }
            Text { anchors.centerIn: parent; text: "󰅂"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 13 }
            MouseArea { id: cwNextM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: calWCol.stepMonth(1) }
        }
    }

    GridLayout {
        Layout.fillWidth: true
        columns: 7
        columnSpacing: 2
        uniformCellWidths: true
        Repeater {
            model: ["S", "M", "T", "W", "T", "F", "S"]
            delegate: Text {
                required property string modelData
                required property int index
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                Layout.minimumWidth: 0
                horizontalAlignment: Text.AlignHCenter
                text: modelData
                color: (index === 0 || index === 6) ? Theme.alpha(Theme.primary, 0.8) : Theme.fgSurfaceVariant
                font.family: Theme.fontSans; font.pixelSize: 9; font.weight: Font.DemiBold
            }
        }
    }

    Item {
        Layout.fillWidth: true
        Layout.fillHeight: true
        clip: true

        ParallelAnimation {
            id: calWSlideAnim
            NumberAnimation { target: calWGridSlide; property: "x"; from: calWCol.slideDir * 24; to: 0; duration: 200; easing.type: Easing.OutCubic }
            NumberAnimation { target: calWGrid; property: "opacity"; from: 0.15; to: 1.0; duration: 170; easing.type: Easing.OutQuad }
        }

        GridLayout {
            id: calWGrid
            anchors.fill: parent
            columns: 7
            columnSpacing: 2
            rowSpacing: 2
            uniformCellWidths: true
            transform: Translate { id: calWGridSlide; x: 0 }

            Repeater {
                model: calWCol.cells
                delegate: Item {
                    required property var modelData
                    readonly property var dayEvents: modelData.inMonth
                        ? calWCol.eventsForDate(calWCol.viewYear, calWCol.viewMonth, modelData.day)
                        : []
                    Layout.fillWidth: true
                    Layout.preferredWidth: 1
                    Layout.minimumWidth: 0
                    Layout.fillHeight: true

                    Rectangle {
                        anchors.centerIn: parent
                        width: 26; height: 26; radius: 13
                        color: modelData.isToday ? Theme.primary : "transparent"

                        Text {
                            anchors.centerIn: parent
                            anchors.verticalCenterOffset: dayEvents.length > 0 ? -1.5 : 0
                            text: modelData.day
                            color: modelData.isToday
                                ? Theme.fgPrimary
                                : (modelData.inMonth ? Theme.fgSurface : Theme.alpha(Theme.fgSurfaceVariant, 0.34))
                            font.family: Theme.fontSans; font.pixelSize: 10
                            font.weight: modelData.isToday ? Font.Bold : Font.Normal
                        }

                        Rectangle {
                            visible: dayEvents.length > 0
                            anchors.horizontalCenter: parent.horizontalCenter
                            anchors.bottom: parent.bottom
                            anchors.bottomMargin: 2
                            width: 3.5; height: 3.5; radius: 1.75
                            color: modelData.isToday ? Theme.fgPrimary : Theme.primary
                        }
                    }
                }
            }
        }
    }
}
