import QtQuick
import QtQuick.Layouts
import "../../theme"

// Lazily mounts a plugin's `slots.settings` QML entry with full `PluginApi` (including `api.pipewire`).
// Unloads immediately when `active` becomes false so any live PipeWire VU meters are destroyed.
Item {
    id: root

    required property string pluginId
    property bool active: false

    implicitHeight: active ? Math.max(80, loader.item ? loader.item.implicitHeight : (errBox.visible ? errBox.implicitHeight : 80)) : 0
    Layout.fillWidth: true
    Layout.preferredHeight: implicitHeight
    visible: active

    property string _loadError: ""
    property string _loadedSource: ""

    PluginHost {
        id: host
        pluginId: root.pluginId
        slotId: "settings"
        slotType: "settings"
    }

    function syncSource() {
        if (!root.active || !host.isAvailable || host.settingsUrl.length === 0) {
            if (root._loadedSource.length > 0 || loader.source.toString().length > 0) {
                loader.source = "";
                root._loadedSource = "";
            }
            host._cleanupMeters();
            root._loadError = "";
            return;
        }
        const nextSource = host.settingsUrl + "?r=" + host.reloadSeq;
        if (nextSource === root._loadedSource) return;
        loader.source = "";
        host._cleanupMeters();
        root._loadError = "";
        root._loadedSource = nextSource;
        loader.setSource(nextSource, { api: host.api });
    }

    onActiveChanged: syncSource()
    onPluginIdChanged: syncSource()

    Connections {
        target: host
        function onSettingsUrlChanged() { root.syncSource(); }
        function onReloadSeqChanged() { root.syncSource(); }
        function onIsAvailableChanged() { root.syncSource(); }
    }

    Component.onCompleted: syncSource()

    Loader {
        id: loader
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        onStatusChanged: {
            if (status === Loader.Error) {
                root._loadError = sourceComponent ? sourceComponent.errorString() : "Failed to load plugin settings";
                console.warn("Plugin settings load failed (" + root.pluginId + "):", root._loadError);
            }
        }
    }

    Rectangle {
        id: errBox
        visible: root.active && loader.status === Loader.Error
        anchors.left: parent.left
        anchors.right: parent.right
        implicitHeight: errTxt.implicitHeight + 24
        radius: 16
        color: Theme.alpha(Theme.error, 0.14)
        border.width: 1
        border.color: Theme.alpha(Theme.error, 0.45)

        Text {
            id: errTxt
            anchors.fill: parent
            anchors.margins: 12
            wrapMode: Text.WordWrap
            text: "Plugin settings error (" + root.pluginId + "): " + root._loadError
            color: Theme.error
            font.family: Theme.fontMono
            font.pixelSize: 11
        }
    }
}
