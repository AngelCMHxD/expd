import QtQuick
import QtQuick.Layouts
import "../../theme"
import "../../services"

ColumnLayout {
    id: soundPage
    Layout.fillWidth: true
    spacing: 12

    // Incremental ListModel for per-app audio streams so dragging a slider never recreates delegates
    ListModel {
        id: audioAppsModel
    }

    function syncAudioAppsModel() {
        const list = (SystemStatus.audioApps || []).slice(0, 6);
        const nextIds = new Set(list.map(a => a.id));

        for (let i = audioAppsModel.count - 1; i >= 0; i--) {
            if (!nextIds.has(audioAppsModel.get(i).streamId)) {
                audioAppsModel.remove(i);
            }
        }

        for (let target = 0; target < list.length; target++) {
            const a = list[target];
            let cur = -1;
            for (let j = target; j < audioAppsModel.count; j++) {
                if (audioAppsModel.get(j).streamId === a.id) {
                    cur = j;
                    break;
                }
            }
            if (cur === -1) {
                audioAppsModel.insert(target, {
                    streamId: a.id,
                    name: a.name || "Audio stream",
                    media: a.media || "",
                    muted: Boolean(a.muted),
                    volume: Number(a.volume || 0)
                });
            } else {
                if (cur !== target) audioAppsModel.move(cur, target, 1);
                const row = audioAppsModel.get(target);
                if (row.name !== (a.name || "Audio stream")) audioAppsModel.setProperty(target, "name", a.name || "Audio stream");
                if (row.media !== (a.media || "")) audioAppsModel.setProperty(target, "media", a.media || "");
                if (row.muted !== Boolean(a.muted)) audioAppsModel.setProperty(target, "muted", Boolean(a.muted));
                if (Math.abs(row.volume - Number(a.volume || 0)) > 0.002) {
                    audioAppsModel.setProperty(target, "volume", Number(a.volume || 0));
                }
            }
        }
    }

    Connections {
        target: SystemStatus
        function onAudioAppsChanged() {
            soundPage.syncAudioAppsModel();
        }
    }

    // Master Output Volume + side mute button
    ColumnLayout {
        Layout.fillWidth: true
        spacing: 4

        RowLayout {
            Layout.fillWidth: true
            Text {
                text: "Output volume"
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 11
                font.weight: Font.Medium
            }
            Item { Layout.fillWidth: true }
            Text {
                text: SystemStatus.muted ? "Muted" : (Math.round(SystemStatus.volume * 100) + "%")
                color: SystemStatus.muted ? Theme.error : Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 11
                font.weight: Font.DemiBold
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            A17Slider {
                icon: SystemStatus.muted ? "󰖁" : (SystemStatus.volume > 0.5 ? "󰕾" : "󰖀")
                value: SystemStatus.volume
                muted: SystemStatus.muted
                onValueEdited: v => SystemStatus.setVolume(v)
            }

            Rectangle {
                Layout.preferredWidth: 34
                Layout.preferredHeight: 34
                radius: 17
                color: SystemStatus.muted
                    ? Theme.error
                    : (outMuteM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                scale: outMuteM.pressed ? 0.9 : 1.0
                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                Text {
                    anchors.centerIn: parent
                    text: SystemStatus.muted ? "󰖁" : "󰕾"
                    color: SystemStatus.muted ? Theme.fgError : Theme.fgSurface
                    font.family: Theme.fontMono
                    font.pixelSize: 16
                }

                MouseArea {
                    id: outMuteM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: SystemStatus.toggleMute()
                }
            }
        }
    }

    // Microphone Input Volume + side mute button
    ColumnLayout {
        Layout.fillWidth: true
        spacing: 4

        RowLayout {
            Layout.fillWidth: true
            Text {
                text: "Microphone"
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 11
                font.weight: Font.Medium
            }
            Item { Layout.fillWidth: true }
            Text {
                text: SystemStatus.micMuted ? "Muted" : (Math.round(SystemStatus.micVolume * 100) + "%")
                color: SystemStatus.micMuted ? Theme.error : Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 11
                font.weight: Font.DemiBold
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            A17Slider {
                icon: SystemStatus.micMuted ? "󰍭" : "󰍬"
                value: SystemStatus.micVolume
                muted: SystemStatus.micMuted
                onValueEdited: v => SystemStatus.setMicVolume(v)
            }

            Rectangle {
                Layout.preferredWidth: 34
                Layout.preferredHeight: 34
                radius: 17
                color: SystemStatus.micMuted
                    ? Theme.error
                    : (micMuteM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                scale: micMuteM.pressed ? 0.9 : 1.0
                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                Text {
                    anchors.centerIn: parent
                    text: SystemStatus.micMuted ? "󰍭" : "󰍬"
                    color: SystemStatus.micMuted ? Theme.fgError : Theme.fgSurface
                    font.family: Theme.fontMono
                    font.pixelSize: 16
                }

                MouseArea {
                    id: micMuteM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: SystemStatus.toggleMicMute()
                }
            }
        }
    }

    // Per-App Audio Streams (backed by incremental ListModel so dragging never breaks)
    ColumnLayout {
        visible: audioAppsModel.count > 0
        Layout.fillWidth: true
        spacing: 8

        Text {
            text: "Apps"
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 11
            font.weight: Font.DemiBold
        }

        Repeater {
            model: audioAppsModel

            delegate: ColumnLayout {
                id: appAudioRow
                required property int streamId
                required property string name
                required property string media
                required property bool muted
                required property real volume

                Layout.fillWidth: true
                spacing: 4

                RowLayout {
                    Layout.fillWidth: true
                    Text {
                        Layout.fillWidth: true
                        elide: Text.ElideRight
                        text: appAudioRow.media ? (appAudioRow.name + " · " + appAudioRow.media) : appAudioRow.name
                        color: Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.Medium
                    }
                    Text {
                        text: appAudioRow.muted ? "Muted" : (Math.round(appAudioRow.volume * 100) + "%")
                        color: appAudioRow.muted ? Theme.error : Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 10
                        font.weight: Font.DemiBold
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8

                    A17Slider {
                        icon: appAudioRow.muted ? "󰖁" : "󰎆"
                        value: Math.min(1.0, appAudioRow.volume)
                        muted: appAudioRow.muted
                        onValueEdited: v => SystemStatus.setAppVolume(appAudioRow.streamId, v)
                    }

                    Rectangle {
                        Layout.preferredWidth: 34
                        Layout.preferredHeight: 34
                        radius: 17
                        color: appAudioRow.muted
                            ? Theme.error
                            : (appMuteM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                        scale: appMuteM.pressed ? 0.9 : 1.0
                        Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                        Behavior on color { ColorAnimation { duration: Motion.fast } }

                        Text {
                            anchors.centerIn: parent
                            text: appAudioRow.muted ? "󰖁" : "󰕾"
                            color: appAudioRow.muted ? Theme.fgError : Theme.fgSurface
                            font.family: Theme.fontMono
                            font.pixelSize: 15
                        }

                        MouseArea {
                            id: appMuteM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: SystemStatus.toggleAppMute(appAudioRow.streamId)
                        }
                    }
                }
            }
        }
    }

    // Output Device Picker
    ColumnLayout {
        visible: SystemStatus.audioSinks.length > 0
        Layout.fillWidth: true
        spacing: 4

        Text {
            text: "Output device"
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 11
            font.weight: Font.DemiBold
        }

        Column {
            Layout.fillWidth: true
            spacing: 3

            Repeater {
                id: sinkRepeater
                model: SystemStatus.audioSinks

                delegate: Rectangle {
                    required property var modelData
                    required property int index
                    readonly property bool isFirst: index === 0
                    readonly property bool isLast: index === sinkRepeater.count - 1

                    width: parent.width
                    height: 44
                    topLeftRadius: modelData.isDefault ? 22 : (isFirst ? 18 : 6)
                    topRightRadius: modelData.isDefault ? 22 : (isFirst ? 18 : 6)
                    bottomLeftRadius: modelData.isDefault ? 22 : (isLast ? 18 : 6)
                    bottomRightRadius: modelData.isDefault ? 22 : (isLast ? 18 : 6)

                    color: modelData.isDefault
                        ? Theme.primaryContainer
                        : (sinkM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                    Behavior on color { ColorAnimation { duration: Motion.fast } }

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 14
                        anchors.rightMargin: 14
                        spacing: 10

                        Text {
                            text: modelData.isDefault ? "󰕾" : "󰓃"
                            color: modelData.isDefault ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                            font.family: Theme.fontMono
                            font.pixelSize: 15
                        }

                        Text {
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                            text: modelData.description
                            color: modelData.isDefault ? Theme.fgPrimaryContainer : Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 12
                            font.weight: modelData.isDefault ? Font.DemiBold : Font.Normal
                        }

                        Text {
                            visible: modelData.isDefault
                            text: "󰄬"
                            color: Theme.fgPrimaryContainer
                            font.family: Theme.fontMono
                            font.pixelSize: 14
                        }
                    }

                    MouseArea {
                        id: sinkM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: SystemStatus.setDefaultSink(modelData.name)
                    }
                }
            }
        }
    }

    // Input Device Picker
    ColumnLayout {
        visible: SystemStatus.audioSources.length > 0
        Layout.fillWidth: true
        spacing: 4

        Text {
            text: "Input device"
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 11
            font.weight: Font.DemiBold
        }

        Column {
            Layout.fillWidth: true
            spacing: 3

            Repeater {
                id: srcRepeater
                model: SystemStatus.audioSources

                delegate: Rectangle {
                    required property var modelData
                    required property int index
                    readonly property bool isFirst: index === 0
                    readonly property bool isLast: index === srcRepeater.count - 1

                    width: parent.width
                    height: 44
                    topLeftRadius: modelData.isDefault ? 22 : (isFirst ? 18 : 6)
                    topRightRadius: modelData.isDefault ? 22 : (isFirst ? 18 : 6)
                    bottomLeftRadius: modelData.isDefault ? 22 : (isLast ? 18 : 6)
                    bottomRightRadius: modelData.isDefault ? 22 : (isLast ? 18 : 6)

                    color: modelData.isDefault
                        ? Theme.primaryContainer
                        : (srcM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                    Behavior on color { ColorAnimation { duration: Motion.fast } }

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 14
                        anchors.rightMargin: 14
                        spacing: 10

                        Text {
                            text: "󰍬"
                            color: modelData.isDefault ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                            font.family: Theme.fontMono
                            font.pixelSize: 15
                        }

                        Text {
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                            text: modelData.description
                            color: modelData.isDefault ? Theme.fgPrimaryContainer : Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 12
                            font.weight: modelData.isDefault ? Font.DemiBold : Font.Normal
                        }

                        Text {
                            visible: modelData.isDefault
                            text: "󰄬"
                            color: Theme.fgPrimaryContainer
                            font.family: Theme.fontMono
                            font.pixelSize: 14
                        }
                    }

                    MouseArea {
                        id: srcM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: SystemStatus.setDefaultSource(modelData.name)
                    }
                }
            }
        }
    }
}
