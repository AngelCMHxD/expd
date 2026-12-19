import QtQuick
import Quickshell.Widgets
import "../../theme"
import "../../services"

Item {
    id: iconDelegate
    required property var iconsLayer
    required property var win
    required property var repeater
    required property Component shadowEffect
    required property string name
    required property string label
    required property string path
    required property bool isDir
    required property bool isDesktop
    required property string iconSource
    required property bool isThumb
    required property string execCmd
    required property real ix
    required property real iy
    required property bool fromOverflow
    required property real ovStartX
    required property real ovStartY
    required property int index

    readonly property bool isSel: iconDelegate.iconsLayer.selectedNames.indexOf(name) !== -1
    property alias targetX: iconBox.targetX
    property alias targetY: iconBox.targetY
    property alias dragging: iconBox.dragging
    property alias absorbed: iconBox.absorbed
    property alias smoothMove: iconBox.smoothMove
    property alias morphLanding: iconBox.morphLanding

    readonly property var snapTarget: iconBox.dragging
        ? iconDelegate.iconsLayer.snapIconPosFree(iconBox.targetX, iconBox.targetY, [iconDelegate.name], [])
        : ({ x: iconBox.targetX, y: iconBox.targetY })

    // Translucent snap-target ghost preview while dragging (softly dissolves as icon morphs onto it)
    Rectangle {
        id: ghostTile
        visible: opacity > 0.01
        x: iconDelegate.snapTarget.x
        y: iconDelegate.snapTarget.y
        width: iconDelegate.iconsLayer.cellW
        height: iconDelegate.iconsLayer.cellH
        z: 0
        radius: Theme.radiusMedium
        color: Theme.alpha(Theme.primaryContainer, 0.28)
        border.width: 1
        border.color: Theme.alpha(Theme.primary, 0.45)
        opacity: iconBox.dragging ? 0.42 : 0.0
        scale: iconBox.dragging ? 0.94 : 0.88

        Behavior on opacity { NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
        Behavior on scale { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.005 } }
        Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.5 } }
        Behavior on y { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.5 } }

        Column {
            anchors.fill: parent
            anchors.margins: 6
            spacing: 5

            ClippingRectangle {
                anchors.horizontalCenter: parent.horizontalCenter
                width: iconDelegate.iconsLayer.imgSize
                height: iconDelegate.iconsLayer.imgSize
                radius: iconDelegate.isThumb ? 10 : 12
                color: iconDelegate.isThumb ? Theme.surfaceContainer : "transparent"

                Image {
                    anchors.fill: parent
                    source: iconDelegate.iconSource
                    fillMode: iconDelegate.isThumb ? Image.PreserveAspectCrop : Image.PreserveAspectFit
                    asynchronous: true
                    smooth: true
                    mipmap: true
                }
            }

            Text {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                text: iconDelegate.label
                wrapMode: Text.WrapAtWordBoundaryOrAnywhere
                maximumLineCount: 2
                elide: Text.ElideRight
                color: "#FFFFFF"
                font.family: Theme.fontSans
                font.pixelSize: iconDelegate.iconsLayer.labelSize
                font.weight: Font.Medium
            }
        }
    }

    Item {
        id: iconBox
        readonly property string name: iconDelegate.name
        readonly property string label: iconDelegate.label
        readonly property string path: iconDelegate.path
        readonly property bool isDir: iconDelegate.isDir
        readonly property bool isDesktop: iconDelegate.isDesktop
        readonly property string iconSource: iconDelegate.iconSource
        readonly property bool isThumb: iconDelegate.isThumb
        readonly property string execCmd: iconDelegate.execCmd
        readonly property bool isSel: iconDelegate.isSel

        property real targetX: iconDelegate.fromOverflow ? iconDelegate.ovStartX : iconDelegate.ix
        property real targetY: iconDelegate.fromOverflow ? iconDelegate.ovStartY : iconDelegate.iy
        property bool dragging: false
        property bool absorbed: false
        property bool smoothMove: iconDelegate.fromOverflow
        property bool morphLanding: iconDelegate.win.landActive && iconDelegate.win.landTargetName === iconDelegate.name

        Component.onCompleted: {
            if (iconDelegate.fromOverflow) {
                Qt.callLater(() => {
                    if (!iconBox.dragging) {
                        iconBox.targetX = iconDelegate.ix;
                        iconBox.targetY = iconDelegate.iy;
                    }
                });
            }
        }

        Connections {
            target: iconDelegate
            function onIxChanged() { if (!iconBox.dragging && !iconBox.morphLanding) iconBox.targetX = iconDelegate.ix; }
            function onIyChanged() { if (!iconBox.dragging && !iconBox.morphLanding) iconBox.targetY = iconDelegate.iy; }
        }

        // Wiggly jelly spring on icon position (matches ScreenshotOverlay)
        x: targetX
        y: targetY
        width: iconDelegate.iconsLayer.cellW
        height: iconDelegate.iconsLayer.cellH
        z: dragging ? 20 : (isSel ? 10 : 1)

    Behavior on x {
        enabled: !iconBox.dragging && !iconBox.morphLanding
        SpringAnimation {
            id: xSpring
            spring: iconBox.smoothMove ? 8.5 : 10.8
            damping: iconBox.smoothMove ? 0.58 : 0.37
            epsilon: 0.45
            onRunningChanged: {
                if (!running && iconBox.smoothMove && !ySpring.running) {
                    iconBox.smoothMove = false;
                }
            }
        }
    }
    Behavior on y {
        enabled: !iconBox.dragging && !iconBox.morphLanding
        SpringAnimation {
            id: ySpring
            spring: iconBox.smoothMove ? 8.5 : 10.8
            damping: iconBox.smoothMove ? 0.58 : 0.37
            epsilon: 0.45
            onRunningChanged: {
                if (!running && iconBox.smoothMove && !xSpring.running) {
                    iconBox.smoothMove = false;
                }
            }
        }
    }

    Rectangle {
        id: tile
        readonly property bool isDropTarget: iconDelegate.iconsLayer.dropFolderName === iconBox.name
        anchors.fill: parent
        radius: Theme.radiusMedium
        color: isDropTarget
            ? Theme.alpha(Theme.primaryContainer, 0.85)
            : (iconBox.isSel
                ? Theme.alpha(Theme.primaryContainer, 0.72)
                : (iconM.containsMouse ? Theme.alpha(Theme.surfaceContainerHigh, 0.52) : "transparent"))
        border.width: (iconBox.isSel || isDropTarget) ? 1.5 : 0
        border.color: isDropTarget ? Theme.primary : Theme.alpha(Theme.primary, 0.65)
        opacity: (iconBox.absorbed || iconBox.dragging || iconBox.morphLanding) ? 0.0 : ((iconDelegate.win.dragLeftDesktop && DragState.active && DragState.kind === "desktop-items" && DragState.startPositions[iconBox.name]) ? 0.45 : 1.0)
        scale: iconBox.absorbed ? 0.42 : (isDropTarget ? 1.06 : (iconM.pressed ? 0.94 : 1.0))

        Behavior on opacity { enabled: !iconBox.dragging && !iconBox.morphLanding; NumberAnimation { duration: 120; easing.type: Easing.OutCubic } }
        Behavior on color { ColorAnimation { duration: Motion.fast } }
        Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

        Column {
            anchors.fill: parent
            anchors.margins: 6
            spacing: 5

            ClippingRectangle {
                anchors.horizontalCenter: parent.horizontalCenter
                width: iconDelegate.iconsLayer.imgSize
                height: iconDelegate.iconsLayer.imgSize
                radius: iconBox.isThumb ? 10 : 12
                color: iconBox.isThumb ? Theme.surfaceContainer : "transparent"

                Image {
                    id: iconImg
                    anchors.fill: parent
                    source: iconBox.iconSource
                    fillMode: iconBox.isThumb ? Image.PreserveAspectCrop : Image.PreserveAspectFit
                    asynchronous: true
                    smooth: true
                    mipmap: true
                }

                Text {
                    anchors.centerIn: parent
                    visible: iconImg.status !== Image.Ready
                    text: iconBox.isDir ? "󰉋" : (iconBox.isDesktop ? "󰀻" : "󰈔")
                    color: Theme.fgSurface
                    font.family: Theme.fontMono
                    font.pixelSize: Math.round(28 * iconDelegate.iconsLayer.iconScale)
                }
            }

            Text {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                text: iconBox.label
                wrapMode: Text.WrapAtWordBoundaryOrAnywhere
                maximumLineCount: 2
                elide: Text.ElideRight
                color: iconBox.isSel ? Theme.fgPrimaryContainer : "#FFFFFF"
                font.family: Theme.fontSans
                font.pixelSize: iconDelegate.iconsLayer.labelSize
                font.weight: iconBox.isSel ? Font.DemiBold : Font.Medium
                topPadding: 1
                bottomPadding: 3
                layer.enabled: !iconBox.isSel
                layer.effect: iconDelegate.shadowEffect
            }
        }

        MouseArea {
            id: iconM
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: iconBox.dragging ? Qt.ClosedHandCursor : Qt.PointingHandCursor
            acceptedButtons: Qt.LeftButton | Qt.RightButton

            property real pressX: 0
            property real pressY: 0
            property var startPositions: ({})
            property bool moved: false

            onPressed: mouse => {
                if (iconDelegate.iconsLayer.menuOpen) iconDelegate.iconsLayer.closeContextMenu();
                const pt = mapToItem(iconDelegate.win.contentItem, mouse.x, mouse.y);
                pressX = pt.x;
                pressY = pt.y;
                moved = false;

                if (mouse.button === Qt.RightButton) {
                    if (!iconDelegate.iconsLayer.isSelected(iconBox.name)) {
                        iconDelegate.iconsLayer.selectedNames = [iconBox.name];
                    }
                    iconDelegate.iconsLayer.openContextMenu({
                        name: iconBox.name,
                        label: iconBox.label,
                        path: iconBox.path,
                        isDir: iconBox.isDir,
                        isDesktop: iconBox.isDesktop,
                        execCmd: iconBox.execCmd
                    }, pt.x, pt.y);
                    return;
                }

                if (mouse.modifiers & Qt.ControlModifier) {
                    if (iconDelegate.iconsLayer.isSelected(iconBox.name)) {
                        iconDelegate.iconsLayer.selectedNames = iconDelegate.iconsLayer.selectedNames.filter(n => n !== iconBox.name);
                    } else {
                        iconDelegate.iconsLayer.selectedNames = [...iconDelegate.iconsLayer.selectedNames, iconBox.name];
                    }
                } else if (!iconDelegate.iconsLayer.isSelected(iconBox.name)) {
                    iconDelegate.iconsLayer.selectedNames = [iconBox.name];
                }

                // Snapshot start positions for all selected icons so multi-drag moves together
                const snap = {};
                let snapCount = 0;
                for (let i = 0; i < iconDelegate.repeater.count; i++) {
                    const it = iconDelegate.repeater.itemAt(i);
                    if (it && iconDelegate.iconsLayer.isSelected(it.name)) {
                        snap[it.name] = { x: it.targetX, y: it.targetY };
                        snapCount++;
                    }
                }
                startPositions = snap;
                iconDelegate.win.prepareDesktopDragBadge(iconBox.name, iconBox.iconSource, iconBox.isThumb, snapCount);
            }

            onPositionChanged: mouse => {
                if (!(mouse.buttons & Qt.LeftButton)) return;
                const pt = mapToItem(iconDelegate.win.contentItem, mouse.x, mouse.y);
                const dx = pt.x - pressX;
                const dy = pt.y - pressY;
                if (!moved && Math.hypot(dx, dy) < 6) return;
                if (!moved) {
                    moved = true;
                    iconDelegate.win.startLiftMorph(iconBox.name, pressX, pressY, pt.x, pt.y, startPositions);
                } else if (iconDelegate.win.liftActive && !iconDelegate.win.liftHandedOff) {
                    iconDelegate.win.updateLiftCursor(pt.x, pt.y, Boolean(mouse.modifiers & Qt.ControlModifier));
                }
            }

            onReleased: mouse => {
                if (moved && iconDelegate.win.liftActive && !iconDelegate.win.liftHandedOff) {
                    const pt = mapToItem(iconDelegate.win.contentItem, mouse.x, mouse.y);
                    iconDelegate.win.finishShortLiftDrop(pt.x, pt.y, Boolean(mouse.modifiers & Qt.ControlModifier));
                }
                moved = false;
            }

            onDoubleClicked: mouse => {
                if (mouse.button === Qt.LeftButton) {
                    DesktopIcons.openItem({
                        path: iconBox.path,
                        isDesktop: iconBox.isDesktop,
                        execCmd: iconBox.execCmd
                    });
                }
            }
        }
    }
    }
}
