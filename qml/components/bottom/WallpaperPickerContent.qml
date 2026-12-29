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

    readonly property var wp: Core.wallpaper || ({})
    readonly property string currentPath: String(wp.current || "")
    readonly property var wallpaperList: wp.wallpapers || []
    readonly property bool hasAwww: Boolean(wp.hasAwww)
    readonly property bool useAwww: Boolean(wp.useAwww)
    readonly property bool animate: wp.animate !== undefined ? Boolean(wp.animate) : true
    readonly property bool autoRotate: Boolean(wp.autoRotate)

    function focusView() {
        grid.forceActiveFocus();
    }

    function fileBaseName(path) {
        if (!path) return "";
        const slash = path.lastIndexOf("/");
        return slash >= 0 ? path.slice(slash + 1) : path;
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

                Keys.onEscapePressed: wpPicker.requestClose()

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
                            cursorShape: Qt.PointingHandCursor
                            onEntered: Core.playSound("hover", 0)
                            onClicked: {
                                Core.playSound("tileClick", 0);
                                Core.dispatch("wallpaper.apply", { path: thumbCell.modelData });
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
            }
        }
    }
}
