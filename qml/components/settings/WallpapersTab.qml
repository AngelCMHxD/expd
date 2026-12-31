import QtQuick
import QtQuick.Layouts
import ".."
import "../../theme"

ColumnLayout {
    id: root
    spacing: 16

    signal openPicker()

    readonly property var wp: Core.wallpaper || ({})
    readonly property var cfg: Core.config || ({})
    readonly property var deps: Core.deps || ({})
    readonly property var awwwDepInfo: (deps.items && deps.items.awww) ? deps.items.awww : ({})
    readonly property bool canInstallAwww: Boolean(deps.canInstall) && Boolean(awwwDepInfo.supported)
    readonly property bool installingAwww: String(deps.installing || "") === "awww"
    readonly property string awwwError: (String(deps.errorDep || "") === "awww") ? String(deps.error || "") : ""
    readonly property string currentPath: String(wp.current || "")
    readonly property bool hasAwww: Boolean(wp.hasAwww)
    readonly property bool useAwww: Boolean(wp.useAwww)
    readonly property bool autoRotate: Boolean(wp.autoRotate)
    readonly property string wallpaperDir: String(cfg.wallpaperDir || "~/Pictures/Wallpapers")
    readonly property string rotateOrder: String(cfg.rotateOrder || "random")
    readonly property int rotateIntervalSec: Number(cfg.rotateIntervalSec || 300)
    readonly property string colorScheme: String(cfg.colorScheme || "scheme-vibrant")
    readonly property string wallpaperTransition: String(cfg.wallpaperTransition || "grow")

    Component.onCompleted: Core.dispatch("deps.refresh", {})

    component TogglePill: Rectangle {
        id: tp
        property bool checked: false
        property bool enabledPill: true
        signal toggled()
        Layout.preferredWidth: 46
        Layout.preferredHeight: 26
        radius: 13
        opacity: enabledPill ? 1.0 : 0.45
        color: checked ? Theme.primary : Theme.surfaceContainerHighest
        Behavior on color { ColorAnimation { duration: Motion.fast } }
        Rectangle {
            width: 20; height: 20; radius: 10; y: 3
            x: tp.checked ? 23 : 3
            color: tp.checked ? Theme.fgPrimary : Theme.fgSurfaceVariant
            Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 } }
        }
        MouseArea {
            anchors.fill: parent
            enabled: tp.enabledPill
            cursorShape: tp.enabledPill ? Qt.PointingHandCursor : Qt.ArrowCursor
            onClicked: {
                const next = !tp.checked;
                tp.toggled();
                Core.playSound("toggleSwitch", next ? 1.0 : 0.0);
            }
        }
    }

    component SettingCard: Rectangle {
        default property alias body: col.data
        Layout.fillWidth: true
        radius: 18
        color: Theme.surfaceContainerLow
        border.width: 1
        border.color: Theme.alpha(Theme.outlineVariant, 0.35)
        implicitHeight: col.implicitHeight + 28
        clip: true
        Behavior on implicitHeight { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }
        ColumnLayout {
            id: col
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 14
            spacing: 12
        }
    }

    ColumnLayout {
        spacing: 2
        Text {
            text: "Wallpapers"
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 22
            font.weight: Font.DemiBold
        }
        Text {
            text: "Background rendering, directory, and automatic rotation"
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 12
        }
    }

    // Master feature toggle
    SettingCard {
        id: wpMasterCard
        readonly property bool featureOn: !Core.config || Core.config.featureWallpapers !== false
        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1
                Text { text: "Enable Wallpapers"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 13; font.weight: Font.DemiBold }
                Text { text: wpMasterCard.featureOn ? "Wallpaper layers, video playback, and rotation are active" : "Wallpaper surfaces and auto-rotation are stopped"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
            }
            TogglePill {
                checked: wpMasterCard.featureOn
                onToggled: Core.dispatch("features.set", { id: "wallpapers", enabled: !wpMasterCard.featureOn })
            }
        }
    }

    // Current wallpaper preview
    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            spacing: 14

            ClippingRect {
                Layout.preferredWidth: 160
                Layout.preferredHeight: 92
                radius: 12
                color: Theme.surfaceContainerHigh

                Image {
                    anchors.fill: parent
                    visible: root.currentPath.length > 0
                    source: root.currentPath.length > 0
                        ? (/\.(mp4|m4v|webm|mov|mkv)$/i.test(root.currentPath)
                            ? ("image://expressive/file/" + encodeURIComponent(root.currentPath))
                            : ("file://" + root.currentPath))
                        : ""
                    sourceSize: Qt.size(320, 184)
                    fillMode: Image.PreserveAspectCrop
                    asynchronous: true
                    cache: false
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 8

                Text {
                    Layout.fillWidth: true
                    text: root.currentPath.length > 0
                        ? root.currentPath.slice(root.currentPath.lastIndexOf("/") + 1)
                        : "No wallpaper selected"
                    elide: Text.ElideMiddle
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.DemiBold
                }

                RowLayout {
                    spacing: 8
                    Rectangle {
                        Layout.preferredHeight: 30
                        Layout.preferredWidth: pickTxt.implicitWidth + 22
                        radius: 15
                        color: pickM.containsMouse ? Theme.primary : Theme.primaryContainer
                        Text {
                            id: pickTxt
                            anchors.centerIn: parent
                            text: "Open picker"
                            color: pickM.containsMouse ? Theme.fgPrimary : Theme.fgPrimaryContainer
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                            font.weight: Font.DemiBold
                        }
                        MouseArea {
                            id: pickM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.openPicker()
                        }
                    }

                    Rectangle {
                        Layout.preferredHeight: 30
                        Layout.preferredWidth: rndTxt.implicitWidth + 18
                        radius: 15
                        color: rndM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                        Text {
                            id: rndTxt
                            anchors.centerIn: parent
                            text: "Shuffle"
                            color: Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                            font.weight: Font.Medium
                        }
                        MouseArea {
                            id: rndM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: Core.dispatch("wallpaper.random", {})
                        }
                    }
                }
            }
        }
    }

    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            ColumnLayout {
                spacing: 1
                Text {
                    text: "Auto-rotate wallpapers"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }
                Text {
                    text: "Cycle every " + Math.round(root.rotateIntervalSec / 60) + " min (" + root.rotateOrder + ")"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }
            Item { Layout.fillWidth: true }
            TogglePill {
                checked: root.autoRotate
                onToggled: Core.dispatch("wallpaper.toggleAutoRotate", {})
            }
        }

        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Theme.alpha(Theme.outlineVariant, 0.3) }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            Text {
                text: "Rotation order"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
            }
            Item { Layout.fillWidth: true }
            Repeater {
                model: ["random", "alphabetical"]
                delegate: Rectangle {
                    required property string modelData
                    readonly property bool sel: root.rotateOrder === modelData
                    Layout.preferredHeight: 28
                    Layout.preferredWidth: ordTxt.implicitWidth + 20
                    radius: 14
                    color: sel ? Theme.primaryContainer : Theme.surfaceContainerHigh
                    Text {
                        id: ordTxt
                        anchors.centerIn: parent
                        text: modelData === "random" ? "Random" : "Alphabetical"
                        color: sel ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: sel ? Font.DemiBold : Font.Medium
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Core.dispatch("config.set", { rotateOrder: modelData })
                    }
                }
            }
        }

        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Theme.alpha(Theme.outlineVariant, 0.3) }

        RowLayout {
            Layout.fillWidth: true
            spacing: 6
            Text { text: "Rotation interval"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 12 }
            Item { Layout.fillWidth: true }
            Repeater {
                model: [{ l: "1m", s: 60 }, { l: "5m", s: 300 }, { l: "15m", s: 900 }, { l: "30m", s: 1800 }, { l: "1h", s: 3600 }]
                delegate: Rectangle {
                    required property var modelData
                    readonly property bool sel: root.rotateIntervalSec === modelData.s
                    Layout.preferredHeight: 26; Layout.preferredWidth: ivTxt.implicitWidth + 14; radius: 13
                    color: sel ? Theme.primaryContainer : Theme.surfaceContainerHigh
                    Text { id: ivTxt; anchors.centerIn: parent; text: modelData.l; color: sel ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 10; font.weight: sel ? Font.DemiBold : Font.Medium }
                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: Core.dispatch("config.set", { rotateIntervalSec: modelData.s }) }
                }
            }
        }

        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Theme.alpha(Theme.outlineVariant, 0.3) }

        RowLayout {
            Layout.fillWidth: true
            spacing: 10
            Text { Layout.preferredWidth: 108; text: "Wallpapers folder"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 12 }
            Rectangle {
                Layout.fillWidth: true; Layout.preferredHeight: 34; radius: 10
                color: Theme.surfaceContainerHigh
                border.width: wpDirIn.activeFocus ? 1.5 : 1
                border.color: wpDirIn.activeFocus ? Theme.primary : Theme.alpha(Theme.outlineVariant, 0.4)
                TextInput {
                    id: wpDirIn
                    anchors.fill: parent; anchors.leftMargin: 10; anchors.rightMargin: 10
                    verticalAlignment: TextInput.AlignVCenter
                    color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 11
                    text: root.wallpaperDir
                    onAccepted: Core.dispatch("config.set", { wallpaperDir: text })
                }
            }
            Rectangle {
                Layout.preferredHeight: 34; Layout.preferredWidth: 64; radius: 10
                color: wpSvM.containsMouse ? Theme.primary : Theme.primaryContainer
                Text { anchors.centerIn: parent; text: "Save"; color: wpSvM.containsMouse ? Theme.fgPrimary : Theme.fgPrimaryContainer; font.family: Theme.fontSans; font.pixelSize: 11; font.weight: Font.DemiBold }
                MouseArea { id: wpSvM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: Core.dispatch("config.set", { wallpaperDir: wpDirIn.text }) }
            }
            Rectangle {
                Layout.preferredHeight: 34; Layout.preferredWidth: 34; radius: 10
                color: wpOpenDirM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                VectorIcon { anchors.centerIn: parent; name: "folder"; iconSize: 15; color: Theme.fgSurface }
                MouseArea { id: wpOpenDirM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: Core.dispatch("wallpaper.openDir", {}) }
            }
        }
    }

    // Matugen color scheme selector
    SettingCard {
        ColumnLayout {
            spacing: 1
            Text { text: "Color scheme"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 13; font.weight: Font.DemiBold }
            Text { text: "Matugen palette generation style"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
        }

        Flow {
            Layout.fillWidth: true
            spacing: 8
            Repeater {
                model: [
                    { id: "scheme-tonal-spot", label: "Tonal Spot" },
                    { id: "scheme-expressive", label: "Expressive" },
                    { id: "scheme-vibrant", label: "Vibrant" },
                    { id: "scheme-fidelity", label: "Fidelity" },
                    { id: "scheme-content", label: "Content" },
                    { id: "scheme-fruit-salad", label: "Fruit Salad" },
                    { id: "scheme-rainbow", label: "Rainbow" },
                    { id: "scheme-neutral", label: "Neutral" },
                    { id: "scheme-monochrome", label: "Monochrome" }
                ]
                delegate: Rectangle {
                    required property var modelData
                    readonly property bool sel: root.colorScheme === modelData.id
                    height: 30; width: schTxt.implicitWidth + 20; radius: 15
                    color: sel ? Theme.primaryContainer : Theme.surfaceContainerHigh
                    border.width: sel ? 1 : 0
                    border.color: Theme.alpha(Theme.primary, 0.45)
                    Text { id: schTxt; anchors.centerIn: parent; text: modelData.label; color: sel ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11; font.weight: sel ? Font.DemiBold : Font.Medium }
                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: Core.dispatch("config.set", { colorScheme: modelData.id }) }
                }
            }
        }
    }

    SettingCard {
        ColumnLayout {
            spacing: 1
            Text { text: "Transition"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 13; font.weight: Font.DemiBold }
            Text {
                text: "Animation used when switching wallpapers"
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 11
            }
        }

        Flow {
            Layout.fillWidth: true
            spacing: 8
            Repeater {
                model: (root.hasAwww && root.useAwww)
                    ? [
                        { id: "grow", label: "Grow" },
                        { id: "outer", label: "Outer" },
                        { id: "any", label: "Any" },
                        { id: "fade", label: "Fade" },
                        { id: "wipe", label: "Wipe" },
                        { id: "wave", label: "Wave" },
                        { id: "left", label: "Left" },
                        { id: "right", label: "Right" },
                        { id: "top", label: "Top" },
                        { id: "bottom", label: "Bottom" },
                        { id: "random", label: "Random" },
                        { id: "none", label: "None" }
                    ]
                    : [
                        { id: "grow", label: "Grow" },
                        { id: "outer", label: "Outer" },
                        { id: "fade", label: "Fade" },
                        { id: "wipe", label: "Wipe" },
                        { id: "slide", label: "Slide" },
                        { id: "left", label: "Left" },
                        { id: "right", label: "Right" },
                        { id: "top", label: "Top" },
                        { id: "bottom", label: "Bottom" },
                        { id: "random", label: "Random" },
                        { id: "none", label: "None" }
                    ]
                delegate: Rectangle {
                    required property var modelData
                    readonly property bool sel: root.wallpaperTransition === modelData.id
                    height: 30; width: txTxt.implicitWidth + 20; radius: 15
                    color: sel ? Theme.primaryContainer : Theme.surfaceContainerHigh
                    border.width: sel ? 1 : 0
                    border.color: Theme.alpha(Theme.primary, 0.45)
                    Text { id: txTxt; anchors.centerIn: parent; text: modelData.label; color: sel ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11; font.weight: sel ? Font.DemiBold : Font.Medium }
                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: Core.dispatch("config.set", { wallpaperTransition: modelData.id }) }
                }
            }
        }
    }

    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1
                Text {
                    text: "Use awww daemon"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }
                Text {
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: root.hasAwww
                        ? "Lower RAM for large animated GIFs/WebPs (off uses built-in renderer)"
                        : "Optional low-RAM backend for large animated GIFs/WebPs"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
                Text {
                    Layout.fillWidth: true
                    visible: !root.hasAwww && (root.awwwError.length > 0 || (!root.canInstallAwww && Boolean(root.awwwDepInfo.hint)))
                    wrapMode: Text.WordWrap
                    text: root.awwwError.length > 0
                        ? root.awwwError
                        : String(root.awwwDepInfo.hint || "").replace(/`/g, "")
                    color: root.awwwError.length > 0 ? Theme.error : Theme.alpha(Theme.fgSurfaceVariant, 0.8)
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                }
            }

            // Compact neutral install pill when optional `awww` isn't installed
            Rectangle {
                visible: !root.hasAwww && root.canInstallAwww
                Layout.preferredHeight: 28
                Layout.preferredWidth: awwwBtnRow.implicitWidth + 18
                radius: 14
                opacity: (String(root.deps.installing || "").length > 0 && !root.installingAwww) ? 0.5 : 1.0
                color: root.installingAwww
                    ? Theme.surfaceContainerHighest
                    : (awwwInstM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                border.width: 1
                border.color: Theme.alpha(Theme.outlineVariant, 0.45)
                scale: (!root.installingAwww && awwwInstM.pressed) ? 0.95 : 1.0
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

                RowLayout {
                    id: awwwBtnRow
                    anchors.centerIn: parent
                    spacing: 5

                    Canvas {
                        id: awwwSpin
                        visible: root.installingAwww
                        Layout.preferredWidth: 12
                        Layout.preferredHeight: 12
                        property color col: Theme.primary
                        onColChanged: requestPaint()
                        onVisibleChanged: if (visible) requestPaint()
                        Component.onCompleted: requestPaint()
                        onPaint: {
                            const ctx = getContext("2d");
                            ctx.clearRect(0, 0, width, height);
                            ctx.strokeStyle = col;
                            ctx.lineWidth = 1.8;
                            ctx.lineCap = "round";
                            ctx.beginPath();
                            ctx.arc(width / 2, height / 2, 4.2, 0, Math.PI * 1.45, false);
                            ctx.stroke();
                        }
                        RotationAnimation on rotation {
                            from: 0; to: 360; duration: 850
                            loops: Animation.Infinite
                            running: awwwSpin.visible
                        }
                    }

                    Text {
                        text: root.installingAwww ? "Installing…" : "Install"
                        color: Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.Medium
                    }
                }

                MouseArea {
                    id: awwwInstM
                    anchors.fill: parent
                    hoverEnabled: true
                    enabled: String(root.deps.installing || "").length === 0
                    cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                    onClicked: Core.dispatch("deps.install", { ids: ["awww"] })
                }
            }

            TogglePill {
                visible: root.hasAwww
                enabledPill: root.hasAwww
                checked: root.hasAwww && root.useAwww
                onToggled: Core.dispatch("wallpaper.toggleAwww", {})
            }
        }
    }
}
