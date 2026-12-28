import QtQuick
import QtQuick.Layouts
import ".."
import "../../theme"

ColumnLayout {
    id: root
    spacing: 16

    signal openSysMon()

    readonly property var cfg: Core.config || ({})
    readonly property bool devMode: Boolean(cfg.updatesDevMode)
    readonly property bool autoCompile: Boolean(cfg.updatesAutoCompile)
    readonly property var stats: Core.stats || ({})
    readonly property var sm: Core.sysmon || ({})
    readonly property var deps: Core.deps || ({})
    readonly property var depItems: deps.items || ({})
    readonly property bool canInstallDeps: Boolean(deps.canInstall)
    readonly property string pmLabel: String(deps.packageManager || "")
    readonly property string unsupportedReason: String(deps.unsupportedReason || "")
    readonly property string installingKey: String(deps.installing || "")
    readonly property string installError: String(deps.error || "")
    readonly property string installErrorDep: String(deps.errorDep || "")

    component TogglePill: Rectangle {
        id: tp
        property bool checked: false
        property bool enabled: true
        signal toggled()

        opacity: enabled ? 1.0 : 0.45
        Layout.preferredWidth: 46
        Layout.preferredHeight: 26
        radius: 13
        color: checked ? Theme.primary : Theme.surfaceContainerHighest
        Behavior on color { ColorAnimation { duration: Motion.fast } }

        Rectangle {
            width: 20
            height: 20
            radius: 10
            y: 3
            x: tp.checked ? 23 : 3
            color: tp.checked ? Theme.fgPrimary : Theme.fgSurfaceVariant
            Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 } }
            Behavior on color { ColorAnimation { duration: Motion.fast } }
        }

        MouseArea {
            anchors.fill: parent
            enabled: tp.enabled
            cursorShape: tp.enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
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
            spacing: 10
        }
    }

    component InfoRow: RowLayout {
        property string label: ""
        property string value: ""
        Layout.fillWidth: true
        Text {
            text: label
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 12
        }
        Item { Layout.fillWidth: true }
        Text {
            text: value
            color: Theme.fgSurface
            font.family: Theme.fontMono
            font.pixelSize: 11
            font.weight: Font.Medium
        }
    }

    ColumnLayout {
        spacing: 2
        Text {
            text: "System"
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 22
            font.weight: Font.DemiBold
        }
        Text {
            text: "Shell runtime, memory footprint, and quick diagnostics"
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 12
        }
    }

    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Text {
                text: "expd"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 13
                font.weight: Font.DemiBold
            }
            Item { Layout.fillWidth: true }
            Rectangle {
                Layout.preferredWidth: sysRestartRow.implicitWidth + 20
                Layout.preferredHeight: 28
                radius: 14
                color: sysRestartM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                scale: sysRestartM.pressed ? 0.95 : 1.0
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

                Row {
                    id: sysRestartRow
                    anchors.centerIn: parent
                    spacing: 6
                    VectorIcon {
                        anchors.verticalCenter: parent.verticalCenter
                        name: "refresh"
                        iconSize: 13
                        color: Theme.fgSurface
                    }
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        text: "Restart"
                        color: Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.Medium
                    }
                }

                MouseArea {
                    id: sysRestartM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: Core.restartShell()
                }
            }
        }
        InfoRow { label: "Memory (PSS)"; value: root.stats.pss ? (Number(root.stats.pss).toFixed(1) + " MiB") : "…" }
        InfoRow { label: "Memory (RSS)"; value: root.stats.rss ? (Number(root.stats.rss).toFixed(1) + " MiB") : "…" }
        InfoRow { label: "Mode"; value: Core.sideBySide ? "Side-by-side" : "Standalone" }
        InfoRow { label: "Config path"; value: "~/.config/expd/config.toml" }
    }

    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            Text {
                text: "Updates & Dev Mode"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 13
                font.weight: Font.DemiBold
            }
            Item { Layout.fillWidth: true }
            Rectangle {
                Layout.preferredWidth: pullBuildTxt.implicitWidth + 20
                Layout.preferredHeight: 28
                radius: 14
                color: pullBuildM.containsMouse ? Theme.primary : Theme.primaryContainer
                Text {
                    id: pullBuildTxt
                    anchors.centerIn: parent
                    text: "Pull & Build now"
                    color: pullBuildM.containsMouse ? Theme.fgPrimary : Theme.fgPrimaryContainer
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                }
                MouseArea {
                    id: pullBuildM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        Core.playSound("settingsButton", 0);
                        Core.dispatch("updates.apply", {});
                    }
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            ColumnLayout {
                spacing: 1
                Text {
                    text: "Dev mode (local git repo)"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }
                Text {
                    text: "Use local repo & incremental builds instead of prebuilt release binaries"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }
            Item { Layout.fillWidth: true }
            TogglePill {
                checked: root.devMode
                onToggled: Core.dispatch("config.set", { updatesDevMode: !root.devMode })
            }
        }

        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Theme.alpha(Theme.outlineVariant, 0.3) }

        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            ColumnLayout {
                spacing: 1
                Text {
                    text: "Auto-compile on new commits"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }
                Text {
                    text: "Automatically pull & incrementally build (low CPU/IO priority) when origin/main updates"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }
            Item { Layout.fillWidth: true }
            TogglePill {
                checked: root.autoCompile
                enabled: root.devMode
                onToggled: Core.dispatch("config.set", { updatesAutoCompile: !root.autoCompile })
            }
        }
    }

    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            ColumnLayout {
                spacing: 1
                Text {
                    text: "System Monitor"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }
                Text {
                    text: "Open live CPU, GPU, memory, and network graphs in Quick Settings"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }
            Item { Layout.fillWidth: true }
            Rectangle {
                Layout.preferredHeight: 30
                Layout.preferredWidth: openTxt.implicitWidth + 22
                radius: 15
                color: openM.containsMouse ? Theme.primary : Theme.primaryContainer
                Text {
                    id: openTxt
                    anchors.centerIn: parent
                    text: "Open monitor"
                    color: openM.containsMouse ? Theme.fgPrimary : Theme.fgPrimaryContainer
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                }
                MouseArea {
                    id: openM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onEntered: Core.playSound("hover", 0)
                    onClicked: {
                        Core.playSound("settingsButton", 0);
                        root.openSysMon();
                    }
                }
            }
        }
    }

    // Dependency status overview
    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            Text {
                text: "Dependencies"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 13
                font.weight: Font.DemiBold
            }
            Rectangle {
                visible: root.pmLabel.length > 0
                Layout.preferredHeight: 18
                Layout.preferredWidth: pmTxt.implicitWidth + 12
                radius: 9
                color: Theme.surfaceContainerHigh
                Text {
                    id: pmTxt
                    anchors.centerIn: parent
                    text: root.pmLabel
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontMono
                    font.pixelSize: 9
                    font.weight: Font.Medium
                }
            }
            Item { Layout.fillWidth: true }
            Rectangle {
                Layout.preferredHeight: 26
                Layout.preferredWidth: rfTxt.implicitWidth + 16
                radius: 13
                color: rfM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                Text {
                    id: rfTxt
                    anchors.centerIn: parent
                    text: "Refresh"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                    font.weight: Font.Medium
                }
                MouseArea {
                    id: rfM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onEntered: Core.playSound("hover", 0)
                    onClicked: {
                        Core.playSound("settingsButton", 0);
                        Core.dispatch("deps.refresh", {});
                    }
                }
            }
        }

        Text {
            visible: !root.canInstallDeps && root.unsupportedReason.length > 0
            Layout.fillWidth: true
            text: root.unsupportedReason
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 10
            wrapMode: Text.WordWrap
        }

        Repeater {
            model: [
                { key: "awww", pkgs: ["awww"], name: "awww", role: "Low-RAM animated wallpaper backend" },
                { key: "wfRecorder", pkgs: ["wf-recorder"], name: "wf-recorder", role: "Screen recording" },
                { key: "goa", pkgs: ["gnome-online-accounts", "gnome-online-accounts-gtk"], name: "gnome-online-accounts(-gtk)", role: "Google Calendar sync" }
            ]
            delegate: ColumnLayout {
                required property var modelData
                readonly property var info: root.depItems[modelData.key] || ({})
                readonly property bool ok: Boolean(root.deps[modelData.key])
                readonly property bool supported: info.supported === undefined ? true : Boolean(info.supported)
                readonly property string hint: String(info.hint || "")
                readonly property bool isInst: root.installingKey === modelData.key || modelData.pkgs.indexOf(root.installingKey) !== -1
                readonly property bool hasRowErr: root.installError.length > 0 && (root.installErrorDep === modelData.key || modelData.pkgs.indexOf(root.installErrorDep) !== -1)
                Layout.fillWidth: true
                spacing: 2

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8
                    Rectangle { width: 8; height: 8; radius: 4; color: ok ? "#52D874" : Theme.outlineVariant }
                    Text { text: modelData.name; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 11; font.weight: Font.Medium }
                    Text { text: modelData.role; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
                    Item { Layout.fillWidth: true }
                    Text { visible: ok; text: "Installed"; color: "#52D874"; font.family: Theme.fontSans; font.pixelSize: 10; font.weight: Font.DemiBold }
                    Rectangle {
                        visible: !ok && root.canInstallDeps && supported
                        Layout.preferredHeight: 24; Layout.preferredWidth: depBtnRow.implicitWidth + 16; radius: 12
                        color: isInst ? Theme.surfaceContainerHighest : (depInstM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                        border.width: 1
                        border.color: Theme.alpha(Theme.outlineVariant, 0.45)
                        opacity: (root.installingKey.length > 0 && !isInst) ? 0.5 : 1.0
                        Behavior on color { ColorAnimation { duration: Motion.fast } }
                        RowLayout {
                            id: depBtnRow
                            anchors.centerIn: parent
                            spacing: 5
                            Canvas {
                                id: depSpin
                                visible: isInst
                                Layout.preferredWidth: 11
                                Layout.preferredHeight: 11
                                property color col: Theme.primary
                                onColChanged: requestPaint()
                                onVisibleChanged: if (visible) requestPaint()
                                Component.onCompleted: requestPaint()
                                onPaint: {
                                    const ctx = getContext("2d");
                                    ctx.clearRect(0, 0, width, height);
                                    ctx.strokeStyle = col;
                                    ctx.lineWidth = 1.6;
                                    ctx.lineCap = "round";
                                    ctx.beginPath();
                                    ctx.arc(width / 2, height / 2, 3.8, 0, Math.PI * 1.45, false);
                                    ctx.stroke();
                                }
                                RotationAnimation on rotation {
                                    from: 0; to: 360; duration: 850
                                    loops: Animation.Infinite
                                    running: depSpin.visible
                                }
                            }
                            Text {
                                text: isInst ? "Installing…" : "Install"
                                color: Theme.fgSurface
                                font.family: Theme.fontSans; font.pixelSize: 10; font.weight: Font.Medium
                            }
                        }
                        MouseArea {
                            id: depInstM
                            anchors.fill: parent; hoverEnabled: true
                            enabled: root.installingKey.length === 0
                            cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                            onEntered: Core.playSound("hover", 0)
                            onClicked: {
                                Core.playSound("settingsButton", 0);
                                Core.dispatch("deps.install", { ids: [modelData.key] });
                            }
                        }
                    }
                    Text {
                        visible: !ok && (!root.canInstallDeps || !supported)
                        text: !supported ? "Manual" : "Not installed"
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 10
                        font.weight: Font.Medium
                    }
                }

                Text {
                    visible: (!ok && (hasRowErr || (!supported && hint.length > 0)))
                        || (ok && modelData.key === "goa" && !Boolean(root.deps.goaGtk))
                    Layout.fillWidth: true
                    Layout.leftMargin: 16
                    text: hasRowErr
                        ? root.installError
                        : (ok && modelData.key === "goa" && !Boolean(root.deps.goaGtk)
                            ? "Daemon installed; install gnome-online-accounts-gtk for a standalone accounts window."
                            : hint)
                    color: hasRowErr ? Theme.error : Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                    wrapMode: Text.WordWrap
                }
            }
        }

        Text {
            visible: root.installError.length > 0 && root.installErrorDep.length === 0
            Layout.fillWidth: true
            text: root.installError
            color: Theme.error
            font.family: Theme.fontSans
            font.pixelSize: 10
            wrapMode: Text.WordWrap
        }
    }
}
