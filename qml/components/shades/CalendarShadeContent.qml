import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "../../theme"

Item {
    id: root
    signal requestClose()
    property bool active: false
    readonly property real preferredHeight: calCol.implicitHeight + 32

    readonly property var nowDate: new Date()
    property int currentYear: nowDate.getFullYear()
    property int currentMonth: nowDate.getMonth()
    property int currentDay: nowDate.getDate()
    readonly property bool use24h: Boolean(Core.config && Core.config.use24hClock)
    property string clockText: ""

    function updateClock() {
        const d = new Date();
        clockText = d.toLocaleTimeString(Qt.locale("en_US"), use24h ? "HH:mm:ss" : "h:mm:ss AP");
    }

    onUse24hChanged: updateClock()
    Component.onCompleted: updateClock()

    Timer {
        interval: 1000
        running: root.active
        repeat: true
        onTriggered: root.updateClock()
    }

    property int viewYear: currentYear
    property int viewMonth: currentMonth
    property int selectedDay: -1
    property int slideDir: 1
    property int daySlideDir: 1

    property int agendaYear: viewYear
    property int agendaMonth: viewMonth
    property int agendaDay: effectiveDay

    readonly property bool isViewingCurrentMonth: viewYear === currentYear && viewMonth === currentMonth
    readonly property int effectiveDay: selectedDay > 0 ? selectedDay : (isViewingCurrentMonth ? currentDay : -1)

    readonly property var monthNames: ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"]
    readonly property var monthShort: ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]
    readonly property var dayNames: ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"]
    readonly property var dayShort: ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]

    readonly property string weekdayFull: dayNames[new Date(currentYear, currentMonth, currentDay).getDay()]
    readonly property string monthDay: monthNames[currentMonth] + " " + currentDay
    readonly property string monthLabel: monthNames[viewMonth] + " " + viewYear

    readonly property bool calFeatureEnabled: !Core.config || Core.config.featureCalendar !== false
    readonly property bool calConnected: calFeatureEnabled && Boolean(Core.calendar && Core.calendar.connected)
    readonly property bool calSyncing: calFeatureEnabled && Boolean(Core.calendar && Core.calendar.syncing)
    readonly property string eventActionMode: String((Core.config && Core.config.calendarEventAction) || "button")
    property string expandedEventKey: ""
    property bool evListHovered: false

    property bool composerOpen: false
    property bool composerAllDay: true

    readonly property string selectedDateKey: dateKey(viewYear, viewMonth, effectiveDay > 0 ? effectiveDay : 1)

    function eventKey(ev, idx) {
        if (!ev) return String(idx);
        return String(ev.id || "") + "|" + String(ev.date || "") + "|" + String(ev.time || "") + "|" + String(ev.summary || "") + "|" + idx;
    }

    function eventTimeLabel(ev) {
        if (!ev) return "";
        if (ev.all_day) return "All day";
        const t = String(ev.time || "");
        const et = String(ev.end_time || "");
        return (t && et) ? (t + " – " + et) : t;
    }

    function openGoogleEvent(ev) {
        Core.dispatch("calendar.openEvent", {
            url: (ev && ev.html_link) ? String(ev.html_link) : "",
            date: (ev && ev.date) ? String(ev.date) : root.selectedDateKey
        });
        root.requestClose();
    }

    function openMeetLink(ev) {
        if (!ev || !ev.meet_link) return;
        Core.dispatch("calendar.openEvent", {
            url: String(ev.meet_link),
            date: (ev && ev.date) ? String(ev.date) : root.selectedDateKey
        });
        root.requestClose();
    }

    function openComposer() {
        if (!calConnected) {
            Core.dispatch("calendar.openCreate", { date: selectedDateKey, allDay: true });
            return;
        }
        composerOpen = !composerOpen;
        if (composerOpen) {
            composerFocusTimer.restart();
        }
    }

    function submitNewEvent() {
        const title = evTitleInput.text.trim();
        if (!title) return;
        Core.dispatch("calendar.createEvent", {
            summary: title,
            date: selectedDateKey,
            allDay: composerAllDay,
            startTime: evStartInput.text.trim() || "09:00",
            endTime: evEndInput.text.trim() || "10:00",
            location: evLocInput.text.trim()
        });
        evTitleInput.text = "";
        evLocInput.text = "";
        composerOpen = false;
    }

    function openInGoogleCalendar() {
        Core.dispatch("calendar.openCreate", {
            summary: evTitleInput.text.trim(),
            date: selectedDateKey,
            allDay: composerAllDay,
            startTime: evStartInput.text.trim() || "09:00",
            endTime: evEndInput.text.trim() || "10:00",
            location: evLocInput.text.trim()
        });
        composerOpen = false;
    }

    Timer {
        id: composerFocusTimer
        interval: 40
        onTriggered: evTitleInput.forceActiveFocus()
    }

    function dateKey(y, m, d) {
        return y + "-" + String(m + 1).padStart(2, "0") + "-" + String(d).padStart(2, "0");
    }

    function eventsForDate(y, m, d) {
        if (!calFeatureEnabled) return [];
        const list = (Core.calendar && Core.calendar.events) ? Core.calendar.events : [];
        const key = dateKey(y, m, d);
        const out = [];
        for (let i = 0; i < list.length; i++) {
            if (list[i].date === key) out.push(list[i]);
        }
        return out;
    }

    readonly property var activeDayEvents: agendaDay > 0 ? eventsForDate(agendaYear, agendaMonth, agendaDay) : []
    readonly property string activeDayLabel: {
        if (agendaDay <= 0) return "";
        if (agendaYear === currentYear && agendaMonth === currentMonth && agendaDay === currentDay) return "Today";
        const dt = new Date(agendaYear, agendaMonth, agendaDay);
        return dayShort[dt.getDay()] + ", " + monthShort[agendaMonth] + " " + agendaDay;
    }

    readonly property var calendarCells: {
        const first = new Date(viewYear, viewMonth, 1);
        const startDay = first.getDay();
        const daysInMonth = new Date(viewYear, viewMonth + 1, 0).getDate();
        const prevDays = new Date(viewYear, viewMonth, 0).getDate();
        const isCur = (currentYear === viewYear && currentMonth === viewMonth);
        const cells = [];
        for (let i = startDay - 1; i >= 0; i--) {
            cells.push({ day: prevDays - i, inMonth: false, isToday: false, col: cells.length % 7 });
        }
        for (let d = 1; d <= daysInMonth; d++) {
            cells.push({ day: d, inMonth: true, isToday: isCur && d === currentDay, col: cells.length % 7 });
        }
        while (cells.length % 7 !== 0) {
            cells.push({ day: cells.length - (startDay + daysInMonth) + 1, inMonth: false, isToday: false, col: cells.length % 7 });
        }
        return cells;
    }

    onActiveChanged: {
        if (active) {
            updateClock();
            const d = new Date();
            currentYear = d.getFullYear();
            currentMonth = d.getMonth();
            currentDay = d.getDate();
            viewYear = currentYear;
            viewMonth = currentMonth;
            selectedDay = -1;
            agendaYear = viewYear;
            agendaMonth = viewMonth;
            agendaDay = effectiveDay;
            agendaCol.opacity = 1.0;
            agendaSlide.x = 0;
            if (calFeatureEnabled) Core.dispatch("calendar.refresh");
        } else {
            composerOpen = false;
            expandedEventKey = "";
        }
    }

    function stepMonth(delta) {
        slideDir = delta >= 0 ? 1 : -1;
        daySlideDir = slideDir;
        let m = viewMonth + delta;
        let y = viewYear;
        if (m < 0) { m = 11; y -= 1; }
        else if (m > 11) { m = 0; y += 1; }
        selectedDay = -1;
        expandedEventKey = "";
        viewYear = y;
        viewMonth = m;
        monthSlideAnim.restart();
        agendaSlideAnim.restart();
    }

    function jumpToToday() {
        const curVal = viewYear * 12 + viewMonth;
        const nowVal = currentYear * 12 + currentMonth;
        slideDir = nowVal >= curVal ? 1 : -1;
        daySlideDir = slideDir;
        selectedDay = -1;
        expandedEventKey = "";
        viewYear = currentYear;
        viewMonth = currentMonth;
        monthSlideAnim.restart();
        agendaSlideAnim.restart();
    }

    function selectDay(day) {
        const prev = effectiveDay;
        const next = (selectedDay === day) ? -1 : day;
        const target = next > 0 ? next : (isViewingCurrentMonth ? currentDay : -1);
        daySlideDir = (prev > 0 && target > 0 && target !== prev) ? (target > prev ? 1 : -1) : 1;
        selectedDay = next;
        expandedEventKey = "";
        agendaSlideAnim.restart();
    }

    WheelHandler {
        enabled: !(root.evListHovered && evListFlick.contentHeight > evListFlick.height + 1)
        onWheel: event => {
            if (event.angleDelta.y > 0) root.stepMonth(-1);
            else if (event.angleDelta.y < 0) root.stepMonth(1);
        }
    }

    ColumnLayout {
        id: calCol
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: 16
        spacing: 10

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            ColumnLayout {
                spacing: 1
                Text {
                    text: root.weekdayFull
                    color: Theme.primary
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                }
                Text {
                    text: root.monthDay
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 17
                    font.weight: Font.Bold
                }
            }

            Item { Layout.fillWidth: true }

            Rectangle {
                readonly property bool shown: !root.isViewingCurrentMonth
                visible: opacity > 0.01
                opacity: shown ? 1.0 : 0.0
                Layout.preferredHeight: 26
                Layout.preferredWidth: todayTxt.implicitWidth + 18
                radius: 13
                color: todayBtnM.containsMouse ? Theme.primary : Theme.primaryContainer
                scale: shown ? (todayBtnM.pressed ? 0.92 : 1.0) : 0.72
                Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutQuad } }
                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                Text {
                    id: todayTxt
                    anchors.centerIn: parent
                    text: "Today"
                    color: todayBtnM.containsMouse ? Theme.fgPrimary : Theme.fgPrimaryContainer
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                }

                MouseArea {
                    id: todayBtnM
                    anchors.fill: parent
                    enabled: parent.shown
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onEntered: Core.playSound("hover", 0)
                    onClicked: {
                        Core.playSound("tileClick", 0);
                        root.jumpToToday();
                    }
                }
            }

            Text {
                text: root.clockText
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 17
                font.weight: Font.Bold
                Layout.alignment: Qt.AlignVCenter
            }
        }

        RowLayout {
            Layout.fillWidth: true

            Text {
                text: root.monthLabel
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 13
                font.weight: Font.DemiBold
            }

            Item { Layout.fillWidth: true }

            Rectangle {
                Layout.preferredWidth: 28
                Layout.preferredHeight: 28
                radius: 14
                color: prevM.containsMouse ? Theme.surfaceContainerHighest : Theme.alpha(Theme.surfaceContainerHighest, 0.0)
                scale: prevM.pressed ? 0.88 : 1.0
                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                Text { anchors.centerIn: parent; text: "󰅁"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 15 }
                MouseArea { id: prevM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onEntered: Core.playSound("hover", 0); onClicked: { Core.playSound("tileClick", 0); root.stepMonth(-1); } }
            }

            Rectangle {
                Layout.preferredWidth: 28
                Layout.preferredHeight: 28
                radius: 14
                color: nextM.containsMouse ? Theme.surfaceContainerHighest : Theme.alpha(Theme.surfaceContainerHighest, 0.0)
                scale: nextM.pressed ? 0.88 : 1.0
                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                Text { anchors.centerIn: parent; text: "󰅂"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 15 }
                MouseArea { id: nextM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onEntered: Core.playSound("hover", 0); onClicked: { Core.playSound("tileClick", 0); root.stepMonth(1); } }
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
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                    font.weight: Font.DemiBold
                }
            }
        }

        Item {
            id: gridHost
            Layout.fillWidth: true
            Layout.preferredHeight: dayGrid.implicitHeight
            clip: true

            ParallelAnimation {
                id: monthSlideAnim
                NumberAnimation { target: gridSlide; property: "x"; from: root.slideDir * 28; to: 0; duration: 210; easing.type: Easing.OutCubic }
                NumberAnimation { target: dayGrid; property: "opacity"; from: 0.0; to: 1.0; duration: 180; easing.type: Easing.OutQuad }
            }

            // Gliding selection pill
            Rectangle {
                id: selectionPill
                z: 0
                readonly property int targetDay: root.effectiveDay
                readonly property int targetIdx: {
                    if (targetDay <= 0) return -1;
                    const cells = root.calendarCells;
                    for (let i = 0; i < cells.length; i++) {
                        if (cells[i].inMonth && cells[i].day === targetDay) return i;
                    }
                    return -1;
                }
                readonly property var targetCell: targetIdx >= 0 ? dayRepeater.itemAt(targetIdx) : null
                readonly property bool isTodayTarget: targetIdx >= 0 && root.calendarCells[targetIdx].isToday

                visible: targetCell !== null && root.selectedDay > 0 && !isTodayTarget
                width: 32
                height: 32
                radius: 11
                color: Theme.primaryContainer
                opacity: visible ? 1.0 : 0.0
                x: targetCell ? (targetCell.x + (targetCell.width - width) / 2) : 0
                y: targetCell ? (targetCell.y + (targetCell.height - height) / 2) : 0

                Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.3 } }
                Behavior on y { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.3 } }
                Behavior on opacity { NumberAnimation { duration: Motion.fast } }
            }

            GridLayout {
                id: dayGrid
                z: 1
                anchors.left: parent.left
                anchors.right: parent.right
                columns: 7
                columnSpacing: 2
                rowSpacing: 3
                uniformCellWidths: true
                transform: Translate { id: gridSlide; x: 0 }

                Repeater {
                    id: dayRepeater
                    model: root.calendarCells

                    delegate: Item {
                        id: dayCell
                        required property var modelData
                        readonly property bool isSelected: modelData.inMonth && root.selectedDay === modelData.day && !modelData.isToday
                        readonly property var dayEvents: modelData.inMonth
                            ? root.eventsForDate(root.viewYear, root.viewMonth, modelData.day)
                            : []
                        Layout.fillWidth: true
                        Layout.preferredWidth: 1
                        Layout.minimumWidth: 0
                        Layout.preferredHeight: 34

                        Rectangle {
                            anchors.centerIn: parent
                            width: 32
                            height: 32
                            radius: 16
                            color: modelData.isToday
                                ? Theme.primary
                                : (dayM.containsMouse && !dayCell.isSelected ? Theme.surfaceContainerHighest : Theme.alpha(Theme.surfaceContainerHighest, 0.0))
                            scale: dayM.pressed ? 0.88 : (dayM.containsMouse ? 1.08 : 1.0)
                            Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                            Behavior on color { ColorAnimation { duration: Motion.fast } }

                            Text {
                                anchors.centerIn: parent
                                anchors.verticalCenterOffset: dayCell.dayEvents.length > 0 ? -2 : 0
                                text: modelData.day
                                color: modelData.isToday
                                    ? Theme.fgPrimary
                                    : (dayCell.isSelected
                                        ? Theme.fgPrimaryContainer
                                        : (modelData.inMonth
                                            ? ((modelData.col === 0 || modelData.col === 6) ? Theme.alpha(Theme.fgSurface, 0.82) : Theme.fgSurface)
                                            : Theme.alpha(Theme.fgSurfaceVariant, 0.34)))
                                font.family: Theme.fontSans
                                font.pixelSize: 11
                                font.weight: (modelData.isToday || dayCell.isSelected) ? Font.Bold : Font.Normal
                                Behavior on color { ColorAnimation { duration: Motion.fast } }
                            }

                            Row {
                                visible: dayCell.dayEvents.length > 0
                                anchors.horizontalCenter: parent.horizontalCenter
                                anchors.bottom: parent.bottom
                                anchors.bottomMargin: 3
                                spacing: 2

                                Repeater {
                                    model: Math.min(3, dayCell.dayEvents.length)
                                    delegate: Rectangle {
                                        required property int index
                                        width: 4
                                        height: 4
                                        radius: 2
                                        color: modelData.isToday ? Theme.fgPrimary : (dayCell.dayEvents[index].color || Theme.primary)
                                    }
                                }
                            }

                            MouseArea {
                                id: dayM
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onEntered: Core.playSound("hover", 0)
                                onClicked: {
                                    Core.playSound("tileClick", 0);
                                    if (modelData.inMonth) root.selectDay(modelData.day);
                                    else root.stepMonth(modelData.day > 15 ? -1 : 1);
                                }
                            }
                        }
                    }
                }
            }
        }

        // Google Calendar Agenda
        Rectangle {
            visible: root.calConnected
            Layout.fillWidth: true
            Layout.preferredHeight: 1
            Layout.topMargin: 2
            color: Theme.glassBorder
        }

        RowLayout {
            visible: root.calConnected
            Layout.fillWidth: true
            spacing: 6

            Item {
                Layout.fillWidth: true
                Layout.preferredHeight: agendaDateTxt.implicitHeight
                clip: true

                Text {
                    id: agendaDateTxt
                    width: parent.width
                    text: root.activeDayLabel ? (root.activeDayLabel + " · Agenda") : "Agenda"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                    elide: Text.ElideRight
                    opacity: agendaCol.opacity
                    transform: Translate { x: agendaSlide.x }
                }
            }

            Rectangle {
                Layout.preferredWidth: 24
                Layout.preferredHeight: 24
                radius: 12
                color: root.composerOpen
                    ? Theme.primaryContainer
                    : (addEvM.containsMouse ? Theme.surfaceContainerHighest : "transparent")
                scale: addEvM.pressed ? 0.88 : 1.0
                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                Text {
                    anchors.centerIn: parent
                    text: root.composerOpen ? "󰅖" : "󰐕"
                    color: root.composerOpen ? Theme.fgPrimaryContainer : Theme.primary
                    font.family: Theme.fontMono
                    font.pixelSize: 13
                }
                MouseArea {
                    id: addEvM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onEntered: Core.playSound("hover", 0)
                    onClicked: {
                        Core.playSound("tileClick", 0);
                        root.openComposer();
                    }
                }
            }

            Rectangle {
                Layout.preferredWidth: 24
                Layout.preferredHeight: 24
                radius: 12
                color: syncM.containsMouse ? Theme.surfaceContainerHighest : "transparent"
                Text {
                    anchors.centerIn: parent
                    text: "󰑐"
                    color: root.calSyncing ? Theme.primary : Theme.fgSurfaceVariant
                    font.family: Theme.fontMono
                    font.pixelSize: 13
                }
                MouseArea {
                    id: syncM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onEntered: Core.playSound("hover", 0)
                    onClicked: {
                        Core.playSound("tileClick", 0);
                        Core.dispatch("calendar.refresh");
                    }
                }
            }
        }

        // Inline Quick-Add Event Composer (creates directly in Google Calendar via GOA)
        Rectangle {
            visible: root.calConnected && root.composerOpen
            Layout.fillWidth: true
            Layout.preferredHeight: composerCol.implicitHeight + 20
            radius: 16
            color: Theme.surfaceContainerHigh
            border.width: 1
            border.color: Theme.alpha(Theme.primary, 0.35)

            ColumnLayout {
                id: composerCol
                anchors.fill: parent
                anchors.margins: 10
                spacing: 8

                // Title input
                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 32
                    radius: 10
                    color: Theme.surfaceContainerHighest
                    border.width: evTitleInput.activeFocus ? 1.5 : 0
                    border.color: Theme.primary

                    TextInput {
                        id: evTitleInput
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 10
                        verticalAlignment: TextInput.AlignVCenter
                        color: Theme.fgSurface
                        selectionColor: Theme.primaryContainer
                        selectedTextColor: Theme.fgPrimaryContainer
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                        clip: true
                        Keys.onReturnPressed: root.submitNewEvent()
                        Keys.onEnterPressed: root.submitNewEvent()
                        Keys.onEscapePressed: root.composerOpen = false

                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            visible: evTitleInput.text.length === 0
                            text: "New event title..."
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 12
                        }
                    }
                }

                // All-day toggle + optional HH:MM range
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6

                    Rectangle {
                        Layout.preferredHeight: 26
                        Layout.preferredWidth: allDayTxt.implicitWidth + 16
                        radius: 13
                        color: root.composerAllDay ? Theme.primaryContainer : Theme.surfaceContainerHighest
                        Behavior on color { ColorAnimation { duration: Motion.fast } }

                        Text {
                            id: allDayTxt
                            anchors.centerIn: parent
                            text: root.composerAllDay ? "All day" : "Timed"
                            color: root.composerAllDay ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                            font.weight: Font.DemiBold
                        }

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                root.composerAllDay = !root.composerAllDay;
                                Core.playSound("toggleSwitch", root.composerAllDay ? 1.0 : 0.0);
                            }
                        }
                    }

                    Rectangle {
                        visible: !root.composerAllDay
                        Layout.preferredWidth: 58
                        Layout.preferredHeight: 26
                        radius: 8
                        color: Theme.surfaceContainerHighest
                        border.width: evStartInput.activeFocus ? 1 : 0
                        border.color: Theme.primary

                        TextInput {
                            id: evStartInput
                            anchors.fill: parent
                            horizontalAlignment: TextInput.AlignHCenter
                            verticalAlignment: TextInput.AlignVCenter
                            text: "09:00"
                            maximumLength: 5
                            color: Theme.fgSurface
                            font.family: Theme.fontMono
                            font.pixelSize: 11
                            Keys.onReturnPressed: root.submitNewEvent()
                            Keys.onEscapePressed: root.composerOpen = false
                        }
                    }

                    Text {
                        visible: !root.composerAllDay
                        text: "–"
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                    }

                    Rectangle {
                        visible: !root.composerAllDay
                        Layout.preferredWidth: 58
                        Layout.preferredHeight: 26
                        radius: 8
                        color: Theme.surfaceContainerHighest
                        border.width: evEndInput.activeFocus ? 1 : 0
                        border.color: Theme.primary

                        TextInput {
                            id: evEndInput
                            anchors.fill: parent
                            horizontalAlignment: TextInput.AlignHCenter
                            verticalAlignment: TextInput.AlignVCenter
                            text: "10:00"
                            maximumLength: 5
                            color: Theme.fgSurface
                            font.family: Theme.fontMono
                            font.pixelSize: 11
                            Keys.onReturnPressed: root.submitNewEvent()
                            Keys.onEscapePressed: root.composerOpen = false
                        }
                    }

                    Item { Layout.fillWidth: true }
                }

                // Optional location input
                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 28
                    radius: 9
                    color: Theme.surfaceContainerHighest
                    border.width: evLocInput.activeFocus ? 1 : 0
                    border.color: Theme.primary

                    TextInput {
                        id: evLocInput
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 10
                        verticalAlignment: TextInput.AlignVCenter
                        color: Theme.fgSurface
                        selectionColor: Theme.primaryContainer
                        selectedTextColor: Theme.fgPrimaryContainer
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        clip: true
                        Keys.onReturnPressed: root.submitNewEvent()
                        Keys.onEnterPressed: root.submitNewEvent()
                        Keys.onEscapePressed: root.composerOpen = false

                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            visible: evLocInput.text.length === 0
                            text: "Location (optional)..."
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                        }
                    }
                }

                // Actions: Open in Google Calendar + Save directly
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6

                    Rectangle {
                        Layout.preferredHeight: 26
                        Layout.preferredWidth: gcalRow.implicitWidth + 14
                        radius: 13
                        color: gcalM.containsMouse ? Theme.surfaceContainerHighest : "transparent"

                        RowLayout {
                            id: gcalRow
                            anchors.centerIn: parent
                            spacing: 4
                            Text {
                                text: "Google"
                                color: Theme.fgSurfaceVariant
                                font.family: Theme.fontSans
                                font.pixelSize: 10
                                font.weight: Font.Medium
                            }
                            Text {
                                text: "󰏌"
                                color: Theme.fgSurfaceVariant
                                font.family: Theme.fontMono
                                font.pixelSize: 11
                            }
                        }

                        MouseArea {
                            id: gcalM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onEntered: Core.playSound("hover", 0)
                            onClicked: {
                                Core.playSound("tileClick", 0);
                                root.openInGoogleCalendar();
                            }
                        }
                    }

                    Item { Layout.fillWidth: true }

                    Rectangle {
                        readonly property bool canSave: evTitleInput.text.trim().length > 0
                        Layout.preferredHeight: 28
                        Layout.preferredWidth: saveEvTxt.implicitWidth + 22
                        radius: 14
                        color: canSave ? Theme.primary : Theme.surfaceContainerHighest
                        opacity: canSave ? 1.0 : 0.55
                        scale: saveEvM.pressed ? 0.94 : 1.0
                        Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                        Behavior on color { ColorAnimation { duration: Motion.fast } }

                        Text {
                            id: saveEvTxt
                            anchors.centerIn: parent
                            text: "Add event"
                            color: parent.canSave ? Theme.fgPrimary : Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                            font.weight: Font.DemiBold
                        }

                        MouseArea {
                            id: saveEvM
                            anchors.fill: parent
                            enabled: parent.canSave
                            cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                            onClicked: root.submitNewEvent()
                        }
                    }
                }
            }
        }

        Item {
            visible: root.calConnected
            Layout.fillWidth: true
            Layout.preferredHeight: agendaCol.implicitHeight
            clip: true

            SequentialAnimation {
                id: agendaSlideAnim
                ParallelAnimation {
                    NumberAnimation { target: agendaSlide; property: "x"; to: -root.daySlideDir * 24; duration: 110; easing.type: Easing.InCubic }
                    NumberAnimation { target: agendaCol; property: "opacity"; to: 0.0; duration: 100; easing.type: Easing.InQuad }
                }
                ScriptAction {
                    script: {
                        root.agendaYear = root.viewYear;
                        root.agendaMonth = root.viewMonth;
                        root.agendaDay = root.effectiveDay;
                        agendaSlide.x = root.daySlideDir * 24;
                    }
                }
                ParallelAnimation {
                    NumberAnimation { target: agendaSlide; property: "x"; to: 0; duration: 170; easing.type: Easing.OutCubic }
                    NumberAnimation { target: agendaCol; property: "opacity"; to: 1.0; duration: 160; easing.type: Easing.OutQuad }
                }
            }

            ColumnLayout {
                id: agendaCol
                anchors.left: parent.left
                anchors.right: parent.right
                spacing: 8
                transform: Translate { id: agendaSlide; x: 0 }

                Text {
                    visible: root.activeDayEvents.length === 0
                    Layout.fillWidth: true
                    text: "No events scheduled"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }

                Flickable {
                    id: evListFlick
                    visible: root.activeDayEvents.length > 0
                    Layout.fillWidth: true
                    Layout.preferredHeight: Math.min(260, evListCol.implicitHeight)
                    contentWidth: width
                    contentHeight: evListCol.implicitHeight
                    clip: true
                    boundsBehavior: Flickable.StopAtBounds
                    readonly property bool needsScroll: contentHeight > height + 1

                    HoverHandler {
                        onHoveredChanged: root.evListHovered = hovered
                    }

                    ScrollBar.vertical: ScrollBar {
                        policy: evListFlick.needsScroll ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff
                        width: 4
                    }

                    ColumnLayout {
                        id: evListCol
                        width: evListFlick.width - (evListFlick.needsScroll ? 6 : 0)
                        spacing: 5

                        Repeater {
                            model: root.activeDayEvents
                            delegate: Rectangle {
                                id: evCard
                                required property var modelData
                                required property int index
                                readonly property string eKey: root.eventKey(modelData, index)
                                readonly property bool expanded: root.expandedEventKey === eKey
                                readonly property bool isLinkMode: root.eventActionMode === "link"
                                readonly property bool isButtonMode: root.eventActionMode === "button"
                                readonly property bool hasDetails: Boolean(
                                    (modelData.end_time && !modelData.all_day)
                                    || modelData.calendar
                                    || modelData.location
                                    || modelData.description
                                    || modelData.meet_link
                                )
                                readonly property string timeText: root.eventTimeLabel(modelData)

                                Layout.fillWidth: true
                                Layout.preferredHeight: evBody.implicitHeight + 14
                                radius: 12
                                color: evCardHover.containsMouse
                                    ? Theme.surfaceContainerHighest
                                    : Theme.surfaceContainerHigh
                                border.width: expanded ? 1 : 0
                                border.color: Theme.alpha(Theme.primary, 0.35)
                                clip: true
                                Behavior on color { ColorAnimation { duration: Motion.fast } }
                                Behavior on Layout.preferredHeight { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }

                                MouseArea {
                                    id: evCardHover
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        Core.playSound("tileClick", 0);
                                        if (evCard.isLinkMode) {
                                            root.openGoogleEvent(evCard.modelData);
                                        } else {
                                            root.expandedEventKey = evCard.expanded ? "" : evCard.eKey;
                                        }
                                    }
                                }

                                ColumnLayout {
                                    id: evBody
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.top: parent.top
                                    anchors.margins: 8
                                    spacing: 6

                                    RowLayout {
                                        Layout.fillWidth: true
                                        spacing: 8

                                        Rectangle {
                                            Layout.preferredWidth: 3
                                            Layout.fillHeight: true
                                            Layout.minimumHeight: 26
                                            radius: 2
                                            color: evCard.modelData.color || Theme.primary
                                        }

                                        ColumnLayout {
                                            Layout.fillWidth: true
                                            spacing: 1

                                            Text {
                                                Layout.fillWidth: true
                                                elide: Text.ElideRight
                                                text: evCard.modelData.summary || ""
                                                color: (evCard.isLinkMode && evCardHover.containsMouse) ? Theme.primary : Theme.fgSurface
                                                font.family: Theme.fontSans
                                                font.pixelSize: 11
                                                font.weight: Font.DemiBold
                                                font.underline: evCard.isLinkMode && evCardHover.containsMouse
                                            }

                                            Text {
                                                Layout.fillWidth: true
                                                elide: Text.ElideRight
                                                text: evCard.timeText + (evCard.modelData.location ? (" · " + evCard.modelData.location) : "")
                                                color: Theme.fgSurfaceVariant
                                                font.family: Theme.fontSans
                                                font.pixelSize: 10
                                            }
                                        }

                                        // In button mode: open in Google Calendar icon button
                                        Rectangle {
                                            visible: evCard.isButtonMode
                                            Layout.preferredWidth: 24
                                            Layout.preferredHeight: 24
                                            radius: 12
                                            color: openBtnM.containsMouse ? Theme.primaryContainer : "transparent"
                                            Behavior on color { ColorAnimation { duration: Motion.fast } }

                                            Text {
                                                anchors.centerIn: parent
                                                text: "󰏌"
                                                color: openBtnM.containsMouse ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                                                font.family: Theme.fontMono
                                                font.pixelSize: 12
                                            }

                                            MouseArea {
                                                id: openBtnM
                                                anchors.fill: parent
                                                hoverEnabled: true
                                                cursorShape: Qt.PointingHandCursor
                                                onClicked: {
                                                    Core.playSound("tileClick", 0);
                                                    root.openGoogleEvent(evCard.modelData);
                                                }
                                            }
                                        }

                                        // In link mode: expand inline details chevron button
                                        Rectangle {
                                            visible: evCard.isLinkMode && evCard.hasDetails
                                            Layout.preferredWidth: 24
                                            Layout.preferredHeight: 24
                                            radius: 12
                                            color: expBtnM.containsMouse ? Theme.alpha(Theme.fgSurface, 0.12) : "transparent"

                                            Text {
                                                anchors.centerIn: parent
                                                text: evCard.expanded ? "󰅃" : "󰅀"
                                                color: Theme.fgSurfaceVariant
                                                font.family: Theme.fontMono
                                                font.pixelSize: 13
                                            }

                                            MouseArea {
                                                id: expBtnM
                                                anchors.fill: parent
                                                hoverEnabled: true
                                                cursorShape: Qt.PointingHandCursor
                                                onClicked: {
                                                    Core.playSound("tileClick", 0);
                                                    root.expandedEventKey = evCard.expanded ? "" : evCard.eKey;
                                                }
                                            }
                                        }
                                    }

                                    // Expanded inline details
                                    ColumnLayout {
                                        visible: evCard.expanded
                                        Layout.fillWidth: true
                                        Layout.leftMargin: 11
                                        spacing: 5

                                        Rectangle {
                                            Layout.fillWidth: true
                                            Layout.preferredHeight: 1
                                            color: Theme.alpha(Theme.outlineVariant, 0.28)
                                        }

                                        RowLayout {
                                            visible: evCard.timeText.length > 0 || Boolean(evCard.modelData.calendar)
                                            Layout.fillWidth: true
                                            spacing: 6

                                            Text {
                                                visible: evCard.timeText.length > 0
                                                text: evCard.timeText
                                                color: Theme.fgSurface
                                                font.family: Theme.fontMono
                                                font.pixelSize: 9
                                                font.weight: Font.Medium
                                            }

                                            Item { Layout.fillWidth: true }

                                            Rectangle {
                                                visible: Boolean(evCard.modelData.calendar)
                                                Layout.preferredHeight: 16
                                                Layout.preferredWidth: Math.min(130, calBadgeRow.implicitWidth + 10)
                                                radius: 8
                                                color: Theme.alpha(evCard.modelData.color || Theme.primary, 0.16)

                                                RowLayout {
                                                    id: calBadgeRow
                                                    anchors.centerIn: parent
                                                    spacing: 4
                                                    Rectangle {
                                                        width: 5; height: 5; radius: 2.5
                                                        color: evCard.modelData.color || Theme.primary
                                                    }
                                                    Text {
                                                        text: String(evCard.modelData.calendar || "")
                                                        color: Theme.fgSurface
                                                        font.family: Theme.fontSans
                                                        font.pixelSize: 9
                                                        elide: Text.ElideRight
                                                        Layout.maximumWidth: 108
                                                    }
                                                }
                                            }
                                        }

                                        RowLayout {
                                            visible: Boolean(evCard.modelData.location)
                                            Layout.fillWidth: true
                                            spacing: 5
                                            Text {
                                                text: "󰍎"
                                                color: Theme.fgSurfaceVariant
                                                font.family: Theme.fontMono
                                                font.pixelSize: 10
                                            }
                                            Text {
                                                Layout.fillWidth: true
                                                text: String(evCard.modelData.location || "")
                                                color: Theme.fgSurfaceVariant
                                                font.family: Theme.fontSans
                                                font.pixelSize: 10
                                                wrapMode: Text.Wrap
                                                maximumLineCount: 2
                                                elide: Text.ElideRight
                                            }
                                        }

                                        Text {
                                            visible: Boolean(evCard.modelData.description)
                                            Layout.fillWidth: true
                                            text: String(evCard.modelData.description || "")
                                            color: Theme.alpha(Theme.fgSurface, 0.85)
                                            font.family: Theme.fontSans
                                            font.pixelSize: 10
                                            wrapMode: Text.Wrap
                                            maximumLineCount: 6
                                            elide: Text.ElideRight
                                        }

                                        RowLayout {
                                            visible: Boolean(evCard.modelData.meet_link) || (evCard.isButtonMode && Boolean(evCard.modelData.html_link))
                                            Layout.fillWidth: true
                                            spacing: 6

                                            Rectangle {
                                                visible: Boolean(evCard.modelData.meet_link)
                                                Layout.preferredHeight: 22
                                                Layout.preferredWidth: meetRow.implicitWidth + 14
                                                radius: 11
                                                color: meetM.containsMouse ? Theme.primary : Theme.primaryContainer
                                                Behavior on color { ColorAnimation { duration: Motion.fast } }

                                                RowLayout {
                                                    id: meetRow
                                                    anchors.centerIn: parent
                                                    spacing: 4
                                                    Text { text: "󰕧"; color: meetM.containsMouse ? Theme.fgPrimary : Theme.fgPrimaryContainer; font.family: Theme.fontMono; font.pixelSize: 11 }
                                                    Text { text: "Join meeting"; color: meetM.containsMouse ? Theme.fgPrimary : Theme.fgPrimaryContainer; font.family: Theme.fontSans; font.pixelSize: 10; font.weight: Font.DemiBold }
                                                }
                                                MouseArea {
                                                    id: meetM
                                                    anchors.fill: parent
                                                    hoverEnabled: true
                                                    cursorShape: Qt.PointingHandCursor
                                                    onClicked: {
                                                        Core.playSound("tileClick", 0);
                                                        root.openMeetLink(evCard.modelData);
                                                    }
                                                }
                                            }

                                            Item { Layout.fillWidth: true }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
