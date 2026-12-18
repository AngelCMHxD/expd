import QtQuick
import QtQuick.Layouts
import "../../theme"

ColumnLayout {
    id: tabSystem
    required property var view

    // Autostart editor state
    property string newAutostartCmd: ""
    property int editingAutostartIdx: -1

    function resetEditing() {
        editingAutostartIdx = -1;
    }
    visible: tabSystem.view.searching ? (Boolean(tabSystem.view.tabMatches.system) || implicitHeight > 0.5) : (tabSystem.view.currentTab === "system")
    Layout.fillWidth: true
    spacing: 0

    UmbrielCard {
        view: tabSystem.view
        title: "Compositor Behavior"

        SegRow {
            label: "Mod key"
            options: ["Super", "Alt", "Ctrl", "Shift"]
            currentValue: tabSystem.view.val("general", "mod_key", "Super")
            onSelected: v => tabSystem.view.setKey("general", "mod_key", v)
        }
        ToggleRow {
            label: "Enable XWayland"
            checked: tabSystem.view.val("general", "xwayland", true)
            onToggled: v => tabSystem.view.setKey("general", "xwayland", v)
        }
        ToggleRow {
            label: "XWayland native resolution"
            subtitle: "Sharp X11 apps & games on scaled displays (restart)"
            checked: tabSystem.view.val("general", "xwayland_native_resolution", false)
            onToggled: v => tabSystem.view.setKey("general", "xwayland_native_resolution", v)
        }
        ToggleRow {
            label: "XWayland XSETTINGS"
            subtitle: "Announce scale & cursor theme to X11 apps"
            checked: tabSystem.view.val("general", "xwayland_xsettings", true)
            onToggled: v => tabSystem.view.setKey("general", "xwayland_xsettings", v)
        }
        ToggleRow {
            label: "Attach modal dialogs"
            checked: tabSystem.view.val("general", "attach_modal_dialogs", true)
            onToggled: v => tabSystem.view.setKey("general", "attach_modal_dialogs", v)
        }
        ToggleRow {
            label: "Focus on activate"
            checked: tabSystem.view.val("general", "focus_on_activate", false)
            onToggled: v => tabSystem.view.setKey("general", "focus_on_activate", v)
        }
        ToggleRow {
            label: "Honor restored maximize"
            checked: tabSystem.view.val("general", "honor_restored_maximize", false)
            onToggled: v => tabSystem.view.setKey("general", "honor_restored_maximize", v)
        }
        ToggleRow {
            label: "NVIDIA sync workaround"
            checked: tabSystem.view.val("general", "nvidia_sync_workaround", true)
            onToggled: v => tabSystem.view.setKey("general", "nvidia_sync_workaround", v)
        }
        ToggleRow {
            label: "Show startup cheatsheet"
            checked: tabSystem.view.val("general", "show_cheatsheet", false)
            onToggled: v => tabSystem.view.setKey("general", "show_cheatsheet", v)
        }
        ToggleRow {
            label: "Skip screencast switch confirmation"
            checked: tabSystem.view.val("general", "disable_dynamic_confirmation", false)
            onToggled: v => tabSystem.view.setKey("screencast", "disable_dynamic_confirmation", v)
        }
    }

    UmbrielCard {
        view: tabSystem.view
        id: autoCard
        title: "Autostart Commands"

        function addAutostartCmd() {
            const cmd = autoInput.text.trim();
            if (!cmd) return;
            const cur = tabSystem.view.val("general", "autostart", []).slice();
            cur.push(cmd);
            autoInput.text = "";
            tabSystem.newAutostartCmd = "";
            tabSystem.editingAutostartIdx = -1;
            tabSystem.view.setKey("general", "autostart", cur);
        }

        Repeater {
            model: tabSystem.view.val("general", "autostart", [])
            delegate: Rectangle {
                id: autoRow
                required property string modelData
                required property int index
                readonly property bool isEditing: tabSystem.editingAutostartIdx === index

                function startEdit() {
                    tabSystem.editingAutostartIdx = index;
                    editAutoInput.text = modelData;
                    editAutoInput.forceActiveFocus();
                    editAutoInput.cursorPosition = editAutoInput.text.length;
                }

                function commitEdit() {
                    const cmd = editAutoInput.text.trim();
                    tabSystem.editingAutostartIdx = -1;
                    if (!cmd || cmd === modelData) return;
                    const cur = tabSystem.view.val("general", "autostart", []).slice();
                    if (index >= 0 && index < cur.length) {
                        cur[index] = cmd;
                        tabSystem.view.setKey("general", "autostart", cur);
                    }
                }

                Layout.fillWidth: true
                height: 34
                radius: 10
                color: Theme.surfaceContainerHigh
                border.width: isEditing ? 1.5 : 0
                border.color: Theme.primary

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 10
                    anchors.rightMargin: 6
                    spacing: 6

                    Item {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        visible: !autoRow.isEditing

                        Text {
                            anchors.fill: parent
                            verticalAlignment: Text.AlignVCenter
                            elide: Text.ElideRight
                            text: modelData
                            color: Theme.fgSurface
                            font.family: Theme.fontMono
                            font.pixelSize: 11
                        }

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: autoRow.startEdit()
                        }
                    }

                    TextInput {
                        id: editAutoInput
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        visible: autoRow.isEditing
                        verticalAlignment: TextInput.AlignVCenter
                        color: Theme.fgSurface
                        font.family: Theme.fontMono
                        font.pixelSize: 11
                        selectByMouse: true
                        clip: true
                        onAccepted: autoRow.commitEdit()
                        Keys.onEscapePressed: event => {
                            tabSystem.editingAutostartIdx = -1;
                            event.accepted = true;
                        }
                    }

                    Rectangle {
                        visible: autoRow.isEditing
                        width: 24; height: 24; radius: 12
                        color: saveAutoM.containsMouse ? Theme.primary : Theme.primaryContainer
                        Text {
                            anchors.centerIn: parent
                            text: "󰄬"
                            color: saveAutoM.containsMouse ? Theme.fgPrimary : Theme.fgPrimaryContainer
                            font.family: Theme.fontMono
                            font.pixelSize: 11
                        }
                        MouseArea {
                            id: saveAutoM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: autoRow.commitEdit()
                        }
                    }

                    Rectangle {
                        visible: autoRow.isEditing
                        width: 24; height: 24; radius: 12
                        color: cancelAutoM.containsMouse ? Theme.surfaceContainerHighest : "transparent"
                        Text {
                            anchors.centerIn: parent
                            text: "󰅖"
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontMono
                            font.pixelSize: 11
                        }
                        MouseArea {
                            id: cancelAutoM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: tabSystem.editingAutostartIdx = -1
                        }
                    }

                    Rectangle {
                        visible: !autoRow.isEditing
                        width: 24; height: 24; radius: 12
                        color: editAutoM.containsMouse ? Theme.primaryContainer : "transparent"
                        Text {
                            anchors.centerIn: parent
                            text: "󰏫"
                            color: editAutoM.containsMouse ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                            font.family: Theme.fontMono
                            font.pixelSize: 11
                        }
                        MouseArea {
                            id: editAutoM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: autoRow.startEdit()
                        }
                    }

                    Rectangle {
                        visible: !autoRow.isEditing
                        width: 24; height: 24; radius: 12
                        color: delAutoM.containsMouse ? Theme.error : "transparent"
                        Text { anchors.centerIn: parent; text: "󰅖"; color: delAutoM.containsMouse ? Theme.fgError : Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 11 }
                        MouseArea {
                            id: delAutoM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                tabSystem.editingAutostartIdx = -1;
                                const cur = tabSystem.view.val("general", "autostart", []).slice();
                                cur.splice(index, 1);
                                tabSystem.view.setKey("general", "autostart", cur);
                            }
                        }
                    }
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 6
            Rectangle {
                Layout.fillWidth: true
                height: 34
                radius: 10
                color: Theme.surfaceContainerHigh
                border.width: autoInput.activeFocus ? 1.5 : 0
                border.color: Theme.primary
                TextInput {
                    id: autoInput
                    anchors.fill: parent
                    anchors.leftMargin: 10
                    anchors.rightMargin: 10
                    verticalAlignment: TextInput.AlignVCenter
                    color: Theme.fgSurface
                    font.family: Theme.fontMono
                    font.pixelSize: 11
                    selectByMouse: true
                    clip: true
                    onTextChanged: tabSystem.newAutostartCmd = text
                    onAccepted: autoCard.addAutostartCmd()
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        visible: autoInput.text.length === 0
                        text: "Add autostart command..."
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                    }
                }
            }
            Rectangle {
                implicitWidth: 58; height: 34; radius: 10
                color: Theme.primaryContainer
                Text { anchors.centerIn: parent; text: "Add"; color: Theme.fgPrimaryContainer; font.pixelSize: 11; font.weight: Font.DemiBold }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: autoCard.addAutostartCmd()
                }
            }
        }
    }
}
