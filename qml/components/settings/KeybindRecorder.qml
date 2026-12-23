import QtQuick
import QtQuick.Layouts
import "../../theme"

// Compositor-agnostic key combination recorder button + capture field.
// Tracks held modifiers across separate keyboards (e.g. 60% + external numpad)
// and detects keypad keys via Qt.KeypadModifier + Linux evdev+8 XKB scancodes.
Rectangle {
    id: root
    Layout.fillWidth: true
    Layout.preferredHeight: 36
    radius: 10
    color: recording ? Theme.primaryContainer : Theme.surfaceContainerHigh
    border.width: recording ? 1.5 : 1
    border.color: recording ? Theme.primary : Theme.alpha(Theme.outlineVariant, 0.4)
    Behavior on color { ColorAnimation { duration: Motion.fast } }

    property string combo: ""
    property string placeholder: "Click to record key combo..."
    property bool recording: false
    property bool heldMod: false
    property bool heldCtrl: false
    property bool heldAlt: false
    property bool heldShift: false

    signal recorded(string nextCombo)
    signal cancelled()

    onRecordingChanged: {
        heldMod = false;
        heldCtrl = false;
        heldAlt = false;
        heldShift = false;
        if (recording) {
            keySink.forceActiveFocus();
        }
    }

    function heldModifiersPreview() {
        const mods = [];
        if (heldMod) mods.push("Mod");
        if (heldCtrl) mods.push("Ctrl");
        if (heldAlt) mods.push("Alt");
        if (heldShift) mods.push("Shift");
        return mods.length > 0 ? (mods.join("+") + "+...") : "Press any key combo (Esc to cancel)...";
    }

    function handleRelease(event) {
        if (event.isAutoRepeat) return;
        const k = event.key;
        if (k === Qt.Key_Meta || k === Qt.Key_Super_L || k === Qt.Key_Super_R) heldMod = false;
        else if (k === Qt.Key_Control) heldCtrl = false;
        else if (k === Qt.Key_Alt) heldAlt = false;
        else if (k === Qt.Key_Shift) heldShift = false;
    }

    function eventToCombo(event) {
        const k = event.key;
        if (k === Qt.Key_Meta || k === Qt.Key_Super_L || k === Qt.Key_Super_R) { heldMod = true; return ""; }
        if (k === Qt.Key_Control) { heldCtrl = true; return ""; }
        if (k === Qt.Key_Alt) { heldAlt = true; return ""; }
        if (k === Qt.Key_Shift) { heldShift = true; return ""; }
        if (k === Qt.Key_AltGr || k === Qt.Key_CapsLock || k === Qt.Key_NumLock ||
            k === Qt.Key_ScrollLock || k === Qt.Key_Hyper_L || k === Qt.Key_Hyper_R) {
            return "";
        }

        const mods = [];
        if ((event.modifiers & Qt.MetaModifier) || heldMod) mods.push("Mod");
        if ((event.modifiers & Qt.ControlModifier) || heldCtrl) mods.push("Ctrl");
        if ((event.modifiers & Qt.AltModifier) || heldAlt) mods.push("Alt");
        if ((event.modifiers & Qt.ShiftModifier) || heldShift) mods.push("Shift");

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

    Item {
        id: keySink
        focus: root.recording
        Keys.onPressed: event => {
            if (!root.recording) return;
            event.accepted = true;
            if (event.key === Qt.Key_Escape && !root.heldMod && !root.heldCtrl && !root.heldAlt && !root.heldShift) {
                root.recording = false;
                root.cancelled();
                return;
            }
            const next = root.eventToCombo(event);
            if (next.length > 0) {
                root.combo = next;
                root.recording = false;
                root.recorded(next);
            }
        }
        Keys.onReleased: event => {
            if (!root.recording) return;
            root.handleRelease(event);
            event.accepted = true;
        }
    }

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 12
        anchors.rightMargin: 10
        spacing: 8

        Text {
            text: root.recording ? "󰌌" : "󰌏"
            color: root.recording ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
            font.family: Theme.fontMono
            font.pixelSize: 13
        }

        Text {
            Layout.fillWidth: true
            elide: Text.ElideRight
            text: root.recording
                ? root.heldModifiersPreview()
                : (root.combo.length > 0 ? root.combo : root.placeholder)
            color: root.recording
                ? Theme.fgPrimaryContainer
                : (root.combo.length > 0 ? Theme.fgSurface : Theme.fgSurfaceVariant)
            font.family: (root.combo.length > 0 && !root.recording) ? Theme.fontMono : Theme.fontSans
            font.pixelSize: 12
            font.weight: (root.combo.length > 0 || root.recording) ? Font.Medium : Font.Normal
        }

        Text {
            text: root.recording ? "Listening" : "Record"
            color: root.recording ? Theme.fgPrimaryContainer : Theme.primary
            font.family: Theme.fontSans
            font.pixelSize: 11
            font.weight: Font.DemiBold
        }
    }

    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor
        onClicked: root.recording = !root.recording
    }
}
