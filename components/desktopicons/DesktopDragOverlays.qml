import QtQuick
import Quickshell.Widgets
import "../../theme"

Item {
    id: overlaysRoot
    required property var iconsLayer
    required property var win
    required property Component shadowEffect
    anchors.fill: parent
    z: 40

    // Translucent snap-target ghost preview when dragging an app or external file onto the Desktop
    Rectangle {
        id: externalDropGhost
        visible: opacity > 0.01
        z: 30
        x: overlaysRoot.win.externalDropX
        y: overlaysRoot.win.externalDropY
        width: overlaysRoot.iconsLayer.cellW
        height: overlaysRoot.iconsLayer.cellH
        radius: Theme.radiusMedium
        color: Theme.alpha(Theme.primaryContainer, 0.42)
        border.width: 1.5
        border.color: Theme.primary
        opacity: overlaysRoot.win.externalDropActive ? 0.55 : 0.0
        scale: overlaysRoot.win.externalDropActive ? 0.94 : 1.0

        Behavior on opacity { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }
        Behavior on scale { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.005 } }
        Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.5 } }
        Behavior on y { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.5 } }

        Column {
            anchors.fill: parent
            anchors.margins: 6
            spacing: 5

            Image {
                anchors.horizontalCenter: parent.horizontalCenter
                width: overlaysRoot.iconsLayer.imgSize
                height: overlaysRoot.iconsLayer.imgSize
                source: overlaysRoot.win.externalDropIcon
                fillMode: Image.PreserveAspectFit
                smooth: true
                mipmap: true
            }

            Text {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                text: overlaysRoot.win.externalDropLabel
                wrapMode: Text.WrapAtWordBoundaryOrAnywhere
                maximumLineCount: 2
                elide: Text.ElideRight
                color: "#FFFFFF"
                font.family: Theme.fontSans
                font.pixelSize: overlaysRoot.iconsLayer.labelSize
                font.weight: Font.Medium
                topPadding: 1
                bottomPadding: 3
                layer.enabled: true
                layer.effect: overlaysRoot.shadowEffect
            }
        }
    }

    // True continuous lift-off morph tile: smoothly compresses & glides the full desktop tile
    // (cellW x cellH at startX, startY) into the exact 56x56 Wayland drag badge under the cursor
    // before handing off to QDrag — zero disappear, zero pop, butter-smooth short drags.
    Rectangle {
        id: liftMorphTile
        visible: overlaysRoot.win.liftActive
        z: 34
        readonly property real p: overlaysRoot.win.liftProgress
        width: overlaysRoot.iconsLayer.cellW + (56 - overlaysRoot.iconsLayer.cellW) * p
        height: overlaysRoot.iconsLayer.cellH + (56 - overlaysRoot.iconsLayer.cellH) * p
        x: overlaysRoot.win.liftStartX + ((overlaysRoot.win.liftCursorX - 28) - overlaysRoot.win.liftStartX) * p
        y: overlaysRoot.win.liftStartY + ((overlaysRoot.win.liftCursorY - 28) - overlaysRoot.win.liftStartY) * p
        radius: Theme.radiusMedium + (14 - Theme.radiusMedium) * p
        color: Qt.rgba(
            Theme.primaryContainer.r * (1 - p) + Theme.glassSurfaceHigh.r * p,
            Theme.primaryContainer.g * (1 - p) + Theme.glassSurfaceHigh.g * p,
            Theme.primaryContainer.b * (1 - p) + Theme.glassSurfaceHigh.b * p,
            0.72 * (1 - p) + Theme.glassSurfaceHigh.a * p
        )
        border.width: 1.5
        border.color: Theme.alpha(Theme.primary, 0.65 + 0.35 * p)
        clip: true

        ClippingRectangle {
            id: liftImgWrap
            readonly property real sz: overlaysRoot.iconsLayer.imgSize + (38 - overlaysRoot.iconsLayer.imgSize) * liftMorphTile.p
            width: sz
            height: sz
            x: (liftMorphTile.width - sz) / 2
            y: 6 + (9 - 6) * liftMorphTile.p
            radius: (overlaysRoot.win.liftIsThumb ? 10 : 12) + ((overlaysRoot.win.liftIsThumb ? 8 : 10) - (overlaysRoot.win.liftIsThumb ? 10 : 12)) * liftMorphTile.p
            color: overlaysRoot.win.liftIsThumb ? Theme.surfaceContainer : "transparent"

            Image {
                anchors.fill: parent
                source: overlaysRoot.win.liftIcon
                fillMode: overlaysRoot.win.liftIsThumb ? Image.PreserveAspectCrop : Image.PreserveAspectFit
                smooth: true
                mipmap: true
            }
        }

        Text {
            x: 6
            y: liftImgWrap.y + liftImgWrap.height + 5
            width: Math.max(0, liftMorphTile.width - 12)
            horizontalAlignment: Text.AlignHCenter
            text: overlaysRoot.win.liftLabel
            wrapMode: Text.WrapAtWordBoundaryOrAnywhere
            maximumLineCount: 2
            elide: Text.ElideRight
            opacity: Math.max(0.0, 1.0 - liftMorphTile.p * 2.2)
            color: Theme.fgPrimaryContainer
            font.family: Theme.fontSans
            font.pixelSize: overlaysRoot.iconsLayer.labelSize
            font.weight: Font.DemiBold
            topPadding: 1
            bottomPadding: 3
        }

        Rectangle {
            visible: overlaysRoot.win.liftItemCount > 1
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            anchors.margins: 2
            height: 18
            width: Math.max(18, liftCountTxt.implicitWidth + 8)
            radius: 9
            color: Theme.primary
            opacity: Math.max(0.0, (liftMorphTile.p - 0.35) / 0.65)
            scale: 0.6 + 0.4 * liftMorphTile.p

            Text {
                id: liftCountTxt
                anchors.centerIn: parent
                text: String(overlaysRoot.win.liftItemCount)
                color: Theme.fgPrimary
                font.family: Theme.fontSans
                font.pixelSize: 10
                font.weight: Font.Bold
            }
        }
    }

    // Symmetrical reverse morph tile (56x56 Wayland drag badge -> full cellW x cellH desktop tile)
    // Used for both Desktop icon drops and Launcher/Dock -> Desktop drops.
    Rectangle {
        id: landMorphTile
        visible: overlaysRoot.win.landActive
        z: 34
        readonly property real p: overlaysRoot.win.landProgress
        width: overlaysRoot.iconsLayer.cellW + (56 - overlaysRoot.iconsLayer.cellW) * p
        height: overlaysRoot.iconsLayer.cellH + (56 - overlaysRoot.iconsLayer.cellH) * p
        x: overlaysRoot.win.landToX + (overlaysRoot.win.landFromX - overlaysRoot.win.landToX) * p
        y: overlaysRoot.win.landToY + (overlaysRoot.win.landFromY - overlaysRoot.win.landToY) * p
        radius: Theme.radiusMedium + (14 - Theme.radiusMedium) * p
        color: overlaysRoot.win.landSelectedStyle
            ? Qt.rgba(
                Theme.primaryContainer.r * (1 - p) + Theme.glassSurfaceHigh.r * p,
                Theme.primaryContainer.g * (1 - p) + Theme.glassSurfaceHigh.g * p,
                Theme.primaryContainer.b * (1 - p) + Theme.glassSurfaceHigh.b * p,
                0.72 * (1 - p) + Theme.glassSurfaceHigh.a * p
            )
            : Qt.rgba(Theme.glassSurfaceHigh.r, Theme.glassSurfaceHigh.g, Theme.glassSurfaceHigh.b, Theme.glassSurfaceHigh.a * p)
        border.width: (overlaysRoot.win.landSelectedStyle || p > 0.02) ? 1.5 : 0
        border.color: overlaysRoot.win.landSelectedStyle
            ? Theme.alpha(Theme.primary, 0.65 + 0.35 * p)
            : Theme.alpha(Theme.primary, p)
        clip: true

        ClippingRectangle {
            id: landImgWrap
            readonly property real sz: overlaysRoot.iconsLayer.imgSize + (38 - overlaysRoot.iconsLayer.imgSize) * landMorphTile.p
            width: sz
            height: sz
            x: (landMorphTile.width - sz) / 2
            y: 6 + (9 - 6) * landMorphTile.p
            radius: (overlaysRoot.win.landIsThumb ? 10 : 12) + ((overlaysRoot.win.landIsThumb ? 8 : 10) - (overlaysRoot.win.landIsThumb ? 10 : 12)) * landMorphTile.p
            color: overlaysRoot.win.landIsThumb ? Theme.surfaceContainer : "transparent"

            Image {
                anchors.fill: parent
                source: overlaysRoot.win.landIcon
                fillMode: overlaysRoot.win.landIsThumb ? Image.PreserveAspectCrop : Image.PreserveAspectFit
                smooth: true
                mipmap: true
            }
        }

        Text {
            x: 6
            y: landImgWrap.y + landImgWrap.height + 5
            width: Math.max(0, landMorphTile.width - 12)
            horizontalAlignment: Text.AlignHCenter
            text: overlaysRoot.win.landLabel
            wrapMode: Text.WrapAtWordBoundaryOrAnywhere
            maximumLineCount: 2
            elide: Text.ElideRight
            opacity: Math.max(0.0, 1.0 - landMorphTile.p * 2.2)
            color: overlaysRoot.win.landSelectedStyle ? Theme.fgPrimaryContainer : "#FFFFFF"
            font.family: Theme.fontSans
            font.pixelSize: overlaysRoot.iconsLayer.labelSize
            font.weight: overlaysRoot.win.landSelectedStyle ? Font.DemiBold : Font.Medium
            topPadding: 1
            bottomPadding: 3
            layer.enabled: !overlaysRoot.win.landSelectedStyle
            layer.effect: overlaysRoot.shadowEffect
        }
    }

    // Small "Move" / "Copy" tooltip pill when dragging over a folder
    Rectangle {
        z: 40
        visible: overlaysRoot.iconsLayer.dropFolderName.length > 0 && overlaysRoot.iconsLayer.dropActionLabel.length > 0
        x: Math.max(8, Math.min(overlaysRoot.win.width - width - 8, overlaysRoot.iconsLayer.dropTipX - width / 2))
        y: Math.max(4, overlaysRoot.iconsLayer.dropTipY)
        height: 24
        width: dropTipTxt.implicitWidth + 16
        radius: 12
        color: Theme.primary
        border.width: 1
        border.color: Theme.glassBorder

        Text {
            id: dropTipTxt
            anchors.centerIn: parent
            text: overlaysRoot.iconsLayer.dropActionLabel
            color: Theme.fgPrimary
            font.family: Theme.fontSans
            font.pixelSize: 11
            font.weight: Font.DemiBold
        }
    }
}
