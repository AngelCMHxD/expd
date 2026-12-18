import QtQuick
import QtQuick.Layouts
import Quickshell
import "../../theme"
import "../../services"
import ".."

PopupWindow {
    id: previewPopup
    required property var dockWin
    required property var closeTimer
    visible: ShellState.dockTooltipMode === "window" && previewPopup.dockWin.previewWindowVisible && previewPopup.dockWin.previewWindows.length > 0 && previewPopup.dockWin.revealed
    color: "transparent"

    readonly property real cardAreaW: Math.min(previewPopup.dockWin.width - 24, previewRow.implicitWidth + 20)
    readonly property real cardAreaH: previewRow.implicitHeight + 20

    anchor.window: previewPopup.dockWin
    anchor.rect.x: Math.max(10, Math.min(previewPopup.dockWin.width - implicitWidth - 10, Math.round(previewPopup.dockWin.previewAnchorX - implicitWidth / 2)))
    anchor.rect.y: -implicitHeight - (previewPopup.dockWin.isPopupMode ? 2 : 6)
    anchor.rect.width: 1
    anchor.rect.height: 1

    implicitWidth: cardAreaW + 16
    implicitHeight: cardAreaH + 20

    Rectangle {
        id: previewContainer
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 6
        width: previewPopup.cardAreaW
        height: previewPopup.cardAreaH
        radius: 18
        color: Theme.glassSurfaceHigh
        border.width: 1
        border.color: Theme.glassBorder
        clip: true

        // Smooth open/close spring animation
        transformOrigin: Item.Bottom
        opacity: previewPopup.dockWin.previewOpen ? 1.0 : 0.0
        scale: previewPopup.dockWin.previewOpen ? 1.0 : 0.90
        transform: Translate {
            y: previewPopup.dockWin.previewOpen ? 0 : 12
            Behavior on y {
                SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping }
            }
        }
        Behavior on opacity { NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
        Behavior on scale {
            SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping }
        }

        HoverHandler {
            onHoveredChanged: {
                previewPopup.dockWin.previewPopupHovered = hovered;
                if (hovered) {
                    previewPopup.dockWin.previewPopup.closeTimer.stop();
                } else if (!previewPopup.dockWin.previewIconHovered) {
                    previewPopup.dockWin.previewPopup.closeTimer.restart();
                }
            }
        }

        Row {
            id: previewRow
            anchors.centerIn: parent
            spacing: 10

            Repeater {
                model: previewPopup.dockWin.previewWindows

                delegate: Rectangle {
                    id: previewCard
                    required property var modelData
                    required property int index

                    readonly property bool isActive: Boolean(modelData && modelData.active)

                    width: 212
                    height: 146
                    radius: 14
                    color: cardMouse.containsMouse
                        ? Theme.surfaceContainerHighest
                        : (isActive ? Theme.alpha(Theme.primaryContainer, 0.35) : Theme.surfaceContainer)
                    border.width: isActive ? 2 : 1
                    border.color: isActive
                        ? Theme.primary
                        : (cardMouse.containsMouse ? Theme.alpha(Theme.primary, 0.70) : Theme.glassBorder)

                    scale: cardMouse.pressed ? 0.96 : (cardMouse.containsMouse ? 1.03 : 1.0)
                    transform: Translate {
                        y: cardMouse.containsMouse ? -3 : 0
                        Behavior on y {
                            SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping }
                        }
                    }
                    Behavior on scale {
                        SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping }
                    }
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Behavior on border.color { ColorAnimation { duration: Motion.fast } }

                    MouseArea {
                        id: cardMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            if (previewCard.modelData && previewCard.modelData.id !== undefined) {
                                Umbriel.focusWindow(previewCard.modelData.id);
                            }
                            previewPopup.dockWin.closePreviewNow();
                        }
                    }

                    ColumnLayout {
                        anchors.fill: parent
                        anchors.margins: 8
                        spacing: 6

                        // Card Header: App icon + Window title
                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 6

                            AppIcon {
                                Layout.preferredWidth: 14
                                Layout.preferredHeight: 14
                                source: Umbriel.iconForAppId(previewCard.modelData ? previewCard.modelData.app_id : "", false)
                                fallbackName: previewCard.modelData ? (previewCard.modelData.title || previewPopup.dockWin.appDisplayName(previewCard.modelData.app_id)) : ""
                                selected: previewCard.isActive
                                badgeRadius: 4
                                fontPixelSize: 9
                            }

                            Text {
                                Layout.fillWidth: true
                                text: (previewCard.modelData && previewCard.modelData.title)
                                    ? previewCard.modelData.title
                                    : (previewCard.modelData ? previewCard.modelData.app_id : "")
                                color: Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 11
                                font.weight: previewCard.isActive ? Font.DemiBold : Font.Medium
                                elide: Text.ElideRight
                            }

                            // Force-terminate button for this window
                            Rectangle {
                                Layout.preferredWidth: 18
                                Layout.preferredHeight: 18
                                radius: 9
                                color: killBtnM.containsMouse ? "#EF4444" : "transparent"
                                Behavior on color { ColorAnimation { duration: Motion.fast } }

                                Text {
                                    anchors.centerIn: parent
                                    text: "󰅖"
                                    color: killBtnM.containsMouse ? "#FFFFFF" : Theme.fgSurfaceVariant
                                    font.family: Theme.fontMono
                                    font.pixelSize: 11
                                }

                                MouseArea {
                                    id: killBtnM
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: mouse => {
                                        mouse.accepted = true;
                                        Umbriel.terminateWindow(previewCard.modelData);
                                        previewPopup.dockWin.closePreviewNow();
                                    }
                                }
                            }
                        }

                        // Window Preview Card Body
                        Rectangle {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            radius: 9
                            clip: true
                            color: Theme.alpha(Theme.surfaceContainerLowest, 0.85)
                            border.width: 1
                            border.color: Theme.alpha(Theme.glassBorder, 0.6)

                            AppIcon {
                                anchors.centerIn: parent
                                width: 34
                                height: 34
                                opacity: 0.8
                                source: Umbriel.iconForAppId(previewCard.modelData ? previewCard.modelData.app_id : "", false)
                                fallbackName: previewCard.modelData ? (previewCard.modelData.title || previewPopup.dockWin.appDisplayName(previewCard.modelData.app_id)) : ""
                                badgeRadius: 10
                                fontPixelSize: 16
                            }
                        }
                    }
                }
            }
        }
    }
}
