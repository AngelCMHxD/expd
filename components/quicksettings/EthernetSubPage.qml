import QtQuick
import QtQuick.Layouts
import "../../theme"
import "../../services"

ColumnLayout {
    Layout.fillWidth: true
    spacing: 8

    // Connection header card
    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: 62
        radius: 18
        color: Theme.surfaceContainerHigh

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 12
            anchors.rightMargin: 14
            spacing: 12

            Rectangle {
                Layout.preferredWidth: 38
                Layout.preferredHeight: 38
                radius: 19
                color: SystemStatus.ethernetConnected ? Theme.primaryContainer : Theme.surfaceContainerHighest

                Text {
                    anchors.centerIn: parent
                    text: SystemStatus.ethernetConnected ? "󰈀" : "󰌙"
                    color: SystemStatus.ethernetConnected ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                    font.family: Theme.fontMono
                    font.pixelSize: 18
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2
                Text {
                    text: SystemStatus.ethernetConnection || (SystemStatus.ethernetConnected ? "Wired connection" : "Ethernet")
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.DemiBold
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }
                Text {
                    text: SystemStatus.ethernetDevice ? (SystemStatus.ethernetDevice + " · Wired") : "No interface detected"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontMono
                    font.pixelSize: 10
                }
            }

            Rectangle {
                height: 22
                width: ethStatusTxt.implicitWidth + 14
                radius: 11
                color: SystemStatus.ethernetConnected ? Theme.alpha(Theme.primary, 0.2) : Theme.surfaceContainerHighest
                Text {
                    id: ethStatusTxt
                    anchors.centerIn: parent
                    text: SystemStatus.ethernetConnected ? "Online" : "Offline"
                    color: SystemStatus.ethernetConnected ? Theme.primary : Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                    font.weight: Font.DemiBold
                }
            }
        }
    }

    // 2-column M3 metric tiles
    GridLayout {
        Layout.fillWidth: true
        columns: 2
        rowSpacing: 8
        columnSpacing: 8

        // IPv4 tile
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 58
            radius: 16
            color: Theme.surfaceContainerHigh

            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 11
                spacing: 2
                Text {
                    text: "IPv4 Address"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                    font.weight: Font.Medium
                }
                Text {
                    text: SystemStatus.ethernetIp || "—"
                    color: Theme.fgSurface
                    font.family: Theme.fontMono
                    font.pixelSize: 12
                    font.weight: Font.DemiBold
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }
            }
        }

        // Link speed tile
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 58
            radius: 16
            color: Theme.surfaceContainerHigh

            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 11
                spacing: 2
                Text {
                    text: "Link Speed"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                    font.weight: Font.Medium
                }
                Text {
                    text: SystemStatus.ethernetSpeed || "—"
                    color: Theme.fgSurface
                    font.family: Theme.fontMono
                    font.pixelSize: 12
                    font.weight: Font.DemiBold
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }
            }
        }
    }

    // Ethernet interfaces list (connect / disconnect individual adapters, e.g. PCI + USB tethering)
    ColumnLayout {
        visible: SystemStatus.ethernetDevices.length > 0
        Layout.fillWidth: true
        spacing: 6

        Text {
            text: "INTERFACES"
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 10
            font.weight: Font.DemiBold
            font.letterSpacing: 0.6
            Layout.leftMargin: 4
            Layout.topMargin: 2
        }

        Repeater {
            model: SystemStatus.ethernetDevices
            delegate: Rectangle {
                Layout.fillWidth: true
                implicitHeight: ethDevRow.implicitHeight + 18
                radius: 14
                color: ethDevMouse.containsMouse
                    ? (modelData.connected ? Theme.alpha(Theme.primaryContainer, 0.85) : Theme.surfaceContainerHighest)
                    : (modelData.connected ? Theme.primaryContainer : Theme.surfaceContainerHigh)
                Behavior on color { ColorAnimation { duration: 150 } }

                RowLayout {
                    id: ethDevRow
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.leftMargin: 12
                    anchors.rightMargin: 12
                    spacing: 10

                    Text {
                        text: modelData.connected ? "󰈀" : "󰌙"
                        color: modelData.connected ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                        font.family: Theme.fontMono
                        font.pixelSize: 16
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 2
                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 6
                            Text {
                                text: modelData.connection || modelData.device
                                color: modelData.connected ? Theme.fgPrimaryContainer : Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 12
                                font.weight: Font.DemiBold
                                elide: Text.ElideRight
                                Layout.maximumWidth: 165
                            }
                            Rectangle {
                                height: 16
                                width: ethBusTxt.implicitWidth + 10
                                radius: 8
                                color: modelData.connected ? Theme.alpha(Theme.fgPrimaryContainer, 0.14) : Theme.surfaceContainerHighest
                                Text {
                                    id: ethBusTxt
                                    anchors.centerIn: parent
                                    text: modelData.bus
                                    color: modelData.connected ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                                    font.family: Theme.fontMono
                                    font.pixelSize: 9
                                    font.weight: Font.DemiBold
                                }
                            }
                            Item { Layout.fillWidth: true }
                        }
                        Text {
                            text: modelData.device + " · " + modelData.state
                            color: modelData.connected ? Theme.alpha(Theme.fgPrimaryContainer, 0.8) : Theme.fgSurfaceVariant
                            font.family: Theme.fontMono
                            font.pixelSize: 10
                            Layout.fillWidth: true
                        }
                        Text {
                            visible: Boolean(modelData.ip || modelData.speed)
                            text: (modelData.ip ? modelData.ip : "") + (modelData.ip && modelData.speed ? " · " : "") + (modelData.speed ? modelData.speed : "")
                            color: modelData.connected ? Theme.alpha(Theme.fgPrimaryContainer, 0.85) : Theme.fgSurfaceVariant
                            font.family: Theme.fontMono
                            font.pixelSize: 10
                            Layout.fillWidth: true
                        }
                    }

                    Rectangle {
                        height: 24
                        width: ethBtnTxt.implicitWidth + 16
                        radius: 12
                        color: modelData.connected ? Theme.alpha(Theme.fgPrimaryContainer, 0.16) : Theme.surfaceContainerHighest
                        Text {
                            id: ethBtnTxt
                            anchors.centerIn: parent
                            text: modelData.connected ? "Disconnect" : "Connect"
                            color: modelData.connected ? Theme.fgPrimaryContainer : Theme.primary
                            font.family: Theme.fontSans
                            font.pixelSize: 10
                            font.weight: Font.DemiBold
                        }
                    }
                }

                MouseArea {
                    id: ethDevMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: SystemStatus.toggleEthernetDevice(modelData.device, modelData.connected)
                }
            }
        }
    }
}
