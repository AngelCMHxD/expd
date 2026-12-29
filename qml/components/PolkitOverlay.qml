import QtQuick
import QtQuick.Layouts
import Expressive 1.0
import "../theme"

// Lazy-loaded Polkit Authentication Agent dialog driven by Rust (`Core.polkit`).
// Passwords are sent directly to `polkit-agent-helper-1` in Rust and never stored in QML.
LayerWindow {
    id: polkitWin

    signal closedDone()

    readonly property var pk: Core.polkit || ({})
    readonly property bool isActive: Boolean(pk.active)
    readonly property string actionId: String(pk.actionId || "")
    readonly property string message: String(pk.message || "")
    readonly property string inputPrompt: String(pk.inputPrompt || "Enter password...")
    readonly property bool responseRequired: pk.responseRequired !== undefined ? Boolean(pk.responseRequired) : true
    readonly property bool responseVisible: Boolean(pk.responseVisible)
    readonly property string suppMsg: String(pk.supplementaryMessage || "")
    readonly property bool suppIsErr: Boolean(pk.supplementaryIsError)
    readonly property bool failed: Boolean(pk.failed)
    readonly property bool isMock: Boolean(pk.isMock)

    layerVisible: true
    anchorTop: true
    anchorBottom: true
    anchorLeft: true
    anchorRight: true
    exclusiveZone: -1
    layer: "overlay"
    keyboardFocus: isActive ? "exclusive" : "none"
    scope: "expressive-polkit"

    function submitNow() {
        if (!responseRequired) return;
        const val = pwInput.text;
        pwInput.text = "";
        Core.dispatch("polkit.submit", { password: val });
    }

    function cancelNow() {
        pwInput.text = "";
        Core.dispatch("polkit.cancel", {});
    }

    property bool _closedEmitted: false

    function finishClose() {
        if (_closedEmitted || isActive) return;
        _closedEmitted = true;
        closeGuardTimer.stop();
        layerVisible = false;
        closedDone();
    }

    Timer {
        id: closeGuardTimer
        interval: 260
        onTriggered: {
            if (!polkitWin.isActive) {
                polkitWin.finishClose();
            }
        }
    }

    onIsActiveChanged: {
        if (!isActive) {
            openAnim.stop();
            if (!closeAnim.running) closeAnim.restart();
            closeGuardTimer.restart();
        } else {
            closeGuardTimer.stop();
        }
    }

    Component.onCompleted: {
        if (!isActive) {
            Qt.callLater(polkitWin.finishClose);
            return;
        }
        backdrop.opacity = 0.0;
        card.scale = 0.88;
        card.opacity = 0.0;
        openAnim.restart();
        focusTimer.restart();
    }

    Timer {
        id: focusTimer
        interval: 40
        onTriggered: pwInput.forceActiveFocus()
    }

    ParallelAnimation {
        id: openAnim
        NumberAnimation { target: backdrop; property: "opacity"; from: 0.0; to: 1.0; duration: 150; easing.type: Easing.OutQuad }
        NumberAnimation { target: card; property: "opacity"; from: 0.0; to: 1.0; duration: 150; easing.type: Easing.OutQuad }
        SpringAnimation { target: card; property: "scale"; from: 0.88; to: 1.0; spring: 8.5; damping: 0.45; epsilon: 0.004 }
    }

    SequentialAnimation {
        id: closeAnim
        ParallelAnimation {
            NumberAnimation { target: backdrop; property: "opacity"; to: 0.0; duration: 130; easing.type: Easing.OutQuad }
            NumberAnimation { target: card; property: "opacity"; to: 0.0; duration: 120; easing.type: Easing.OutQuad }
            NumberAnimation { target: card; property: "scale"; to: 0.86; duration: 130; easing.type: Easing.InCubic }
        }
        ScriptAction {
            script: polkitWin.finishClose()
        }
    }

    // Soft backdrop scrim
    Rectangle {
        id: backdrop
        anchors.fill: parent
        color: Qt.rgba(0, 0, 0, 0.46)
        opacity: 0.0

        MouseArea {
            anchors.fill: parent
            onClicked: polkitWin.cancelNow()
        }
    }

    // Centered M3E Polkit dialog card
    Rectangle {
        id: card
        anchors.centerIn: parent
        width: 404
        height: contentCol.implicitHeight + 36
        radius: 28
        color: Theme.glassSurfaceHigh
        border.width: 1
        border.color: Theme.glassBorder
        clip: true

        Behavior on height {
            SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping }
        }

        // Absorb clicks on card surface
        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
        }

        ColumnLayout {
            id: contentCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 18
            spacing: 14

            // Header: Shield + Title + Action ID
            RowLayout {
                Layout.fillWidth: true
                spacing: 12

                Rectangle {
                    Layout.preferredWidth: 44
                    Layout.preferredHeight: 44
                    radius: 22
                    color: Theme.primaryContainer

                    Text {
                        anchors.centerIn: parent
                        text: "󰒃"
                        color: Theme.fgPrimaryContainer
                        font.family: Theme.fontMono
                        font.pixelSize: 21
                    }
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 2

                    Text {
                        Layout.fillWidth: true
                        text: "Authentication required"
                        color: Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 15
                        font.weight: Font.Bold
                    }

                    Text {
                        Layout.fillWidth: true
                        visible: polkitWin.actionId.length > 0
                        elide: Text.ElideRight
                        text: polkitWin.actionId
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontMono
                        font.pixelSize: 10
                    }
                }
            }

            // Prompt message
            Text {
                Layout.fillWidth: true
                visible: polkitWin.message.length > 0
                text: polkitWin.message
                wrapMode: Text.WordWrap
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
            }

            // Password / response input pill
            Rectangle {
                visible: polkitWin.responseRequired
                Layout.fillWidth: true
                Layout.preferredHeight: 44
                radius: 22
                color: Theme.surfaceContainerHigh
                border.width: pwInput.activeFocus ? 1.5 : 1
                border.color: (polkitWin.failed || polkitWin.suppIsErr)
                    ? Theme.error
                    : (pwInput.activeFocus ? Theme.primary : Theme.glassBorder)
                Behavior on border.color { ColorAnimation { duration: Motion.fast } }

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 16
                    anchors.rightMargin: 16
                    spacing: 10

                    Text {
                        text: "󰌾"
                        color: Theme.primary
                        font.family: Theme.fontMono
                        font.pixelSize: 15
                    }

                    TextInput {
                        id: pwInput
                        Layout.fillWidth: true
                        echoMode: polkitWin.responseVisible ? TextInput.Normal : TextInput.Password
                        color: Theme.fgSurface
                        selectionColor: Theme.primaryContainer
                        selectedTextColor: Theme.fgPrimaryContainer
                        font.family: Theme.fontSans
                        font.pixelSize: 13
                        clip: true

                        Keys.onEscapePressed: polkitWin.cancelNow()
                        Keys.onReturnPressed: polkitWin.submitNow()
                        Keys.onEnterPressed: polkitWin.submitNow()

                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            visible: pwInput.text.length === 0
                            text: polkitWin.inputPrompt
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 13
                        }
                    }
                }
            }

            // Error / info feedback pill
            Rectangle {
                readonly property string msg: polkitWin.suppMsg.length > 0
                    ? polkitWin.suppMsg
                    : (polkitWin.failed ? "Authentication failed — please try again" : "")
                readonly property bool isErr: polkitWin.suppIsErr || polkitWin.failed
                visible: msg.length > 0
                Layout.fillWidth: true
                Layout.preferredHeight: errTxt.implicitHeight + 14
                radius: 12
                color: isErr ? Theme.alpha(Theme.error, 0.18) : Theme.primaryContainer
                border.width: 1
                border.color: isErr ? Theme.alpha(Theme.error, 0.45) : "transparent"

                Text {
                    id: errTxt
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.leftMargin: 12
                    anchors.rightMargin: 12
                    wrapMode: Text.WordWrap
                    text: parent.msg
                    color: parent.isErr ? Theme.error : Theme.fgPrimaryContainer
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.Medium
                }
            }

            // Bottom action buttons
            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 40
                    radius: 20
                    color: Theme.surfaceContainerHigh
                    scale: cancelM.pressed ? 0.96 : 1.0
                    Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

                    Rectangle {
                        anchors.fill: parent
                        radius: 20
                        color: Theme.alpha(Theme.fgSurface, 0.10)
                        opacity: cancelM.containsMouse ? 1.0 : 0.0
                        Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                    }

                    Text {
                        anchors.centerIn: parent
                        text: "Cancel"
                        color: Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                        font.weight: Font.DemiBold
                    }

                    MouseArea {
                        id: cancelM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: polkitWin.cancelNow()
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 40
                    radius: 20
                    color: Theme.primary
                    opacity: polkitWin.responseRequired ? 1.0 : 0.6
                    scale: authM.pressed ? 0.96 : 1.0
                    Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

                    Rectangle {
                        anchors.fill: parent
                        radius: 20
                        color: Theme.alpha("#FFFFFF", 0.14)
                        opacity: (polkitWin.responseRequired && authM.containsMouse) ? 1.0 : 0.0
                        Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                    }

                    Text {
                        anchors.centerIn: parent
                        text: "Authenticate"
                        color: Theme.fgPrimary
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                        font.weight: Font.DemiBold
                    }

                    MouseArea {
                        id: authM
                        anchors.fill: parent
                        enabled: polkitWin.responseRequired
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: polkitWin.submitNow()
                    }
                }
            }
        }
    }
}
