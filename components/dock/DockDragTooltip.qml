import QtQuick
import Quickshell
import "../../theme"

PopupWindow {
    id: dropActionTooltipPopup
    required property var dockWin
    visible: dropActionTooltipPopup.dockWin.dropTipWindowVisible && dropActionTooltipPopup.dockWin.revealed
    color: "transparent"

    anchor.window: dropActionTooltipPopup.dockWin
    anchor.rect.x: 0
    anchor.rect.y: -implicitHeight + (dropActionTooltipPopup.dockWin.isPopupMode ? 6 : 0)
    anchor.rect.width: 1
    anchor.rect.height: 1

    implicitWidth: Math.max(1, dropActionTooltipPopup.dockWin.width)
    implicitHeight: 42

    Item { id: dropTipEmptyMask; width: 0; height: 0 }
    mask: Region { item: dropTipEmptyMask }

    Rectangle {
        id: dropTipPill
        readonly property real targetW: dropActionTipTxt.implicitWidth + 24
        width: targetW
        height: 28
        x: Math.max(10, Math.min(dropActionTooltipPopup.width - targetW - 10, Math.round(dropActionTooltipPopup.dockWin.dropTipAnchorX - targetW / 2)))
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 4
        radius: 14
        color: Theme.primary
        border.width: 1
        border.color: Theme.glassBorder
        clip: true

        transformOrigin: Item.Bottom
        opacity: dropActionTooltipPopup.dockWin.dropTipOpen ? 1.0 : 0.0
        scale: dropActionTooltipPopup.dockWin.dropTipOpen ? 1.0 : 0.86
        transform: Translate {
            y: dropActionTooltipPopup.dockWin.dropTipOpen ? 0 : 10
            Behavior on y {
                SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping }
            }
        }

        Behavior on x {
            enabled: dropActionTooltipPopup.dockWin.dropTipSlideEnabled
            SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 }
        }
        Behavior on width {
            enabled: dropActionTooltipPopup.dockWin.dropTipSlideEnabled
            SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 }
        }
        Behavior on opacity { NumberAnimation { duration: 130; easing.type: Easing.OutCubic } }
        Behavior on scale {
            SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping }
        }

        Text {
            id: dropActionTipTxt
            anchors.centerIn: parent
            text: dropActionTooltipPopup.dockWin.dropTipAppName.length > 0 ? ("Open with " + dropActionTooltipPopup.dockWin.dropTipAppName) : ""
            color: Theme.fgPrimary
            font.family: Theme.fontSans
            font.pixelSize: 11
            font.weight: Font.DemiBold
        }
    }
}
