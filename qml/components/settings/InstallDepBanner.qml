import QtQuick
import QtQuick.Layouts
import "../../theme"

// Rounded neutral pill card with inline monospace package names,
// multi-distro one-click pkexec Install button, repo hints, and animated spinner.
Rectangle {
    id: banner
    property string message: ""
    property var depIds: []
    property var packages: []

    readonly property var deps: Core.deps || ({})
    readonly property var items: deps.items || ({})
    readonly property bool canInstallEnv: Boolean(deps.canInstall)
    readonly property string pmLabel: String(deps.packageManager || "")
    readonly property string unsupportedReason: String(deps.unsupportedReason || "")
    readonly property string installingKey: String(deps.installing || "")
    readonly property string errorDep: String(deps.errorDep || "")
    readonly property string errorMsg: String(deps.error || "")
    readonly property bool anyInstalling: installingKey.length > 0
    readonly property bool hasBannerError: {
        if (errorMsg.length === 0) return false;
        if (errorDep.length === 0) return true;
        if (depIds && depIds.indexOf(errorDep) !== -1) return true;
        if (packages && packages.indexOf(errorDep) !== -1) return true;
        return false;
    }

    readonly property bool allSupported: {
        if (depIds && depIds.length > 0) {
            for (let i = 0; i < depIds.length; i++) {
                const info = items[String(depIds[i])];
                if (!info || !info.supported) return false;
            }
            return true;
        }
        return packages && packages.length > 0;
    }

    readonly property string detailHint: {
        if (errorMsg.length > 0) {
            if (errorDep.length === 0) return errorMsg;
            if (depIds && depIds.indexOf(errorDep) !== -1) return errorMsg;
            if (packages && packages.indexOf(errorDep) !== -1) return errorMsg;
        }
        if (depIds && depIds.length > 0) {
            for (let i = 0; i < depIds.length; i++) {
                const info = items[String(depIds[i])];
                if (info && !info.supported && info.hint) return String(info.hint);
            }
        }
        if (!canInstallEnv && unsupportedReason.length > 0) return unsupportedReason;
        return "";
    }

    readonly property bool isThisInstalling: {
        if (!anyInstalling) return false;
        if (depIds && depIds.indexOf(installingKey) !== -1) return true;
        if (packages && packages.indexOf(installingKey) !== -1) return true;
        return false;
    }

    readonly property bool hasPayload: (depIds && depIds.length > 0) || (packages && packages.length > 0)
    readonly property bool showButton: canInstallEnv && allSupported && hasPayload
    readonly property bool canClick: showButton && !anyInstalling

    function formatCode(raw) {
        const s = String(raw || "")
            .replace(/&/g, "&amp;")
            .replace(/</g, "&lt;")
            .replace(/>/g, "&gt;");
        const col = String(Theme.primary);
        return s.replace(/`([^`]+)`/g, "<font face=\"" + Theme.fontMono + "\" color=\"" + col + "\"><b>$1</b></font>");
    }

    Layout.fillWidth: true
    Layout.preferredHeight: Math.max(42, row.implicitHeight + 14)
    radius: 14
    color: banner.hasBannerError ? Theme.alpha(Theme.error, 0.12) : Theme.surfaceContainerLow
    border.width: 1
    border.color: banner.hasBannerError ? Theme.alpha(Theme.error, 0.35) : Theme.alpha(Theme.outlineVariant, 0.4)

    RowLayout {
        id: row
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        anchors.leftMargin: 12
        anchors.rightMargin: 8
        spacing: 8

        Text {
            text: banner.hasBannerError ? "󰀨" : "󰋼"
            color: banner.hasBannerError ? Theme.error : Theme.fgSurfaceVariant
            font.family: Theme.fontMono
            font.pixelSize: 14
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 2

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

            Text {
                Layout.fillWidth: true
                visible: banner.detailHint.length > 0
                textFormat: Text.StyledText
                text: banner.formatCode(banner.detailHint)
                color: banner.hasBannerError ? Theme.error : Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 10
                wrapMode: Text.WordWrap
            }
        }

        Rectangle {
            visible: banner.showButton
            Layout.preferredHeight: 28
            Layout.preferredWidth: btnRow.implicitWidth + 18
            radius: 14
            opacity: (banner.anyInstalling && !banner.isThisInstalling) ? 0.5 : 1.0
            color: banner.isThisInstalling
                ? Theme.surfaceContainerHighest
                : (instM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
            border.width: 1
            border.color: Theme.alpha(Theme.outlineVariant, 0.45)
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
                    color: Theme.fgSurface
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
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.Medium
                }
            }

            MouseArea {
                id: instM
                anchors.fill: parent
                hoverEnabled: true
                enabled: banner.canClick
                cursorShape: banner.canClick ? Qt.PointingHandCursor : Qt.ArrowCursor
                onClicked: {
                    if (banner.depIds && banner.depIds.length > 0) {
                        Core.dispatch("deps.install", { ids: banner.depIds });
                    } else {
                        Core.dispatch("deps.install", { packages: banner.packages });
                    }
                }
            }
        }
    }
}
