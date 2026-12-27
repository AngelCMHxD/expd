import QtQuick
import QtQuick.Layouts
import Expressive 1.0
import "../theme"

// Click-through recording border + floating red pill on the monitor being recorded.
// Input mask is restricted strictly to the floating pill so everything inside/outside
// the recording border stays fully interactive.
LayerWindow {
    id: recWin

    property int elapsedSec: 0
    property real recLocalX: 0
    property real recLocalY: 0
    property real recW: 0
    property real recH: 0

    layerVisible: true
    anchorTop: true
    anchorBottom: true
    anchorLeft: true
    anchorRight: true
    exclusiveZone: -1
    layer: "overlay"
    keyboardFocus: "none"
    scope: "expressive-recording"
    maskEnabled: true
    maskRect: Qt.rect(Math.round(pill.x), Math.round(pill.y), Math.round(pill.width), Math.round(pill.height))

    function formatTime(sec) {
        const m = Math.floor(sec / 60);
        const s = sec % 60;
        return (m < 10 ? "0" : "") + m + ":" + (s < 10 ? "0" : "") + s;
    }

    Timer {
        interval: 1000
        running: true
        repeat: true
        onTriggered: recWin.elapsedSec++
    }

    // Click-through recording region outline (offset 3px outside so it isn't recorded)
    Rectangle {
        visible: recWin.recW >= 4 && recWin.recH >= 4
        x: recWin.recLocalX - 3
        y: recWin.recLocalY - 3
        width: recWin.recW + 6
        height: recWin.recH + 6
        color: "transparent"
        border.width: 2
        border.color: "#EF4444"
    }

    Rectangle {
        id: pill
        anchors.top: parent.top
        anchors.topMargin: 42
        anchors.horizontalCenter: parent.horizontalCenter
        height: 34
        width: rRow.implicitWidth + 24
        radius: 17
        color: Theme.glassSurfaceHigh
        border.width: 1
        border.color: Theme.alpha("#FF5C5C", 0.55)

        RowLayout {
            id: rRow
            anchors.centerIn: parent
            spacing: 8

            Rectangle {
                width: 9
                height: 9
                radius: 4.5
                color: "#FF5C5C"
                SequentialAnimation on opacity {
                    loops: Animation.Infinite
                    NumberAnimation { to: 0.35; duration: 600; easing.type: Easing.InOutQuad }
                    NumberAnimation { to: 1.0; duration: 600; easing.type: Easing.InOutQuad }
                }
            }

            Text {
                text: "REC " + recWin.formatTime(recWin.elapsedSec)
                color: Theme.fgSurface
                font.family: Theme.fontMono
                font.pixelSize: 11
                font.weight: Font.Bold
            }

            Rectangle {
                height: 22
                width: stpTxt.implicitWidth + 14
                radius: 11
                color: stpM.containsMouse ? "#FF6B6B" : "#E5484D"
                Text {
                    id: stpTxt
                    anchors.centerIn: parent
                    text: "Stop"
                    color: "#FFFFFF"
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                    font.weight: Font.DemiBold
                }
                MouseArea {
                    id: stpM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: Core.dispatch("capture.stopRecord", {})
                }
            }
        }
    }
}
