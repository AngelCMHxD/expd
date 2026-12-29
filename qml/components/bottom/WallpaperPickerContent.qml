import QtQuick
import QtQuick.Layouts
import QtQuick.Controls
import ".."
import "../../theme"

// Virtualized M3 Expressive Wallpaper Picker with low-RAM async thumbnail decoding.
Item {
    id: wpPicker

    property bool active: false
    signal requestClose()
    signal requestOpenSettings(string tab)

    readonly property var wp: Core.wallpaper || ({})
    readonly property string currentPath: String(wp.current || "")
    readonly property var wallpaperList: wp.wallpapers || []
    readonly property bool hasAwww: Boolean(wp.hasAwww)
    readonly property bool useAwww: Boolean(wp.useAwww)
    readonly property bool animate: wp.animate !== undefined ? Boolean(wp.animate) : true
    readonly property bool autoRotate: Boolean(wp.autoRotate)

    // In-card floating context menu (right-click on a wallpaper or empty picker space)
    property bool menuOpen: false
    property real menuAnchorX: 0
    property real menuAnchorY: 0
    property var menuItems: []

    onActiveChanged: {
        if (!active) closeContextMenu();
    }

    function closeContextMenu() {
        menuOpen = false;
    }

    function openContextMenu(px, py, items) {
        menuAnchorX = px;
        menuAnchorY = py;
        menuItems = items || [];
        menuOpen = true;
    }

    function openTileContextMenu(item, mouseX, mouseY, path, isCurrent) {
        const pt = item.mapToItem(wpPicker, mouseX, mouseY);
        const items = [];
        if (!isCurrent) {
            items.push({ id: "apply", label: "Set as wallpaper", glyph: "󰸉", path: path });
        }
        items.push({ id: "openItemFolder", label: "Show in folder", glyph: "󰉋", path: path });
        items.push({ id: "copyPath", label: "Copy file path", glyph: "󰆏", path: path });
        items.push({ isSeparator: true });
        items.push({ id: "openDir", label: "Open wallpapers folder", glyph: "󰝰" });
        items.push({ id: "settings", label: "Wallpaper settings", glyph: "󰒓" });
        openContextMenu(pt.x, pt.y, items);
    }

    function openBgContextMenu(px, py) {
        const items = [
            { id: "openDir", label: "Open wallpapers folder", glyph: "󰝰" },
            { id: "refresh", label: "Refresh list", glyph: "󰑐" },
            { id: "random", label: "Shuffle wallpaper", glyph: "󰒝" },
            { isSeparator: true },
            { id: "settings", label: "Wallpaper settings", glyph: "󰒓" }
        ];
        openContextMenu(px, py, items);
    }

    function triggerMenuAction(entry) {
        if (!entry) return;
        closeContextMenu();
        Core.playSound("tileClick", 0);
        if (entry.id === "apply" && entry.path) {
            Core.dispatch("wallpaper.apply", { path: entry.path });
        } else if (entry.id === "openItemFolder" && entry.path) {
            Core.dispatch("files.openFolder", { path: entry.path });
            wpPicker.requestClose();
        } else if (entry.id === "copyPath" && entry.path) {
            Core.dispatch("clipboard.copyText", { text: entry.path });
        } else if (entry.id === "openDir") {
            Core.dispatch("wallpaper.openDir", {});
            wpPicker.requestClose();
        } else if (entry.id === "refresh") {
            Core.dispatch("wallpaper.refresh", {});
        } else if (entry.id === "random") {
            Core.dispatch("wallpaper.random", {});
        } else if (entry.id === "settings") {
            wpPicker.requestOpenSettings("wallpapers");
        }
    }

    function focusView() {
        grid.forceActiveFocus();
    }

    function fileBaseName(path) {
        if (!path) return "";
        const slash = path.lastIndexOf("/");
        return slash >= 0 ? path.slice(slash + 1) : path;
    }

    // Background right-click opens picker menu instead of closing the bottom shade
    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.RightButton
        onClicked: mouse => {
            Core.playSound("tileClick", 0);
            wpPicker.openBgContextMenu(mouse.x, mouse.y);
        }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 20
        spacing: 14

        // ── Header Bar ──
        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            VectorIcon {
                name: "wallpaper"
                iconSize: 18
                color: Theme.primary
            }

            Text {
                text: "Wallpapers"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 15
                font.weight: Font.DemiBold
            }

            Item { Layout.fillWidth: true }

            // Animated vs Static playback toggle pill (works across both backends)
            Rectangle {
                Layout.preferredHeight: 30
                Layout.preferredWidth: animRow.implicitWidth + 20
                radius: wpPicker.animate ? 15 : 9
                color: wpPicker.animate
                    ? Theme.primaryContainer
                    : Theme.surfaceContainerHigh

                Behavior on radius { NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                RowLayout {
                    id: animRow
                    anchors.centerIn: parent
                    spacing: 6

                    Text {
                        text: wpPicker.animate ? "󰐊" : "󰏤"
                        color: wpPicker.animate ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                        font.family: Theme.fontMono
                        font.pixelSize: 13
                    }
                    Text {
                        text: wpPicker.animate ? "Animated" : "Static"
                        color: wpPicker.animate ? Theme.fgPrimaryContainer : Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.Medium
                    }
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: Core.dispatch("wallpaper.toggleAnimate", {})
                }
            }

            // Auto-rotate toggle pill
            Rectangle {
                Layout.preferredHeight: 30
                Layout.preferredWidth: rotTxt.implicitWidth + 20
                radius: wpPicker.autoRotate ? 15 : 9
                color: wpPicker.autoRotate ? Theme.primaryContainer : Theme.surfaceContainerHigh

                Behavior on radius { NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                Text {
                    id: rotTxt
                    anchors.centerIn: parent
                    text: wpPicker.autoRotate ? "󰑖 Rotate On" : "󰑖 Rotate Off"
                    color: wpPicker.autoRotate ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.Medium
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: Core.dispatch("wallpaper.toggleAutoRotate", {})
                }
            }

            // Shuffle button
            Rectangle {
                Layout.preferredHeight: 30
                Layout.preferredWidth: shufTxt.implicitWidth + 18
                radius: 15
                color: shufM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                Text {
                    id: shufTxt
                    anchors.centerIn: parent
                    text: "󰒝 Shuffle"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.Medium
                }

                MouseArea {
                    id: shufM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onEntered: Core.playSound("hover", 0)
                    onClicked: {
                        Core.playSound("tileClick", 0);
                        Core.dispatch("wallpaper.random", {});
                    }
                }
            }

            // Open wallpapers folder button
            Rectangle {
                Layout.preferredHeight: 30
                Layout.preferredWidth: dirRow.implicitWidth + 18
                radius: 15
                color: dirM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                RowLayout {
                    id: dirRow
                    anchors.centerIn: parent
                    spacing: 6

                    VectorIcon {
                        name: "folder"
                        iconSize: 13
                        color: Theme.fgSurface
                    }
                    Text {
                        text: "Folder"
                        color: Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.Medium
                    }
                }

                MouseArea {
                    id: dirM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onEntered: Core.playSound("hover", 0)
                    onClicked: {
                        Core.playSound("tileClick", 0);
                        Core.dispatch("wallpaper.openDir", {});
                        wpPicker.requestClose();
                    }
                }
            }

            // Refresh button
            Rectangle {
                Layout.preferredWidth: 30
                Layout.preferredHeight: 30
                radius: 15
                color: refM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                VectorIcon {
                    anchors.centerIn: parent
                    name: "refresh"
                    iconSize: 14
                    color: Theme.fgSurface
                }

                MouseArea {
                    id: refM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onEntered: Core.playSound("hover", 0)
                    onClicked: {
                        Core.playSound("tileClick", 0);
                        Core.dispatch("wallpaper.refresh", {});
                    }
                }
            }
        }

        // ── Virtualized Thumbnail Grid ──
        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true

            GridView {
                id: grid
                anchors.fill: parent
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                readonly property int cols: Math.max(2, Math.floor(width / 216))
                cellWidth: Math.floor(width / cols)
                cellHeight: Math.round(cellWidth * 0.58)
                model: wpPicker.wallpaperList
                cacheBuffer: 180

                ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

                onContentYChanged: {
                    if (wpPicker.menuOpen) wpPicker.closeContextMenu();
                }

                Keys.onEscapePressed: {
                    if (wpPicker.menuOpen) {
                        wpPicker.closeContextMenu();
                    } else {
                        wpPicker.requestClose();
                    }
                }

                delegate: Item {
                    id: thumbCell
                    required property string modelData
                    readonly property bool isCurrent: wpPicker.currentPath === modelData
                    readonly property bool isVideo: /\.(mp4|m4v|webm|mov|mkv)$/i.test(modelData)
                    readonly property bool isAnim: /\.(gif|webp)$/i.test(modelData) || isVideo
                    readonly property string mediaBadge: {
                        const dot = modelData.lastIndexOf(".");
                        return dot >= 0 ? modelData.slice(dot + 1).toUpperCase() : "ANIM";
                    }
                    width: grid.cellWidth
                    height: grid.cellHeight

                    Rectangle {
                        anchors.fill: parent
                        anchors.margins: 6
                        radius: 14
                        color: Theme.surfaceContainerHigh
                        border.width: thumbCell.isCurrent ? 2 : (tM.containsMouse ? 1 : 0)
                        border.color: thumbCell.isCurrent ? Theme.primary : Theme.outlineVariant
                        scale: tM.pressed ? 0.96 : (tM.containsMouse ? 1.02 : 1.0)
                        clip: true

                        Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                        Behavior on border.color { ColorAnimation { duration: Motion.fast } }

                        ClippingRect {
                            anchors.fill: parent
                            anchors.margins: thumbCell.isCurrent ? 2 : 0
                            radius: thumbCell.isCurrent ? 12 : 14

                            Image {
                                anchors.fill: parent
                                source: thumbCell.isVideo
                                    ? ("image://expressive/file/" + encodeURIComponent(thumbCell.modelData))
                                    : ("file://" + thumbCell.modelData)
                                sourceSize: Qt.size(320, 180)
                                fillMode: Image.PreserveAspectCrop
                                asynchronous: true
                                cache: false
                                smooth: true
                                opacity: status === Image.Ready ? 1.0 : 0.0
                                Behavior on opacity { NumberAnimation { duration: 220; easing.type: Easing.OutCubic } }
                            }

                            // Video / GIF / WebP badge
                            Rectangle {
                                visible: thumbCell.isAnim
                                anchors.top: parent.top
                                anchors.left: parent.left
                                anchors.margins: 8
                                height: 18
                                width: gifBadgeTxt.implicitWidth + 10
                                radius: 6
                                color: Theme.alpha(Theme.surface, 0.78)

                                Text {
                                    id: gifBadgeTxt
                                    anchors.centerIn: parent
                                    text: thumbCell.mediaBadge
                                    color: Theme.primary
                                    font.family: Theme.fontSans
                                    font.pixelSize: 9
                                    font.weight: Font.Bold
                                }
                            }

                            // Bottom filename scrim
                            Rectangle {
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.bottom: parent.bottom
                                height: 26
                                gradient: Gradient {
                                    GradientStop { position: 0.0; color: "transparent" }
                                    GradientStop { position: 1.0; color: Qt.rgba(0, 0, 0, 0.72) }
                                }

                                Text {
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.verticalCenter: parent.verticalCenter
                                    anchors.leftMargin: 8
                                    anchors.rightMargin: 8
                                    text: wpPicker.fileBaseName(thumbCell.modelData)
                                    elide: Text.ElideMiddle
                                    color: "#FFFFFF"
                                    font.family: Theme.fontSans
                                    font.pixelSize: 10
                                    font.weight: Font.Medium
                                }
                            }
                        }

                        // Active check badge
                        Rectangle {
                            visible: thumbCell.isCurrent
                            anchors.top: parent.top
                            anchors.right: parent.right
                            anchors.margins: 8
                            width: 22
                            height: 22
                            radius: 11
                            color: Theme.primary

                            VectorIcon {
                                anchors.centerIn: parent
                                name: "check"
                                iconSize: 12
                                color: Theme.fgPrimary
                            }
                        }

                        MouseArea {
                            id: tM
                            anchors.fill: parent
                            hoverEnabled: true
                            acceptedButtons: Qt.LeftButton | Qt.RightButton
                            cursorShape: Qt.PointingHandCursor
                            onEntered: Core.playSound("hover", 0)
                            onClicked: mouse => {
                                Core.playSound("tileClick", 0);
                                if (mouse.button === Qt.RightButton) {
                                    wpPicker.openTileContextMenu(
                                        tM,
                                        mouse.x,
                                        mouse.y,
                                        thumbCell.modelData,
                                        thumbCell.isCurrent
                                    );
                                } else {
                                    wpPicker.closeContextMenu();
                                    Core.dispatch("wallpaper.apply", { path: thumbCell.modelData });
                                }
                            }
                        }
                    }
                }
            }

            // Empty state
            ColumnLayout {
                anchors.centerIn: parent
                visible: wpPicker.wallpaperList.length === 0
                spacing: 8

                VectorIcon {
                    Layout.alignment: Qt.AlignHCenter
                    name: "wallpaper"
                    iconSize: 28
                    color: Theme.fgSurfaceVariant
                }
                Text {
                    Layout.alignment: Qt.AlignHCenter
                    text: "No wallpapers found"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }
                Text {
                    Layout.alignment: Qt.AlignHCenter
                    text: (Core.config && Core.config.wallpaperDir) ? String(Core.config.wallpaperDir) : "~/Pictures/Wallpapers"
                    color: Theme.alpha(Theme.fgSurfaceVariant, 0.7)
                    font.family: Theme.fontMono
                    font.pixelSize: 11
                }
                Rectangle {
                    Layout.alignment: Qt.AlignHCenter
                    Layout.topMargin: 4
                    Layout.preferredHeight: 30
                    Layout.preferredWidth: emptyDirRow.implicitWidth + 22
                    radius: 15
                    color: emptyDirM.containsMouse ? Theme.primary : Theme.primaryContainer
                    Behavior on color { ColorAnimation { duration: Motion.fast } }

                    RowLayout {
                        id: emptyDirRow
                        anchors.centerIn: parent
                        spacing: 6

                        VectorIcon {
                            name: "folder"
                            iconSize: 13
                            color: emptyDirM.containsMouse ? Theme.fgPrimary : Theme.fgPrimaryContainer
                        }
                        Text {
                            text: "Open folder"
                            color: emptyDirM.containsMouse ? Theme.fgPrimary : Theme.fgPrimaryContainer
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                            font.weight: Font.DemiBold
                        }
                    }

                    MouseArea {
                        id: emptyDirM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onEntered: Core.playSound("hover", 0)
                        onClicked: {
                            Core.playSound("tileClick", 0);
                            Core.dispatch("wallpaper.openDir", {});
                            wpPicker.requestClose();
                        }
                    }
                }
            }
        }
    }

    // ── In-card Floating Context Menu ──
    Item {
        id: wpMenuOverlay
        anchors.fill: parent
        z: 100
        visible: wpPicker.menuOpen

        // Click outside the menu dismisses only the menu (keeps wallpaper picker open)
        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            onClicked: wpPicker.closeContextMenu()
        }

        readonly property real menuW: 214
        readonly property real menuH: Math.max(40, wpMenuCol.implicitHeight + 12)
        readonly property bool openLeft: (wpPicker.menuAnchorX + menuW + 10) > wpPicker.width
        readonly property bool openUp: (wpPicker.menuAnchorY + menuH + 10) > wpPicker.height

        Rectangle {
            id: wpMenuCard
            x: Math.max(10, Math.min(wpPicker.width - width - 10,
                wpMenuOverlay.openLeft ? (wpPicker.menuAnchorX - width) : wpPicker.menuAnchorX))
            y: Math.max(10, Math.min(wpPicker.height - height - 10,
                wpMenuOverlay.openUp ? (wpPicker.menuAnchorY - height) : wpPicker.menuAnchorY))
            width: wpMenuOverlay.menuW
            height: wpMenuOverlay.menuH
            radius: 16
            color: Theme.glassSurfaceHigh
            border.width: 1
            border.color: Theme.glassBorder
            clip: true

            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.AllButtons
            }

            ColumnLayout {
                id: wpMenuCol
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.margins: 6
                spacing: 2

                Repeater {
                    model: wpPicker.menuItems
                    delegate: Item {
                        id: mRow
                        required property var modelData
                        readonly property bool isSep: Boolean(modelData.isSeparator)
                        Layout.fillWidth: true
                        Layout.preferredHeight: isSep ? 9 : 32

                        Rectangle {
                            visible: mRow.isSep
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.leftMargin: 10
                            anchors.rightMargin: 10
                            height: 1
                            color: Theme.glassBorder
                        }

                        Rectangle {
                            visible: !mRow.isSep
                            anchors.fill: parent
                            radius: 10
                            color: mRowM.containsMouse
                                ? Theme.surfaceContainerHighest
                                : Theme.alpha(Theme.surfaceContainerHighest, 0.0)
                            Behavior on color { ColorAnimation { duration: Motion.fast } }

                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 10
                                anchors.rightMargin: 10
                                spacing: 8

                                Text {
                                    Layout.preferredWidth: 16
                                    horizontalAlignment: Text.AlignHCenter
                                    text: String(mRow.modelData.glyph || "")
                                    color: Theme.fgSurfaceVariant
                                    font.family: Theme.fontMono
                                    font.pixelSize: 13
                                }
                                Text {
                                    Layout.fillWidth: true
                                    elide: Text.ElideRight
                                    text: String(mRow.modelData.label || "")
                                    color: Theme.fgSurface
                                    font.family: Theme.fontSans
                                    font.pixelSize: 12
                                    font.weight: Font.Medium
                                }
                            }

                            MouseArea {
                                id: mRowM
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onEntered: Core.playSound("hover", 0)
                                onClicked: wpPicker.triggerMenuAction(mRow.modelData)
                            }
                        }
                    }
                }
            }
        }
    }
}
