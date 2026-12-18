import QtQuick
import Quickshell
import "../../theme"
import "../../services"

PopupWindow {
    id: nameTooltipPopup
    required property var dockWin
    visible: ShellState.dockTooltipMode === "name" && nameTooltipPopup.dockWin.tooltipVisible && nameTooltipPopup.dockWin.tooltipAppName.length > 0 && nameTooltipPopup.dockWin.revealed
    color: "transparent"

    anchor.window: nameTooltipPopup.dockWin
    anchor.rect.x: Math.max(10, Math.min(nameTooltipPopup.dockWin.width - implicitWidth - 10, Math.round(nameTooltipPopup.dockWin.tooltipAnchorX - implicitWidth / 2)))
    anchor.rect.y: -implicitHeight + (nameTooltipPopup.dockWin.isPopupMode ? 4 : 0)
    anchor.rect.width: 1
    anchor.rect.height: 1

    implicitWidth: nameTipTxt.implicitWidth + 24
    implicitHeight: 30

    Rectangle {
        anchors.fill: parent
        radius: 15
        color: Theme.glassSurfaceHigh
        border.width: 1
        border.color: Theme.glassBorder

        Text {
            id: nameTipTxt
            anchors.centerIn: parent
            text: nameTooltipPopup.dockWin.tooltipAppName
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 11
            font.weight: Font.Medium
        }
    }
}
