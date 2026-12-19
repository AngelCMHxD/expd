import QtQuick
import QtQuick.Layouts
import "../../theme"

ColumnLayout {
    id: tabBinds
    required property var view

    // Keybinds editor state
    property string bindQuery: ""
    property bool bindEditorOpen: false
    property bool recordingKeys: false
    property bool heldMod: false
    property bool heldCtrl: false
    property bool heldAlt: false
    property bool heldShift: false
    property string editingOldKey: ""
    property string editingKey: ""
    property string editingAction: ""
    property bool editingRepeat: true
    property bool editingLocked: false
    property bool editingInhibited: false

    onRecordingKeysChanged: {
        heldMod = false;
        heldCtrl = false;
        heldAlt = false;
        heldShift = false;
    }

    function heldModifiersPreview() {
        const mods = [];
        if (heldMod) mods.push("Mod");
        if (heldCtrl) mods.push("Ctrl");
        if (heldAlt) mods.push("Alt");
        if (heldShift) mods.push("Shift");
        return mods.length > 0 ? (mods.join("+") + "+...") : "Press any key combo (Esc to cancel)...";
    }

    function handleRecordKeyRelease(event) {
        if (event.isAutoRepeat) return;
        const k = event.key;
        if (k === Qt.Key_Meta || k === Qt.Key_Super_L || k === Qt.Key_Super_R) {
            heldMod = false;
        } else if (k === Qt.Key_Control) {
            heldCtrl = false;
        } else if (k === Qt.Key_Alt) {
            heldAlt = false;
        } else if (k === Qt.Key_Shift) {
            heldShift = false;
        }
    }

    function qtKeyToUmbriel(event) {
        const k = event.key;
        // Track pure modifier presses (so combos across separate keyboards, e.g. 60% + external numpad, keep modifiers)
        if (k === Qt.Key_Meta || k === Qt.Key_Super_L || k === Qt.Key_Super_R) {
            heldMod = true;
            return "";
        }
        if (k === Qt.Key_Control) {
            heldCtrl = true;
            return "";
        }
        if (k === Qt.Key_Alt) {
            heldAlt = true;
            return "";
        }
        if (k === Qt.Key_Shift) {
            heldShift = true;
            return "";
        }
        if (k === Qt.Key_AltGr || k === Qt.Key_CapsLock || k === Qt.Key_NumLock ||
            k === Qt.Key_ScrollLock || k === Qt.Key_Hyper_L || k === Qt.Key_Hyper_R) {
            return "";
        }

        const mods = [];
        if ((event.modifiers & Qt.MetaModifier) || heldMod) mods.push("Mod");
        if ((event.modifiers & Qt.ControlModifier) || heldCtrl) mods.push("Ctrl");
        if ((event.modifiers & Qt.AltModifier) || heldAlt) mods.push("Alt");
        if ((event.modifiers & Qt.ShiftModifier) || heldShift) mods.push("Shift");

        // Detect numpad keys via Qt.KeypadModifier OR Linux evdev+8 XKB scancodes
        const sc = event.nativeScanCode;
        const isKeypad = ((event.modifiers & Qt.KeypadModifier) !== 0) ||
            sc === 63 || (sc >= 79 && sc <= 91) || sc === 104 || sc === 106 || sc === 125 || sc === 129;

        let keyName = "";
        if (isKeypad) {
            if (k >= Qt.Key_0 && k <= Qt.Key_9) {
                keyName = "KP_" + (k - Qt.Key_0);
            } else {
                const kpMap = {};
                kpMap[Qt.Key_Slash] = "KP_Divide";
                kpMap[Qt.Key_Asterisk] = "KP_Multiply";
                kpMap[Qt.Key_Minus] = "KP_Subtract";
                kpMap[Qt.Key_Plus] = "KP_Add";
                kpMap[Qt.Key_Period] = "KP_Decimal";
                kpMap[Qt.Key_Comma] = "KP_Separator";
                kpMap[Qt.Key_Equal] = "KP_Equal";
                kpMap[Qt.Key_Enter] = "KP_Enter";
                kpMap[Qt.Key_Return] = "KP_Enter";
                kpMap[Qt.Key_Space] = "KP_Space";
                kpMap[Qt.Key_Tab] = "KP_Tab";
                kpMap[Qt.Key_Backtab] = "KP_Tab";
                kpMap[Qt.Key_Insert] = "KP_Insert";
                kpMap[Qt.Key_Delete] = "KP_Delete";
                kpMap[Qt.Key_Home] = "KP_Home";
                kpMap[Qt.Key_End] = "KP_End";
                kpMap[Qt.Key_PageUp] = "KP_Page_Up";
                kpMap[Qt.Key_PageDown] = "KP_Page_Down";
                kpMap[Qt.Key_Up] = "KP_Up";
                kpMap[Qt.Key_Down] = "KP_Down";
                kpMap[Qt.Key_Left] = "KP_Left";
                kpMap[Qt.Key_Right] = "KP_Right";
                kpMap[Qt.Key_Clear] = "KP_Begin";
                keyName = kpMap[k] || "";
            }
        }

        if (!keyName) {
            const map = {};
            map[Qt.Key_Return] = "Return";
            map[Qt.Key_Enter] = "KP_Enter";
            map[Qt.Key_Space] = "Space";
            map[Qt.Key_Tab] = "Tab";
            map[Qt.Key_Backtab] = "Tab";
            map[Qt.Key_Backspace] = "BackSpace";
            map[Qt.Key_Delete] = "Delete";
            map[Qt.Key_Insert] = "Insert";
            map[Qt.Key_Escape] = "Escape";
            map[Qt.Key_Left] = "Left";
            map[Qt.Key_Right] = "Right";
            map[Qt.Key_Up] = "Up";
            map[Qt.Key_Down] = "Down";
            map[Qt.Key_Home] = "Home";
            map[Qt.Key_End] = "End";
            map[Qt.Key_PageUp] = "Page_Up";
            map[Qt.Key_PageDown] = "Page_Down";
            map[Qt.Key_Print] = "Print";
            map[Qt.Key_Minus] = "minus";
            map[Qt.Key_Equal] = "equal";
            map[Qt.Key_Plus] = "plus";
            map[Qt.Key_Asterisk] = "asterisk";
            map[Qt.Key_Underscore] = "underscore";
            map[Qt.Key_BracketLeft] = "bracketleft";
            map[Qt.Key_BracketRight] = "bracketright";
            map[Qt.Key_BraceLeft] = "braceleft";
            map[Qt.Key_BraceRight] = "braceright";
            map[Qt.Key_Comma] = "comma";
            map[Qt.Key_Period] = "period";
            map[Qt.Key_Slash] = "slash";
            map[Qt.Key_Question] = "question";
            map[Qt.Key_Backslash] = "backslash";
            map[Qt.Key_Bar] = "bar";
            map[Qt.Key_Semicolon] = "semicolon";
            map[Qt.Key_Colon] = "colon";
            map[Qt.Key_Apostrophe] = "apostrophe";
            map[Qt.Key_QuoteDbl] = "quotedbl";
            map[Qt.Key_QuoteLeft] = "grave";
            map[Qt.Key_AsciiTilde] = "asciitilde";
            map[Qt.Key_Less] = "less";
            map[Qt.Key_Greater] = "greater";
            map[Qt.Key_Exclam] = "exclam";
            map[Qt.Key_At] = "at";
            map[Qt.Key_NumberSign] = "numbersign";
            map[Qt.Key_Dollar] = "dollar";
            map[Qt.Key_Percent] = "percent";
            map[Qt.Key_AsciiCircum] = "asciicircum";
            map[Qt.Key_Ampersand] = "ampersand";
            map[Qt.Key_ParenLeft] = "parenleft";
            map[Qt.Key_ParenRight] = "parenright";
            map[Qt.Key_VolumeUp] = "XF86AudioRaiseVolume";
            map[Qt.Key_VolumeDown] = "XF86AudioLowerVolume";
            map[Qt.Key_VolumeMute] = "XF86AudioMute";
            map[Qt.Key_MicMute] = "XF86AudioMicMute";
            map[Qt.Key_MediaPlay] = "XF86AudioPlay";
            map[Qt.Key_MediaNext] = "XF86AudioNext";
            map[Qt.Key_MediaPrevious] = "XF86AudioPrev";
            map[Qt.Key_MonBrightnessUp] = "XF86MonBrightnessUp";
            map[Qt.Key_MonBrightnessDown] = "XF86MonBrightnessDown";
            map[Qt.Key_PowerOff] = "XF86PowerOff";

            keyName = map[k] || "";
            if (!keyName && k >= Qt.Key_F1 && k <= Qt.Key_F24) {
                keyName = "F" + (k - Qt.Key_F1 + 1);
            } else if (!keyName && k >= Qt.Key_A && k <= Qt.Key_Z) {
                keyName = String.fromCharCode(65 + (k - Qt.Key_A));
            } else if (!keyName && k >= Qt.Key_0 && k <= Qt.Key_9) {
                keyName = String.fromCharCode(48 + (k - Qt.Key_0));
            } else if (!keyName && event.text && event.text.trim().length === 1) {
                keyName = event.text.trim().toUpperCase();
            }
        }
        if (!keyName) return "";
        return mods.length > 0 ? (mods.join("+") + "+" + keyName) : keyName;
    }

    readonly property bool shown: tabBinds.view.searching ? Boolean(tabBinds.view.tabMatches.binds) : (tabBinds.view.currentTab === "binds")
    visible: tabBinds.view.searching ? (opacity > 0.01 || Layout.preferredHeight > 0.5 || Layout.bottomMargin > 0.5) : shown
    opacity: shown ? 1.0 : 0.0
    clip: tabBinds.view.searching && opacity < 0.99
    Layout.fillWidth: true
    Layout.minimumHeight: 0
    Layout.preferredHeight: shown ? implicitHeight : 0
    Layout.maximumHeight: shown ? implicitHeight : Layout.preferredHeight
    Layout.bottomMargin: shown ? 10 : 0
    spacing: 8

    Behavior on opacity {
        enabled: tabBinds.view.animateSearch
        NumberAnimation { duration: 160; easing.type: Easing.OutCubic }
    }
    Behavior on Layout.preferredHeight {
        enabled: tabBinds.view.animateSearch
        NumberAnimation { duration: 220; easing.type: Easing.OutCubic }
    }
    Behavior on Layout.bottomMargin {
        enabled: tabBinds.view.animateSearch
        NumberAnimation { duration: 220; easing.type: Easing.OutCubic }
    }

    Text {
        visible: tabBinds.view.searching
        text: "Keybinds"
        color: Theme.fgSurface
        font.family: Theme.fontSans
        font.pixelSize: 13
        font.weight: Font.DemiBold
        Layout.topMargin: 2
    }

    RowLayout {
        visible: !tabBinds.view.searching
        Layout.fillWidth: true
        spacing: 8

        Rectangle {
            Layout.fillWidth: true
            height: 34
            radius: 17
            color: Theme.surfaceContainerHigh
            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 12
                anchors.rightMargin: 12
                spacing: 6
                Text { text: "󰍉"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 13 }
                TextInput {
                    id: bindSearchInput
                    Layout.fillWidth: true
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    clip: true
                    onTextChanged: tabBinds.bindQuery = text.toLowerCase().trim()
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        visible: bindSearchInput.text.length === 0
                        text: "Search keybinds or actions..."
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                    }
                }
            }
        }

        Rectangle {
            implicitWidth: addBindTxt.implicitWidth + 20
            height: 34
            radius: 17
            color: Theme.primaryContainer
            Text {
                id: addBindTxt
                anchors.centerIn: parent
                text: "+ Add"
                color: Theme.fgPrimaryContainer
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.DemiBold
            }
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    tabBinds.editingOldKey = "";
                    tabBinds.editingKey = "";
                    tabBinds.editingAction = "spawn ";
                    tabBinds.editingRepeat = false;
                    tabBinds.editingLocked = false;
                    tabBinds.editingInhibited = false;
                    keyInput.text = "";
                    actInput.text = "spawn ";
                    tabBinds.bindEditorOpen = true;
                }
            }
        }
    }

    Item {
        id: bindEditorWrap
        Layout.fillWidth: true
        Layout.preferredHeight: tabBinds.bindEditorOpen ? bindEditorCard.implicitHeight : 0
        visible: Layout.preferredHeight > 0.5 || tabBinds.bindEditorOpen
        opacity: tabBinds.bindEditorOpen ? 1.0 : 0.0
        scale: tabBinds.bindEditorOpen ? 1.0 : 0.96
        clip: true

        Behavior on Layout.preferredHeight { SpringAnimation { spring: Motion.morphSpring; damping: 0.78; epsilon: 0.5 } }
        Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }
        Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

        UmbrielCard {
            view: tabBinds.view
            id: bindEditorCard
            width: parent.width
            title: tabBinds.editingOldKey ? ("Edit " + tabBinds.editingOldKey) : "New keybind"

            // Hidden focus target while recording a shortcut
            Item {
                id: keyRecorderFocus
                focus: tabBinds.recordingKeys
                Keys.onPressed: event => {
                    if (!tabBinds.recordingKeys) return;
                    if (event.key === Qt.Key_Escape && (event.modifiers & ~Qt.KeypadModifier) === Qt.NoModifier &&
                        !tabBinds.heldMod && !tabBinds.heldCtrl && !tabBinds.heldAlt && !tabBinds.heldShift) {
                        tabBinds.recordingKeys = false;
                        event.accepted = true;
                        return;
                    }
                    const chord = tabBinds.qtKeyToUmbriel(event);
                    if (chord.length > 0) {
                        keyInput.text = chord;
                        tabBinds.editingKey = chord;
                        tabBinds.recordingKeys = false;
                    }
                    event.accepted = true;
                }
                Keys.onReleased: event => {
                    if (!tabBinds.recordingKeys) return;
                    tabBinds.handleRecordKeyRelease(event);
                    event.accepted = true;
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Rectangle {
                    Layout.fillWidth: true
                    height: 34
                    radius: 10
                    color: Theme.surfaceContainerHigh
                    border.width: tabBinds.recordingKeys ? 1.5 : 0
                    border.color: Theme.primary
                    Behavior on border.color { ColorAnimation { duration: Motion.fast } }

                    TextInput {
                        id: keyInput
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 10
                        verticalAlignment: TextInput.AlignVCenter
                        visible: !tabBinds.recordingKeys
                        color: Theme.fgSurface
                        font.family: Theme.fontMono
                        font.pixelSize: 12
                        clip: true
                        onTextChanged: tabBinds.editingKey = text
                    }

                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.leftMargin: 10
                        anchors.rightMargin: 10
                        elide: Text.ElideRight
                        visible: tabBinds.recordingKeys || keyInput.text.length === 0
                        text: tabBinds.recordingKeys ? tabBinds.heldModifiersPreview() : "Key combo (e.g. Mod+G)"
                        color: tabBinds.recordingKeys ? Theme.primary : Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                    }
                }

            Rectangle {
                implicitWidth: recLbl.implicitWidth + 22
                height: 34
                radius: 10
                color: tabBinds.recordingKeys ? Theme.primary : (recM.containsMouse ? Theme.surfaceContainerHighest : Theme.primaryContainer)
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                scale: recM.pressed ? 0.93 : 1.0
                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

                Row {
                    anchors.centerIn: parent
                    spacing: 5
                    Rectangle {
                        visible: tabBinds.recordingKeys
                        anchors.verticalCenter: parent.verticalCenter
                        width: 7; height: 7; radius: 3.5
                        color: Theme.fgPrimary
                        SequentialAnimation on opacity {
                            running: tabBinds.recordingKeys
                            loops: Animation.Infinite
                            NumberAnimation { from: 1.0; to: 0.25; duration: 450; easing.type: Easing.InOutSine }
                            NumberAnimation { from: 0.25; to: 1.0; duration: 450; easing.type: Easing.InOutSine }
                        }
                    }
                    Text {
                        id: recLbl
                        text: tabBinds.recordingKeys ? "Listening..." : "󰑊 Record"
                        color: tabBinds.recordingKeys ? Theme.fgPrimary : Theme.fgPrimaryContainer
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
                    }
                }

                MouseArea {
                    id: recM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        tabBinds.recordingKeys = !tabBinds.recordingKeys;
                        if (tabBinds.recordingKeys) keyRecorderFocus.forceActiveFocus();
                    }
                }
            }
        }

        Rectangle {
            Layout.fillWidth: true
            height: 34
            radius: 10
            color: Theme.surfaceContainerHigh
            TextInput {
                id: actInput
                anchors.fill: parent
                anchors.leftMargin: 10
                anchors.rightMargin: 10
                verticalAlignment: TextInput.AlignVCenter
                color: Theme.fgSurface
                font.family: Theme.fontMono
                font.pixelSize: 12
                clip: true
                onTextChanged: tabBinds.editingAction = text
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    visible: actInput.text.length === 0
                    text: "Action (e.g. spawn kitty or workspace-next)"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 6
            ToggleRow {
                Layout.fillWidth: true
                view: tabBinds.view
                label: "Repeat"
                checked: tabBinds.bindEditorOpen && tabBinds.editingRepeat
                onToggled: v => tabBinds.editingRepeat = v
            }
            ToggleRow {
                Layout.fillWidth: true
                view: tabBinds.view
                label: "On lock"
                checked: tabBinds.bindEditorOpen && tabBinds.editingLocked
                onToggled: v => tabBinds.editingLocked = v
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            Item { Layout.fillWidth: true }
            Rectangle {
                implicitWidth: 66; height: 30; radius: 15
                color: Theme.surfaceContainerHigh
                Text { anchors.centerIn: parent; text: "Cancel"; color: Theme.fgSurface; font.pixelSize: 11 }
                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: { tabBinds.recordingKeys = false; tabBinds.bindEditorOpen = false; } }
            }
            Rectangle {
                implicitWidth: 66; height: 30; radius: 15
                color: Theme.primary
                Text { anchors.centerIn: parent; text: "Save"; color: Theme.fgPrimary; font.pixelSize: 11; font.weight: Font.DemiBold }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        tabBinds.view.sendPatch({
                            action: "set_bind",
                            old_key: tabBinds.editingOldKey,
                            key: tabBinds.editingKey,
                            bind_action: tabBinds.editingAction,
                            repeat: tabBinds.editingRepeat,
                            allow_when_locked: tabBinds.editingLocked,
                            allow_when_inhibited: tabBinds.editingInhibited
                        });
                        tabBinds.recordingKeys = false;
                        tabBinds.bindEditorOpen = false;
                    }
                }
            }
        }
        }
    }

    ColumnLayout {
        Layout.fillWidth: true
        spacing: 4

        Repeater {
            model: {
                const list = tabBinds.view.cfgData.keybinds || [];
                if (tabBinds.view.searching) {
                    return list.filter(b => tabBinds.view.matchesSearch(b.key + " " + b.action + " keybinds shortcuts"));
                }
                if (!tabBinds.bindQuery) return list;
                return list.filter(b =>
                    b.key.toLowerCase().includes(tabBinds.bindQuery) ||
                    b.action.toLowerCase().includes(tabBinds.bindQuery)
                );
            }
            delegate: Rectangle {
                id: bindRow
                required property var modelData
                readonly property bool isEditing: tabBinds.editingOldKey === modelData.key && !tabBinds.bindEditorOpen

                Layout.fillWidth: true
                Layout.preferredHeight: isEditing ? (40 + rowEditCol.implicitHeight + 12) : 40
                clip: true
                radius: isEditing ? 16 : 12
                border.width: isEditing ? 1 : 0
                border.color: isEditing ? Theme.alpha(Theme.primary, 0.5) : "transparent"
                color: isEditing
                    ? Theme.surfaceContainerLow
                    : (bindRowM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)

                Behavior on Layout.preferredHeight { SpringAnimation { spring: Motion.morphSpring; damping: 0.78; epsilon: 0.5 } }
                Behavior on radius { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                Behavior on border.color { ColorAnimation { duration: Motion.fast } }

                // Top compact header row
                Item {
                    id: rowHeader
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    height: 40

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 8
                        spacing: 8

                        Rectangle {
                            implicitWidth: Math.min(140, keyChipTxt.implicitWidth + 14)
                            height: 24
                            radius: 8
                            color: Theme.primaryContainer
                            Text {
                                id: keyChipTxt
                                anchors.centerIn: parent
                                width: Math.min(126, implicitWidth)
                                elide: Text.ElideRight
                                text: modelData.key
                                color: Theme.fgPrimaryContainer
                                font.family: Theme.fontMono
                                font.pixelSize: 10
                                font.weight: Font.Bold
                            }
                        }

                        Text {
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                            text: modelData.action
                            color: Theme.fgSurface
                            font.family: Theme.fontMono
                            font.pixelSize: 11
                        }

                        Rectangle {
                            width: 24; height: 24; radius: 12
                            color: delBindM.containsMouse ? Theme.error : "transparent"
                            Behavior on color { ColorAnimation { duration: Motion.fast } }
                            Text {
                                anchors.centerIn: parent
                                text: "󰅖"
                                color: delBindM.containsMouse ? Theme.fgError : Theme.fgSurfaceVariant
                                font.family: Theme.fontMono
                                font.pixelSize: 11
                            }
                            MouseArea {
                                id: delBindM
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    if (bindRow.isEditing) {
                                        tabBinds.recordingKeys = false;
                                        tabBinds.editingOldKey = "";
                                    }
                                    tabBinds.view.sendPatch({ action: "delete_bind", key: modelData.key });
                                }
                            }
                        }
                    }

                    MouseArea {
                        id: bindRowM
                        anchors.fill: parent
                        anchors.rightMargin: 32
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            tabBinds.bindEditorOpen = false;
                            tabBinds.recordingKeys = false;
                            if (bindRow.isEditing) {
                                tabBinds.editingOldKey = "";
                            } else {
                                tabBinds.editingOldKey = modelData.key;
                                tabBinds.editingKey = modelData.key;
                                tabBinds.editingAction = modelData.action;
                                tabBinds.editingRepeat = Boolean(modelData.repeat);
                                tabBinds.editingLocked = Boolean(modelData.allow_when_locked);
                                tabBinds.editingInhibited = Boolean(modelData.allow_when_inhibited);
                                rowKeyInput.text = modelData.key;
                                rowActInput.text = modelData.action;
                            }
                        }
                    }
                }

                // Inline expanded editor
                ColumnLayout {
                    id: rowEditCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: rowHeader.bottom
                    anchors.leftMargin: 10
                    anchors.rightMargin: 10
                    spacing: 6
                    visible: bindRow.height > 44
                    opacity: bindRow.isEditing ? 1.0 : 0.0
                    Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }

                    Item {
                        id: rowRecFocus
                        focus: bindRow.isEditing && tabBinds.recordingKeys
                        Keys.onPressed: event => {
                            if (!bindRow.isEditing || !tabBinds.recordingKeys) return;
                            if (event.key === Qt.Key_Escape && (event.modifiers & ~Qt.KeypadModifier) === Qt.NoModifier &&
                                !tabBinds.heldMod && !tabBinds.heldCtrl && !tabBinds.heldAlt && !tabBinds.heldShift) {
                                tabBinds.recordingKeys = false;
                                event.accepted = true;
                                return;
                            }
                            const chord = tabBinds.qtKeyToUmbriel(event);
                            if (chord.length > 0) {
                                rowKeyInput.text = chord;
                                tabBinds.editingKey = chord;
                                tabBinds.recordingKeys = false;
                            }
                            event.accepted = true;
                        }
                        Keys.onReleased: event => {
                            if (!bindRow.isEditing || !tabBinds.recordingKeys) return;
                            tabBinds.handleRecordKeyRelease(event);
                            event.accepted = true;
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 6

                        Rectangle {
                            Layout.fillWidth: true
                            height: 32
                            radius: 10
                            color: Theme.surfaceContainerHigh
                            border.width: (bindRow.isEditing && tabBinds.recordingKeys) ? 1.5 : 0
                            border.color: Theme.primary

                            TextInput {
                                id: rowKeyInput
                                anchors.fill: parent
                                anchors.leftMargin: 10
                                anchors.rightMargin: 10
                                verticalAlignment: TextInput.AlignVCenter
                                visible: !(bindRow.isEditing && tabBinds.recordingKeys)
                                color: Theme.fgSurface
                                font.family: Theme.fontMono
                                font.pixelSize: 11
                                clip: true
                                onTextChanged: if (bindRow.isEditing) tabBinds.editingKey = text
                            }

                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.leftMargin: 10
                                anchors.rightMargin: 10
                                elide: Text.ElideRight
                                visible: (bindRow.isEditing && tabBinds.recordingKeys) || rowKeyInput.text.length === 0
                                text: (bindRow.isEditing && tabBinds.recordingKeys) ? tabBinds.heldModifiersPreview() : "Key combo"
                                color: (bindRow.isEditing && tabBinds.recordingKeys) ? Theme.primary : Theme.fgSurfaceVariant
                                font.family: Theme.fontSans
                                font.pixelSize: 11
                            }
                        }

                        Rectangle {
                            implicitWidth: rowRecLbl.implicitWidth + 20
                            height: 32
                            radius: 10
                            color: (bindRow.isEditing && tabBinds.recordingKeys) ? Theme.primary : Theme.primaryContainer
                            Behavior on color { ColorAnimation { duration: Motion.fast } }
                            Text {
                                id: rowRecLbl
                                anchors.centerIn: parent
                                text: (bindRow.isEditing && tabBinds.recordingKeys) ? "Listening..." : "󰑊 Record"
                                color: (bindRow.isEditing && tabBinds.recordingKeys) ? Theme.fgPrimary : Theme.fgPrimaryContainer
                                font.family: Theme.fontSans
                                font.pixelSize: 11
                                font.weight: Font.DemiBold
                            }
                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    tabBinds.recordingKeys = !tabBinds.recordingKeys;
                                    if (tabBinds.recordingKeys) rowRecFocus.forceActiveFocus();
                                }
                            }
                        }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        height: 32
                        radius: 10
                        color: Theme.surfaceContainerHigh
                        TextInput {
                            id: rowActInput
                            anchors.fill: parent
                            anchors.leftMargin: 10
                            anchors.rightMargin: 10
                            verticalAlignment: TextInput.AlignVCenter
                            color: Theme.fgSurface
                            font.family: Theme.fontMono
                            font.pixelSize: 11
                            clip: true
                            onTextChanged: if (bindRow.isEditing) tabBinds.editingAction = text
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 6
                        ToggleRow {
                            view: tabBinds.view
                            Layout.fillWidth: true
                            label: "Repeat"
                            checked: bindRow.isEditing && tabBinds.editingRepeat
                            onToggled: v => tabBinds.editingRepeat = v
                        }
                        ToggleRow {
                            view: tabBinds.view
                            Layout.fillWidth: true
                            label: "On lock"
                            checked: bindRow.isEditing && tabBinds.editingLocked
                            onToggled: v => tabBinds.editingLocked = v
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 6
                        Item { Layout.fillWidth: true }
                        Rectangle {
                            implicitWidth: 62; height: 28; radius: 14
                            color: Theme.surfaceContainerHigh
                            Text { anchors.centerIn: parent; text: "Cancel"; color: Theme.fgSurface; font.pixelSize: 11 }
                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    tabBinds.recordingKeys = false;
                                    tabBinds.editingOldKey = "";
                                }
                            }
                        }
                        Rectangle {
                            implicitWidth: 62; height: 28; radius: 14
                            color: Theme.primary
                            Text { anchors.centerIn: parent; text: "Save"; color: Theme.fgPrimary; font.pixelSize: 11; font.weight: Font.DemiBold }
                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    tabBinds.view.sendPatch({
                                        action: "set_bind",
                                        old_key: tabBinds.editingOldKey,
                                        key: tabBinds.editingKey,
                                        bind_action: tabBinds.editingAction,
                                        repeat: tabBinds.editingRepeat,
                                        allow_when_locked: tabBinds.editingLocked,
                                        allow_when_inhibited: tabBinds.editingInhibited
                                    });
                                    tabBinds.recordingKeys = false;
                                    tabBinds.editingOldKey = "";
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
