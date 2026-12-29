import QtQuick
import QtQuick.Layouts
import "../../theme"

// Lazily mounts a plugin's Quick Settings `menuEntry` QML subpage with full `PluginApi`.
// Unloads immediately when `active` becomes false so any live PipeWire VU meters stop cleanly.
Item {
    id: root

    required property string slotRef
    property bool active: false

    readonly property var parsed: {
        const s = String(slotRef || "");
        if (!s.startsWith("plugin:")) return { pluginId: "", slotId: "" };
        const parts = s.slice(7).split(":");
        if (parts.length !== 2) return { pluginId: "", slotId: "" };
        return { pluginId: parts[0], slotId: parts[1] };
    }

    implicitHeight: active ? Math.max(60, loader.item ? loader.item.implicitHeight : (errBox.visible ? errBox.implicitHeight : 60)) : 0
    Layout.fillWidth: true
    Layout.preferredHeight: implicitHeight
    visible: active

    property string _loadError: ""
    property string _loadedSource: ""

    PluginHost {
        id: host
        pluginId: root.parsed.pluginId
        slotId: root.parsed.slotId
        slotType: "qsTile"
        instanceId: root.slotRef
    }

    function syncSource() {
        if (!root.active || !host.isAvailable || host.menuEntryUrl.length === 0) {
            if (root._loadedSource.length > 0 || loader.source.toString().length > 0) {
                loader.source = "";
                root._loadedSource = "";
            }
            host._cleanupMeters();
            root._loadError = "";
            return;
        }
        const nextSource = host.menuEntryUrl + "?r=" + host.reloadSeq;
        if (nextSource === root._loadedSource) return;
        loader.source = "";
        host._cleanupMeters();
        root._loadError = "";
        root._loadedSource = nextSource;
        loader.setSource(nextSource, { api: host.api });
    }

    onActiveChanged: syncSource()
    onSlotRefChanged: syncSource()

    Connections {
        target: host
        function onMenuEntryUrlChanged() { root.syncSource(); }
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
                root._loadError = sourceComponent ? sourceComponent.errorString() : "Failed to load plugin QS menu";
                console.warn("Plugin QS menu load failed (" + root.slotRef + "):", root._loadError);
            }
        }
    }

    Rectangle {
        id: errBox
        visible: root.active && loader.status === Loader.Error
        anchors.left: parent.left
        anchors.right: parent.right
        implicitHeight: errTxt.implicitHeight + 20
        radius: 14
        color: Theme.alpha(Theme.error, 0.14)
        border.width: 1
        border.color: Theme.alpha(Theme.error, 0.45)

        Text {
            id: errTxt
            anchors.fill: parent
            anchors.margins: 10
            wrapMode: Text.WordWrap
            text: "QS menu error (" + root.slotRef + "): " + root._loadError
            color: Theme.error
            font.family: Theme.fontMono
            font.pixelSize: 10
        }
    }
}
