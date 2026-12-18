import QtQuick
import QtQuick.Layouts
import Quickshell.Widgets
import "../../theme"
import "../../services"

ColumnLayout {
    id: expandedGroupCol
    required property var slot
    opacity: (expandedGroupCol.slot.isGroup && expandedGroupCol.slot.expanded) ? 1.0 : 0.0
    visible: expandedGroupCol.slot.isGroup && opacity > 0.01
    anchors.left: parent.left
    anchors.right: parent.right
    anchors.top: parent.top
    spacing: 0

    Behavior on opacity { NumberAnimation { duration: 170; easing.type: Easing.OutQuad } }

    // Group header row (full 36x36 app icon + `App · Time` + `[ × ]` + `[ N ⌃ ]` pill)
    Item {
        Layout.fillWidth: true
        Layout.preferredHeight: 56

        MouseArea {
            id: expHdrHover
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            onClicked: mouse => {
                if (mouse.button === Qt.RightButton) expandedGroupCol.slot.requestDismissGroup();
                else expandedGroupCol.slot.expanded = false;
            }
        }

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 14
            anchors.rightMargin: 12
            spacing: 12

            // App icon stays full 36x36 in top-left corner
            ClippingRectangle {
                Layout.preferredWidth: 36
                Layout.preferredHeight: 36
                radius: 18
                color: Theme.primaryContainer

                Image {
                    id: expAppImg
                    anchors.fill: parent
                    anchors.margins: 4
                    visible: expandedGroupCol.slot.appIcon.length > 0 && status === Image.Ready
                    source: expandedGroupCol.slot.appIcon
                    fillMode: Image.PreserveAspectFit
                    sourceSize.width: 72
                    sourceSize.height: 72
                    smooth: true
                    mipmap: true
                }

                Text {
                    anchors.centerIn: parent
                    visible: !expAppImg.visible
                    text: "󰂚"
                    color: Theme.fgPrimaryContainer
                    font.family: Theme.fontMono
                    font.pixelSize: 16
                }
            }

            Text {
                Layout.fillWidth: true
                Layout.minimumWidth: 0
                elide: Text.ElideRight
                text: expandedGroupCol.slot.appName + "  ·  " + expandedGroupCol.slot.latestTime
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.Medium
            }

            // Hover dismiss × for entire group (steady slot, zero reflow)
            Rectangle {
                Layout.preferredWidth: 22
                Layout.preferredHeight: 22
                radius: 11
                readonly property bool shown: expHdrHover.containsMouse || expCloseM.containsMouse || expPillM.containsMouse
                opacity: shown ? 1.0 : 0.0
                color: expCloseM.containsMouse ? Theme.primaryContainer : Theme.alpha(Theme.fgSurface, 0.10)
                Behavior on opacity { NumberAnimation { duration: 120 } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                Text {
                    anchors.centerIn: parent
                    text: "󰅖"
                    color: expCloseM.containsMouse ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                    font.family: Theme.fontMono
                    font.pixelSize: 11
                }

                MouseArea {
                    id: expCloseM
                    anchors.fill: parent
                    hoverEnabled: true
                    enabled: parent.shown
                    cursorShape: Qt.PointingHandCursor
                    onClicked: expandedGroupCol.slot.requestDismissGroup()
                }
            }

            // Android `[ N ⌃ ]` collapse pill
            Rectangle {
                Layout.preferredHeight: 22
                Layout.preferredWidth: expPillRow.implicitWidth + 12
                radius: 11
                color: expPillM.containsMouse
                    ? Theme.primaryContainer
                    : Theme.alpha(Theme.fgSurface, 0.12)
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                Row {
                    id: expPillRow
                    anchors.centerIn: parent
                    spacing: 3

                    Text {
                        text: expandedGroupCol.slot.itemCount
                        color: expPillM.containsMouse ? Theme.fgPrimaryContainer : Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 10
                        font.weight: Font.DemiBold
                    }
                    Text {
                        text: "󰅃"
                        color: expPillM.containsMouse ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                        font.family: Theme.fontMono
                        font.pixelSize: 11
                    }
                }

                MouseArea {
                    id: expPillM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: expandedGroupCol.slot.expanded = false
                }
            }
        }
    }

    // Seamless Android hairline-divided child notification rows
    Repeater {
        model: (expandedGroupCol.slot.isGroup && expandedGroupCol.visible) ? expandedGroupCol.slot.items : []

        delegate: Item {
            id: childSlot
            required property var modelData
            property bool childExpanded: false
            property bool childRemoving: false

            readonly property real naturalH: childInner.implicitHeight + 22 + 1
            Layout.fillWidth: true
            Layout.preferredHeight: childRemoving ? 0 : naturalH
            clip: true

            Behavior on Layout.preferredHeight {
                NumberAnimation { duration: 210; easing.type: Easing.OutCubic }
            }

            Timer {
                id: childDismissTimer
                interval: 215
                onTriggered: Notifications.dismiss(childSlot.modelData.uid)
            }

            function requestDismissChild() {
                if (childRemoving) return;
                if (expandedGroupCol.slot.items.length <= 1) {
                    expandedGroupCol.slot.requestDismissGroup();
                    return;
                }
                childRemoving = true;
                childDismissTimer.restart();
            }

            // Subtle Android horizontal hairline rule
            Rectangle {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                height: 1
                color: Theme.alpha(Theme.fgSurface, 0.08)
            }

            Rectangle {
                anchors.fill: parent
                anchors.topMargin: 1
                color: childHov.containsMouse
                    ? Theme.alpha(Theme.fgSurface, 0.05)
                    : "transparent"
                opacity: childSlot.childRemoving ? 0.0 : 1.0
                Behavior on opacity { NumberAnimation { duration: 140 } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                MouseArea {
                    id: childHov
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                    onClicked: mouse => {
                        if (mouse.button === Qt.RightButton) {
                            childSlot.requestDismissChild();
                        } else {
                            Notifications.openNotification(childSlot.uid);
                        }
                    }
                }

                RowLayout {
                    id: childInner
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.leftMargin: 14
                    anchors.rightMargin: 12
                    anchors.topMargin: 11
                    spacing: 12

                    // Exact 36px left rail: shows circular context avatar if present (WhatsApp),
                    // or stays cleanly empty spacer if no context icon (DiDi Food)
                    Item {
                        Layout.preferredWidth: 36
                        Layout.preferredHeight: 36
                        Layout.alignment: Qt.AlignTop

                        ClippingRectangle {
                            visible: Boolean(childSlot.modelData.isContextImage) && (childSlot.modelData.iconSource || "").length > 0
                            anchors.fill: parent
                            radius: 18
                            color: Theme.primaryContainer

                            Image {
                                anchors.fill: parent
                                source: childSlot.modelData.iconSource || ""
                                fillMode: Image.PreserveAspectCrop
                                sourceSize.width: 72
                                sourceSize.height: 72
                                smooth: true
                                mipmap: true
                            }
                        }
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        Layout.minimumWidth: 0
                        spacing: 2

                        RowLayout {
                            Layout.fillWidth: true
                            Layout.minimumWidth: 0
                            spacing: 5

                            Text {
                                Layout.fillWidth: true
                                Layout.minimumWidth: 0
                                Layout.maximumWidth: implicitWidth
                                elide: Text.ElideRight
                                text: childSlot.modelData.summary || expandedGroupCol.slot.appName
                                color: Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 12
                                font.weight: Font.DemiBold
                            }

                            Text {
                                id: childTimeTxt
                                text: "·  " + childSlot.modelData.time
                                color: Theme.fgSurfaceVariant
                                font.family: Theme.fontSans
                                font.pixelSize: 11
                            }

                            Item { Layout.fillWidth: true }
                        }

                        Text {
                            Layout.fillWidth: true
                            Layout.minimumWidth: 0
                            visible: (childSlot.modelData.body || "").length > 0
                            text: childSlot.modelData.body
                            wrapMode: childSlot.childExpanded ? Text.WordWrap : Text.NoWrap
                            maximumLineCount: childSlot.childExpanded ? 12 : 1
                            elide: Text.ElideRight
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                        }

                        // Smoothly expanding/collapsing BigPicture + Action row
                        Item {
                            Layout.fillWidth: true
                            Layout.preferredHeight: childSlot.childExpanded ? childExtraCol.implicitHeight : 0
                            clip: true
                            opacity: childSlot.childExpanded ? 1.0 : 0.0

                            Behavior on Layout.preferredHeight {
                                NumberAnimation { duration: 240; easing.type: Easing.OutCubic }
                            }
                            Behavior on opacity {
                                NumberAnimation { duration: 160; easing.type: Easing.OutQuad }
                            }

                            ColumnLayout {
                                id: childExtraCol
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.top: parent.top
                                spacing: 2

                                BigImagePreview {
                                    src: childSlot.modelData.attachmentImage || childSlot.modelData.contextImage || ""
                                    onlyIfLarge: !(childSlot.modelData.attachmentImage || "").length
                                }

                                ActionRow {
                                    uid: childSlot.modelData.uid
                                    actions: childSlot.modelData.actions
                                }
                            }
                        }
                    }

                    // Separate hover dismiss × button (steady slot, zero reflow)
                    Rectangle {
                        Layout.preferredWidth: 24
                        Layout.preferredHeight: 24
                        Layout.alignment: Qt.AlignTop
                        radius: 12
                        readonly property bool shown: childHov.containsMouse || cDisM.containsMouse || cExpM.containsMouse
                        opacity: shown ? 1.0 : 0.0
                        color: cDisM.containsMouse
                            ? Theme.primaryContainer
                            : Theme.alpha(Theme.fgSurface, 0.10)
                        Behavior on opacity { NumberAnimation { duration: 120 } }
                        Behavior on color { ColorAnimation { duration: Motion.fast } }

                        Text {
                            anchors.centerIn: parent
                            text: "󰅖"
                            color: cDisM.containsMouse ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                            font.family: Theme.fontMono
                            font.pixelSize: 11
                        }

                        MouseArea {
                            id: cDisM
                            anchors.fill: parent
                            hoverEnabled: true
                            enabled: parent.shown
                            cursorShape: Qt.PointingHandCursor
                            onClicked: childSlot.requestDismissChild()
                        }
                    }

                    // Dedicated expand/collapse chevron pill
                    Rectangle {
                        Layout.preferredWidth: 24
                        Layout.preferredHeight: 24
                        Layout.alignment: Qt.AlignTop
                        radius: 12
                        color: cExpM.containsMouse
                            ? Theme.surfaceContainerHighest
                            : Theme.alpha(Theme.fgSurface, 0.10)
                        Behavior on color { ColorAnimation { duration: Motion.fast } }

                        Text {
                            anchors.centerIn: parent
                            text: childSlot.childExpanded ? "󰅃" : "󰅀"
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontMono
                            font.pixelSize: 12
                        }

                        MouseArea {
                            id: cExpM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: childSlot.childExpanded = !childSlot.childExpanded
                        }
                    }
                }
            }
        }
    }
}
