import QtQuick
import QtQuick.Layouts
import "../../theme"

// Direct port of v1's InstallDepBanner.qml — rounded error-tinted pill card with inline
// monospace package names, one-click pkexec pacman Install button, and animated spinner.
Rectangle {
    id: banner
    property string message: ""
    property var packages: []

    readonly property var deps: Core.deps || ({})
    readonly property bool hasPkexecPacman: Boolean(deps.pkexec) && Boolean(deps.pacman)
    readonly property string installingPkg: String(deps.installing || "")
    readonly property bool anyInstalling: installingPkg.length > 0
    readonly property bool isThisInstalling: {
        if (!anyInstalling || !packages || packages.length === 0) return false;
        for (let i = 0; i < packages.length; i++) {
            if (String(packages[i]) === installingPkg) return true;
        }
        return false;
    }
    readonly property bool canClick: hasPkexecPacman && packages && packages.length > 0 && !anyInstalling

    function formatCode(raw) {
        const s = String(raw || "")
            .replace(/&/g, "&amp;")
            .replace(/</g, "&lt;")
            .replace(/>/g, "&gt;");
        const col = String(Theme.error);
        return s.replace(/`([^`]+)`/g, "<font face=\"" + Theme.fontMono + "\" color=\"" + col + "\"><b>$1</b></font>");
    }

    Layout.fillWidth: true
    Layout.preferredHeight: Math.max(42, row.implicitHeight + 14)
    radius: 14
    color: Theme.alpha(Theme.error, 0.14)
    border.width: 1
    border.color: Theme.alpha(Theme.error, 0.35)

    RowLayout {
        id: row
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        anchors.leftMargin: 12
        anchors.rightMargin: 8
        spacing: 8

        Text {
            text: "󰀨"
            color: Theme.error
            font.family: Theme.fontMono
            font.pixelSize: 14
        }

        Text {
            Layout.fillWidth: true
            textFormat: Text.StyledText
            text: banner.formatCode(banner.message)
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 11
            font.weight: Font.Medium
            wrapMode: Text.WordWrap
        }

        Rectangle {
            visible: banner.hasPkexecPacman && banner.packages && banner.packages.length > 0
            Layout.preferredHeight: 28
            Layout.preferredWidth: btnRow.implicitWidth + 18
            radius: 14
            opacity: (banner.anyInstalling && !banner.isThisInstalling) ? 0.5 : 1.0
            color: banner.isThisInstalling
                ? Theme.surfaceContainerHighest
                : (instM.containsMouse ? Qt.lighter(Theme.error, 1.06) : Theme.error)
            scale: (banner.canClick && instM.pressed) ? 0.94 : 1.0
            Behavior on color { ColorAnimation { duration: Motion.fast } }
            Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

            RowLayout {
                id: btnRow
                anchors.centerIn: parent
                spacing: 5

                Text {
                    visible: !banner.isThisInstalling
                    text: "󰇚"
                    color: Theme.fgError
                    font.family: Theme.fontMono
                    font.pixelSize: 12
                }

                Canvas {
                    id: instSpin
                    visible: banner.isThisInstalling
                    Layout.preferredWidth: 13
                    Layout.preferredHeight: 13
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
                        ctx.arc(width / 2, height / 2, 4.5, 0, Math.PI * 1.45, false);
                        ctx.stroke();
                    }
                    RotationAnimation on rotation {
                        from: 0; to: 360; duration: 850
                        loops: Animation.Infinite
                        running: instSpin.visible
                    }
                }

                Text {
                    text: banner.isThisInstalling ? "Installing…" : "Install"
                    color: banner.isThisInstalling ? Theme.fgSurface : Theme.fgError
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                }
            }

            MouseArea {
                id: instM
                anchors.fill: parent
                hoverEnabled: true
                enabled: banner.canClick
                cursorShape: banner.canClick ? Qt.PointingHandCursor : Qt.ArrowCursor
                onClicked: Core.dispatch("deps.install", { packages: banner.packages })
            }
        }
    }
}
