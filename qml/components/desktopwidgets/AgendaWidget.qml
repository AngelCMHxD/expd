import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "../../theme"

ColumnLayout {
    id: agendaCol
    required property var card
    anchors.fill: parent
    anchors.margins: 16
    spacing: 8

    readonly property bool calEnabled: !Core.config || Core.config.featureCalendar !== false
    readonly property var events: calEnabled ? card.todayEvents() : []
    readonly property string eventActionMode: String((Core.config && Core.config.calendarEventAction) || "button")
    property string expandedKey: ""

    function eventKey(ev, idx) {
        if (!ev) return String(idx);
        return String(ev.id || "") + "|" + String(ev.date || "") + "|" + String(ev.time || "") + "|" + String(ev.summary || "") + "|" + idx;
    }

    function timeLabel(ev) {
        if (!ev) return "";
        if (ev.all_day) return "All day";
        const t = String(ev.time || "");
        const et = String(ev.end_time || "");
        return (t && et) ? (t + " – " + et) : t;
    }

    function openEvent(ev) {
        Core.dispatch("calendar.openEvent", {
            url: (ev && ev.html_link) ? String(ev.html_link) : "",
            date: (ev && ev.date) ? String(ev.date) : ""
        });
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: 6
        Text { text: "󰃭"; color: Theme.primary; font.family: Theme.fontMono; font.pixelSize: 14 }
        Text { text: "Today"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 12; font.weight: Font.DemiBold }
    }

    Text {
        visible: agendaCol.events.length === 0
        text: Boolean(card.cal.connected) ? "No events scheduled" : "Connect Google Calendar"
        color: Theme.fgSurfaceVariant
        font.family: Theme.fontSans
        font.pixelSize: 11
    }

    Flickable {
        visible: agendaCol.events.length > 0
        Layout.fillWidth: true
        Layout.fillHeight: true
        contentWidth: width
        contentHeight: evCol.implicitHeight
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        ScrollBar.vertical: ScrollBar {
            policy: parent.contentHeight > parent.height + 1 ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff
            width: 3
        }

        ColumnLayout {
            id: evCol
            width: parent.width
            spacing: 6

            Repeater {
                model: agendaCol.events
                delegate: Rectangle {
                    id: wEvCard
                    required property var modelData
                    required property int index
                    readonly property string eKey: agendaCol.eventKey(modelData, index)
                    readonly property bool expanded: agendaCol.expandedKey === eKey
                    readonly property bool isLinkMode: agendaCol.eventActionMode === "link"
                    readonly property bool isButtonMode: agendaCol.eventActionMode === "button"
                    readonly property bool hasDetails: Boolean(modelData.location || modelData.description || modelData.meet_link || (modelData.end_time && !modelData.all_day))

                    Layout.fillWidth: true
                    Layout.preferredHeight: wEvBody.implicitHeight + 8
                    radius: 8
                    color: wEvHover.containsMouse ? Theme.alpha(Theme.fgSurface, 0.08) : "transparent"
                    enabled: !agendaCol.card.editMode

                    MouseArea {
                        id: wEvHover
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            if (wEvCard.isLinkMode) {
                                agendaCol.openEvent(wEvCard.modelData);
                            } else {
                                agendaCol.expandedKey = wEvCard.expanded ? "" : wEvCard.eKey;
                            }
                        }
                    }

                    ColumnLayout {
                        id: wEvBody
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.top: parent.top
                        anchors.margins: 4
                        spacing: 3

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 6
                            Rectangle { Layout.preferredWidth: 3; Layout.preferredHeight: 22; radius: 1.5; color: wEvCard.modelData.color || Theme.primary }
                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: 0
                                Text {
                                    Layout.fillWidth: true
                                    elide: Text.ElideRight
                                    text: String(wEvCard.modelData.summary || "")
                                    color: (wEvCard.isLinkMode && wEvHover.containsMouse) ? Theme.primary : Theme.fgSurface
                                    font.family: Theme.fontSans
                                    font.pixelSize: 11
                                    font.weight: Font.Medium
                                    font.underline: wEvCard.isLinkMode && wEvHover.containsMouse
                                }
                                Text {
                                    Layout.fillWidth: true
                                    elide: Text.ElideRight
                                    text: agendaCol.timeLabel(wEvCard.modelData) + (wEvCard.modelData.location ? (" · " + wEvCard.modelData.location) : "")
                                    color: Theme.fgSurfaceVariant
                                    font.family: Theme.fontSans
                                    font.pixelSize: 9
                                }
                            }
                            Rectangle {
                                visible: wEvCard.isButtonMode
                                Layout.preferredWidth: 20
                                Layout.preferredHeight: 20
                                radius: 10
                                color: wOpenM.containsMouse ? Theme.primaryContainer : "transparent"
                                Text { anchors.centerIn: parent; text: "󰏌"; color: wOpenM.containsMouse ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 10 }
                                MouseArea {
                                    id: wOpenM
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: agendaCol.openEvent(wEvCard.modelData)
                                }
                            }
                            Rectangle {
                                visible: wEvCard.isLinkMode && wEvCard.hasDetails
                                Layout.preferredWidth: 20
                                Layout.preferredHeight: 20
                                radius: 10
                                color: wExpM.containsMouse ? Theme.alpha(Theme.fgSurface, 0.12) : "transparent"
                                Text { anchors.centerIn: parent; text: wEvCard.expanded ? "󰅃" : "󰅀"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 11 }
                                MouseArea {
                                    id: wExpM
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: agendaCol.expandedKey = wEvCard.expanded ? "" : wEvCard.eKey
                                }
                            }
                        }

                        ColumnLayout {
                            visible: wEvCard.expanded
                            Layout.fillWidth: true
                            Layout.leftMargin: 9
                            spacing: 2

                            Text {
                                visible: Boolean(wEvCard.modelData.description)
                                Layout.fillWidth: true
                                text: String(wEvCard.modelData.description || "")
                                color: Theme.alpha(Theme.fgSurface, 0.8)
                                font.family: Theme.fontSans
                                font.pixelSize: 9
                                wrapMode: Text.Wrap
                                maximumLineCount: 3
                                elide: Text.ElideRight
                            }

                            Rectangle {
                                visible: Boolean(wEvCard.modelData.meet_link)
                                Layout.preferredHeight: 18
                                Layout.preferredWidth: wMeetTxt.implicitWidth + 12
                                radius: 9
                                color: wMeetM.containsMouse ? Theme.primary : Theme.primaryContainer
                                Text { id: wMeetTxt; anchors.centerIn: parent; text: "󰕧 Join"; color: wMeetM.containsMouse ? Theme.fgPrimary : Theme.fgPrimaryContainer; font.family: Theme.fontSans; font.pixelSize: 9; font.weight: Font.DemiBold }
                                MouseArea {
                                    id: wMeetM
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: Core.dispatch("calendar.openEvent", { url: String(wEvCard.modelData.meet_link), date: String(wEvCard.modelData.date || "") })
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
