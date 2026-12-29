import QtQuick
import QtQuick.Layouts
import ".."
import "../../theme"

ColumnLayout {
    id: root
    spacing: 16

    signal openSysMon()

    readonly property var cfg: Core.config || ({})
    readonly property bool devMode: Boolean(cfg.updatesDevMode)
    readonly property bool autoCompile: Boolean(cfg.updatesAutoCompile)
    readonly property var upd: Core.updates || ({})
    readonly property bool repoDetected: Boolean(upd.repoDetected)
    readonly property string repoPath: String(upd.repoPath || "")
    readonly property bool runningFromLocal: Boolean(upd.runningFromLocalRepo)
    readonly property string installPrefix: String(upd.installPrefix || "")
    readonly property string pathShadowWarning: String(upd.pathShadowWarning || "")
    readonly property string repoBranch: String(upd.branch || "")
    readonly property string localCommit: String(upd.localCommit || "")
    readonly property bool localDirty: Boolean(upd.localDirty)
    readonly property string activeSource: String(upd.activeSource || "AngelCMHxD/expd")
    readonly property string selectedSource: String(upd.selectedSource || activeSource)
    readonly property bool forkSwitchRequired: Boolean(upd.forkSwitchRequired)
    readonly property bool updateAvailable: Boolean(upd.updateAvailable)
    readonly property int commitsBehind: Number(upd.commitsBehind || 0)
    readonly property int commitsAhead: Number(upd.commitsAhead || 0)
    readonly property string remoteCommit: String(upd.remoteCommit || "")
    readonly property bool hasPrebuiltRelease: Boolean(upd.hasPrebuiltRelease)
    readonly property string releaseTag: String(upd.releaseTag || "")
    readonly property var forksList: (upd.forks && upd.forks.length !== undefined) ? upd.forks : []
    readonly property bool forksLoading: Boolean(upd.forksLoading)
    readonly property bool updChecking: Boolean(upd.checking)
    readonly property bool updBusy: Boolean(upd.busy)
    readonly property string updStage: String(upd.stage || "idle")
    readonly property real updProgress: upd.progress !== undefined ? Number(upd.progress) : 0.0
    readonly property string updStatusText: String(upd.statusText || "")
    readonly property string updDetailText: String(upd.detailText || "")
    readonly property string updError: String(upd.error || "")
    property bool forkDropdownOpen: false

    onVisibleChanged: {
        if (visible && forksList.length === 0 && !forksLoading) {
            Core.dispatch("updates.fetchForks", {});
        }
        if (!visible) forkDropdownOpen = false;
    }

    readonly property var stats: Core.stats || ({})
    readonly property var sm: Core.sysmon || ({})
    readonly property var deps: Core.deps || ({})
    readonly property var depItems: deps.items || ({})
    readonly property bool canInstallDeps: Boolean(deps.canInstall)
    readonly property string pmLabel: String(deps.packageManager || "")
    readonly property string unsupportedReason: String(deps.unsupportedReason || "")
    readonly property string installingKey: String(deps.installing || "")
    readonly property string installError: String(deps.error || "")
    readonly property string installErrorDep: String(deps.errorDep || "")

    component TogglePill: Rectangle {
        id: tp
        property bool checked: false
        property bool enabled: true
        signal toggled()

        opacity: enabled ? 1.0 : 0.45
        Layout.preferredWidth: 46
        Layout.preferredHeight: 26
        radius: 13
        color: checked ? Theme.primary : Theme.surfaceContainerHighest
        Behavior on color { ColorAnimation { duration: Motion.fast } }

        Rectangle {
            width: 20
            height: 20
            radius: 10
            y: 3
            x: tp.checked ? 23 : 3
            color: tp.checked ? Theme.fgPrimary : Theme.fgSurfaceVariant
            Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 } }
            Behavior on color { ColorAnimation { duration: Motion.fast } }
        }

        MouseArea {
            anchors.fill: parent
            enabled: tp.enabled
            cursorShape: tp.enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
            onClicked: {
                const next = !tp.checked;
                tp.toggled();
                Core.playSound("toggleSwitch", next ? 1.0 : 0.0);
            }
        }
    }

    component SettingCard: Rectangle {
        default property alias body: col.data
        Layout.fillWidth: true
        radius: 18
        color: Theme.surfaceContainerLow
        border.width: 1
        border.color: Theme.alpha(Theme.outlineVariant, 0.35)
        implicitHeight: col.implicitHeight + 28
        clip: true
        Behavior on implicitHeight { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }
        ColumnLayout {
            id: col
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 14
            spacing: 10
        }
    }

    component InfoRow: RowLayout {
        property string label: ""
        property string value: ""
        Layout.fillWidth: true
        Text {
            text: label
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 12
        }
        Item { Layout.fillWidth: true }
        Text {
            text: value
            color: Theme.fgSurface
            font.family: Theme.fontMono
            font.pixelSize: 11
            font.weight: Font.Medium
        }
    }

    ColumnLayout {
        spacing: 2
        Text {
            text: "System"
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 22
            font.weight: Font.DemiBold
        }
        Text {
            text: "Shell runtime, memory footprint, and quick diagnostics"
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 12
        }
    }

    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Text {
                text: "expd"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 13
                font.weight: Font.DemiBold
            }
            Item { Layout.fillWidth: true }
            Rectangle {
                Layout.preferredWidth: sysRestartRow.implicitWidth + 20
                Layout.preferredHeight: 28
                radius: 14
                color: sysRestartM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                scale: sysRestartM.pressed ? 0.95 : 1.0
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

                Row {
                    id: sysRestartRow
                    anchors.centerIn: parent
                    spacing: 6
                    VectorIcon {
                        anchors.verticalCenter: parent.verticalCenter
                        name: "refresh"
                        iconSize: 13
                        color: Theme.fgSurface
                    }
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        text: "Restart"
                        color: Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.Medium
                    }
                }

                MouseArea {
                    id: sysRestartM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: Core.restartShell()
                }
            }
        }
        InfoRow { label: "Memory (PSS)"; value: root.stats.pss ? (Number(root.stats.pss).toFixed(1) + " MiB") : "…" }
        InfoRow { label: "Memory (RSS)"; value: root.stats.rss ? (Number(root.stats.rss).toFixed(1) + " MiB") : "…" }
        InfoRow { label: "Mode"; value: Core.sideBySide ? "Side-by-side" : "Standalone" }
        InfoRow { label: "Config path"; value: "~/.config/expd/config.toml" }
    }

    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            Text {
                text: "Updates & Dev Mode"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 13
                font.weight: Font.DemiBold
            }

            // Live status pill
            Rectangle {
                readonly property string badgeText: root.updBusy
                    ? "Updating…"
                    : (root.forkSwitchRequired
                        ? "Update required"
                        : (root.commitsBehind > 0
                            ? (root.commitsBehind + " update" + (root.commitsBehind > 1 ? "s" : ""))
                            : (root.updChecking ? "Checking…" : "Up to date")))
                readonly property color badgeBg: (root.updBusy || root.forkSwitchRequired || root.commitsBehind > 0)
                    ? Theme.alpha(Theme.primary, 0.18)
                    : (root.updChecking ? Theme.surfaceContainerHigh : Theme.alpha("#52D874", 0.16))
                readonly property color badgeFg: (root.updBusy || root.forkSwitchRequired || root.commitsBehind > 0)
                    ? Theme.primary
                    : (root.updChecking ? Theme.fgSurfaceVariant : "#52D874")
                Layout.preferredHeight: 20
                Layout.preferredWidth: updBadgeTxt.implicitWidth + 14
                radius: 10
                color: badgeBg
                Text {
                    id: updBadgeTxt
                    anchors.centerIn: parent
                    text: parent.badgeText
                    color: parent.badgeFg
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                    font.weight: Font.DemiBold
                }
            }

            Item { Layout.fillWidth: true }

            // Check for updates button
            Rectangle {
                Layout.preferredHeight: 28
                Layout.preferredWidth: chkUpdTxt.implicitWidth + 18
                radius: 14
                opacity: (root.updBusy || root.updChecking) ? 0.5 : 1.0
                color: chkUpdM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                Text {
                    id: chkUpdTxt
                    anchors.centerIn: parent
                    text: root.updChecking ? "Checking…" : "Check"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.Medium
                }
                MouseArea {
                    id: chkUpdM
                    anchors.fill: parent
                    enabled: !root.updBusy && !root.updChecking
                    hoverEnabled: true
                    cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                    onClicked: {
                        Core.playSound("settingsButton", 0);
                        Core.dispatch("updates.fetchForks", {});
                        Core.dispatch("updates.check", {});
                    }
                }
            }

            // Primary Update / Switch / Rebuild CTA
            Rectangle {
                readonly property bool isUpToDateLocal: !root.updBusy
                    && !root.forkSwitchRequired
                    && root.commitsBehind === 0
                    && root.repoDetected
                    && root.runningFromLocal
                readonly property bool isActionable: !root.updBusy && !isUpToDateLocal
                readonly property bool isProminent: root.forkSwitchRequired || root.commitsBehind > 0
                readonly property string ctaLabel: root.updBusy
                    ? "Working…"
                    : (root.forkSwitchRequired
                        ? "Switch & Update"
                        : (root.commitsBehind > 0
                            ? ((root.devMode || root.runningFromLocal || !root.hasPrebuiltRelease) ? "Update & Build" : "Download Update")
                            : (!root.repoDetected
                                ? ((root.hasPrebuiltRelease && !root.devMode) ? "Reinstall Release" : "Clone & Build")
                                : (root.runningFromLocal
                                    ? "Up to date"
                                    : (root.installPrefix.length > 0 ? "Rebuild & Install" : "Rebuild & Link")))))
                Layout.preferredWidth: pullBuildTxt.implicitWidth + 20
                Layout.preferredHeight: 28
                radius: 14
                opacity: isActionable ? 1.0 : 0.55
                color: !isActionable
                    ? Theme.surfaceContainerHigh
                    : (isProminent
                        ? Theme.primary
                        : (pullBuildM.containsMouse ? Theme.primary : Theme.primaryContainer))
                Text {
                    id: pullBuildTxt
                    anchors.centerIn: parent
                    text: parent.ctaLabel
                    color: !parent.isActionable
                        ? Theme.fgSurfaceVariant
                        : ((parent.isProminent || pullBuildM.containsMouse)
                            ? Theme.fgPrimary
                            : Theme.fgPrimaryContainer)
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                }
                MouseArea {
                    id: pullBuildM
                    anchors.fill: parent
                    enabled: parent.isActionable
                    hoverEnabled: true
                    cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                    onClicked: {
                        Core.playSound("settingsButton", 0);
                        Core.dispatch("updates.apply", { forceSwitch: false });
                    }
                }
            }
        }

        // Local git repository detection card (always clear even if devMode is toggled off)
        Rectangle {
            Layout.fillWidth: true
            implicitHeight: repoInfoCol.implicitHeight + 16
            radius: 12
            color: Theme.surfaceContainerHigh

            ColumnLayout {
                id: repoInfoCol
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.margins: 8
                spacing: 4

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6
                    Rectangle {
                        width: 8; height: 8; radius: 4
                        color: root.repoDetected ? "#52D874" : Theme.outlineVariant
                    }
                    Text {
                        text: root.repoDetected
                            ? "Local repository detected"
                            : "Auto-managed source (plug & play)"
                        color: Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
                    }
                    Rectangle {
                        visible: root.runningFromLocal
                        height: 16
                        width: localRunTxt.implicitWidth + 10
                        radius: 8
                        color: Theme.alpha(Theme.primary, 0.16)
                        Text {
                            id: localRunTxt
                            anchors.centerIn: parent
                            text: "Running local build"
                            color: Theme.primary
                            font.family: Theme.fontSans
                            font.pixelSize: 9
                            font.weight: Font.DemiBold
                        }
                    }
                    Rectangle {
                        visible: !root.runningFromLocal && root.installPrefix.length > 0
                        height: 16
                        width: sysRunTxt.implicitWidth + 10
                        radius: 8
                        color: Theme.surfaceContainerHighest
                        Text {
                            id: sysRunTxt
                            anchors.centerIn: parent
                            text: "System install (" + root.installPrefix + ")"
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 9
                            font.weight: Font.DemiBold
                        }
                    }
                    Rectangle {
                        visible: root.localDirty
                        height: 16
                        width: dirtyTxt.implicitWidth + 10
                        radius: 8
                        color: Theme.alpha(Theme.error, 0.18)
                        Text {
                            id: dirtyTxt
                            anchors.centerIn: parent
                            text: "Uncommitted changes"
                            color: Theme.error
                            font.family: Theme.fontSans
                            font.pixelSize: 9
                            font.weight: Font.DemiBold
                        }
                    }
                    Item { Layout.fillWidth: true }
                    Text {
                        visible: root.localCommit.length > 0
                        text: (root.repoBranch.length > 0 ? (root.repoBranch + " @ ") : "") + root.localCommit
                        color: Theme.primary
                        font.family: Theme.fontMono
                        font.pixelSize: 10
                        font.weight: Font.DemiBold
                    }
                }

                Text {
                    visible: root.repoDetected
                    Layout.fillWidth: true
                    elide: Text.ElideMiddle
                    text: root.repoPath + " · Active source: " + root.activeSource
                        + (root.commitsAhead > 0 ? (" · " + root.commitsAhead + " local unpushed commit(s)") : "")
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontMono
                    font.pixelSize: 10
                }

                Text {
                    visible: !root.repoDetected
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: "No local git checkout yet. Switching forks or updating will automatically clone into ~/.local/share/expd/src, compile in background, and update your installation."
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                }
            }
        }

        // Duplicate / shadowed expd binary warning
        Rectangle {
            visible: root.pathShadowWarning.length > 0
            Layout.fillWidth: true
            implicitHeight: pathWarnTxt.implicitHeight + 16
            radius: 12
            color: Theme.alpha(Theme.error, 0.12)
            border.width: 1
            border.color: Theme.alpha(Theme.error, 0.4)

            Text {
                id: pathWarnTxt
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.margins: 8
                wrapMode: Text.WordWrap
                text: root.pathShadowWarning
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 10
            }
        }

        // GitHub Fork / Source dropdown selector
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 6

            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 1
                    Text {
                        text: "Update source (GitHub repository / fork)"
                        color: Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                        font.weight: Font.Medium
                    }
                    Text {
                        text: root.hasPrebuiltRelease
                            ? ("Prebuilt release available (" + root.releaseTag + ")")
                            : "Builds from source on this repository"
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 10
                    }
                }

                Rectangle {
                    Layout.preferredHeight: 30
                    Layout.preferredWidth: Math.min(260, forkBtnRow.implicitWidth + 22)
                    radius: 15
                    color: root.forkDropdownOpen
                        ? Theme.primaryContainer
                        : (forkBtnM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                    border.width: root.forkDropdownOpen ? 1 : 0
                    border.color: Theme.alpha(Theme.primary, 0.5)

                    RowLayout {
                        id: forkBtnRow
                        anchors.centerIn: parent
                        spacing: 6
                        Text {
                            text: root.selectedSource
                            color: root.forkDropdownOpen ? Theme.fgPrimaryContainer : Theme.fgSurface
                            font.family: Theme.fontMono
                            font.pixelSize: 11
                            font.weight: Font.DemiBold
                        }
                        VectorIcon {
                            name: "chevronDown"
                            iconSize: 11
                            color: root.forkDropdownOpen ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                            rotation: root.forkDropdownOpen ? 180 : 0
                            Behavior on rotation { NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
                        }
                    }

                    MouseArea {
                        id: forkBtnM
                        anchors.fill: parent
                        enabled: !root.updBusy
                        hoverEnabled: true
                        cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                        onClicked: {
                            root.forkDropdownOpen = !root.forkDropdownOpen;
                            if (root.forkDropdownOpen && root.forksList.length <= 1) {
                                Core.dispatch("updates.fetchForks", {});
                            }
                        }
                    }
                }
            }

            // Expandable GitHub forks list + custom fork URL input
            Rectangle {
                visible: root.forkDropdownOpen
                Layout.fillWidth: true
                implicitHeight: forkDropCol.implicitHeight + 16
                radius: 14
                color: Theme.surfaceContainer
                border.width: 1
                border.color: Theme.alpha(Theme.outlineVariant, 0.45)

                ColumnLayout {
                    id: forkDropCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: 8
                    spacing: 6

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 6
                        Text {
                            Layout.fillWidth: true
                            text: root.forksLoading
                                ? "Fetching forks from GitHub…"
                                : ("Available GitHub forks (" + root.forksList.length + ")")
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 10
                            font.weight: Font.DemiBold
                        }
                        Rectangle {
                            Layout.preferredHeight: 22
                            Layout.preferredWidth: rfForkTxt.implicitWidth + 14
                            radius: 11
                            color: rfForkM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                            Text {
                                id: rfForkTxt
                                anchors.centerIn: parent
                                text: "Refresh"
                                color: Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 10
                            }
                            MouseArea {
                                id: rfForkM
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: Core.dispatch("updates.fetchForks", {})
                            }
                        }
                    }

                    ListView {
                        id: forksListView
                        Layout.fillWidth: true
                        Layout.preferredHeight: Math.min(180, contentHeight)
                        spacing: 4
                        clip: true
                        boundsBehavior: Flickable.StopAtBounds
                        model: root.forksList

                        delegate: Rectangle {
                            id: forkItem
                            required property var modelData
                            readonly property string slug: String(modelData.fullName || "")
                            readonly property bool sel: slug.toLowerCase() === root.selectedSource.toLowerCase()
                            readonly property bool isAct: slug.toLowerCase() === root.activeSource.toLowerCase()

                            width: forksListView.width
                            height: 34
                            radius: 10
                            color: sel
                                ? Theme.primaryContainer
                                : (fiM.containsMouse ? Theme.surfaceContainerHighest : "transparent")

                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 10
                                anchors.rightMargin: 10
                                spacing: 6

                                VectorIcon {
                                    visible: forkItem.sel
                                    name: "check"
                                    iconSize: 12
                                    color: Theme.fgPrimaryContainer
                                }

                                Text {
                                    Layout.fillWidth: true
                                    elide: Text.ElideRight
                                    text: forkItem.slug
                                    color: forkItem.sel ? Theme.fgPrimaryContainer : Theme.fgSurface
                                    font.family: Theme.fontMono
                                    font.pixelSize: 11
                                    font.weight: forkItem.sel ? Font.DemiBold : Font.Normal
                                }

                                Rectangle {
                                    visible: Boolean(forkItem.modelData.isUpstream)
                                    height: 16; width: upTag.implicitWidth + 10; radius: 8
                                    color: forkItem.sel ? Theme.alpha(Theme.fgPrimaryContainer, 0.16) : Theme.surfaceContainerHigh
                                    Text { id: upTag; anchors.centerIn: parent; text: "Upstream"; color: forkItem.sel ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 9; font.weight: Font.Medium }
                                }

                                Rectangle {
                                    visible: forkItem.isAct
                                    height: 16; width: actTag.implicitWidth + 10; radius: 8
                                    color: Theme.alpha("#52D874", 0.18)
                                    Text { id: actTag; anchors.centerIn: parent; text: "Installed"; color: "#52D874"; font.family: Theme.fontSans; font.pixelSize: 9; font.weight: Font.DemiBold }
                                }
                            }

                            MouseArea {
                                id: fiM
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    root.forkDropdownOpen = false;
                                    Core.dispatch("updates.selectSource", { source: forkItem.slug });
                                }
                            }
                        }
                    }

                    // Custom GitHub fork URL input
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 6
                        Rectangle {
                            Layout.fillWidth: true
                            Layout.preferredHeight: 30
                            radius: 10
                            color: Theme.surfaceContainerHigh
                            border.width: customForkInput.activeFocus ? 1.5 : 1
                            border.color: customForkInput.activeFocus ? Theme.primary : Theme.alpha(Theme.outlineVariant, 0.4)

                            TextInput {
                                id: customForkInput
                                anchors.fill: parent
                                anchors.leftMargin: 10
                                anchors.rightMargin: 10
                                verticalAlignment: TextInput.AlignVCenter
                                color: Theme.fgSurface
                                font.family: Theme.fontMono
                                font.pixelSize: 11
                                selectByMouse: true
                                clip: true
                                onAccepted: {
                                    if (text.trim().length > 0) {
                                        Core.dispatch("updates.selectSource", { source: text.trim() });
                                        text = "";
                                        root.forkDropdownOpen = false;
                                    }
                                }
                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    visible: customForkInput.text.length === 0
                                    text: "Paste custom fork URL (e.g. https://github.com/user/expd)"
                                    color: Theme.alpha(Theme.fgSurfaceVariant, 0.65)
                                    font.family: Theme.fontSans
                                    font.pixelSize: 10
                                }
                            }
                        }
                        Rectangle {
                            Layout.preferredHeight: 30
                            Layout.preferredWidth: useForkTxt.implicitWidth + 18
                            radius: 10
                            color: Theme.primaryContainer
                            Text {
                                id: useForkTxt
                                anchors.centerIn: parent
                                text: "Use"
                                color: Theme.fgPrimaryContainer
                                font.family: Theme.fontSans
                                font.pixelSize: 11
                                font.weight: Font.DemiBold
                            }
                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    if (customForkInput.text.trim().length > 0) {
                                        Core.dispatch("updates.selectSource", { source: customForkInput.text.trim() });
                                        customForkInput.text = "";
                                        root.forkDropdownOpen = false;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // Mandatory update notice when switching forks
        Rectangle {
            visible: root.forkSwitchRequired && !root.updBusy
            Layout.fillWidth: true
            implicitHeight: swBannerCol.implicitHeight + 18
            radius: 12
            color: Theme.alpha(Theme.primary, 0.14)
            border.width: 1
            border.color: Theme.alpha(Theme.primary, 0.45)

            ColumnLayout {
                id: swBannerCol
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.margins: 9
                spacing: 6

                Text {
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: "Fork changed (" + root.activeSource + " → " + root.selectedSource + "). Updating is required to switch cleanly. The shell keeps running while downloading/building and restarts once finished."
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }

                RowLayout {
                    visible: root.commitsAhead > 0
                    Layout.fillWidth: true
                    spacing: 8
                    Text {
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        text: "Warning: " + root.commitsAhead + " unpushed local commit(s) detected on this branch."
                        color: Theme.error
                        font.family: Theme.fontSans
                        font.pixelSize: 10
                        font.weight: Font.Medium
                    }
                    Rectangle {
                        Layout.preferredHeight: 24
                        Layout.preferredWidth: frcTxt.implicitWidth + 16
                        radius: 12
                        color: Theme.error
                        Text {
                            id: frcTxt
                            anchors.centerIn: parent
                            text: "Force switch"
                            color: Theme.fgError
                            font.family: Theme.fontSans
                            font.pixelSize: 10
                            font.weight: Font.DemiBold
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: Core.dispatch("updates.apply", { forceSwitch: true })
                        }
                    }
                }
            }
        }

        // Live progress bar & build/download readout
        ColumnLayout {
            visible: root.updBusy || root.updStage === "restarting" || root.updStatusText.length > 0 || root.updError.length > 0
            Layout.fillWidth: true
            spacing: 6

            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                Text {
                    Layout.fillWidth: true
                    elide: Text.ElideRight
                    text: root.updError.length > 0 ? root.updError : root.updStatusText
                    color: root.updError.length > 0 ? Theme.error : Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.Medium
                    wrapMode: Text.WordWrap
                }
                Text {
                    visible: root.updBusy && root.updProgress >= 0
                    text: Math.round(Math.max(0, Math.min(1, root.updProgress)) * 100) + "%"
                    color: Theme.primary
                    font.family: Theme.fontMono
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                }
            }

            Rectangle {
                visible: root.updBusy || root.updStage === "restarting"
                Layout.fillWidth: true
                Layout.preferredHeight: 6
                radius: 3
                color: Theme.surfaceContainerHighest
                clip: true

                Rectangle {
                    id: progFill
                    readonly property bool indet: root.updProgress < 0
                    width: indet ? parent.width * 0.35 : (parent.width * Math.max(0.03, Math.min(1.0, root.updProgress)))
                    height: parent.height
                    radius: 3
                    color: Theme.primary
                    x: indet ? indetAnimVal : 0
                    property real indetAnimVal: 0

                    Behavior on width {
                        enabled: !progFill.indet
                        NumberAnimation { duration: 180; easing.type: Easing.OutCubic }
                    }

                    SequentialAnimation on indetAnimVal {
                        running: progFill.indet && root.updBusy
                        loops: Animation.Infinite
                        NumberAnimation { from: -progFill.width; to: progFill.parent.width; duration: 1100; easing.type: Easing.InOutQuad }
                    }
                }
            }

            Text {
                visible: root.updDetailText.length > 0
                Layout.fillWidth: true
                elide: Text.ElideRight
                text: root.updDetailText
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontMono
                font.pixelSize: 10
            }
        }

        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Theme.alpha(Theme.outlineVariant, 0.3) }

        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1
                Text {
                    text: "Dev mode (prefer local source build)"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }
                Text {
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: root.repoDetected
                        ? "Compile incrementally from your local repo instead of downloading prebuilt release binaries"
                        : "Requires a local git clone of expd (~/Projects/expd or ~/.local/share/expd/src)"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }
            TogglePill {
                checked: root.devMode
                onToggled: Core.dispatch("config.set", { updatesDevMode: !root.devMode })
            }
        }

        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Theme.alpha(Theme.outlineVariant, 0.3) }

        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1
                Text {
                    text: "Auto-compile on new commits"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }
                Text {
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: "Automatically pull & incrementally build (low CPU/IO priority) when " + root.selectedSource + " has new commits"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }
            TogglePill {
                checked: root.autoCompile
                enabled: root.devMode && root.repoDetected
                onToggled: Core.dispatch("config.set", { updatesAutoCompile: !root.autoCompile })
            }
        }
    }

    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            ColumnLayout {
                spacing: 1
                Text {
                    text: "System Monitor"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }
                Text {
                    text: "Open live CPU, GPU, memory, and network graphs in Quick Settings"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }
            Item { Layout.fillWidth: true }
            Rectangle {
                Layout.preferredHeight: 30
                Layout.preferredWidth: openTxt.implicitWidth + 22
                radius: 15
                color: openM.containsMouse ? Theme.primary : Theme.primaryContainer
                Text {
                    id: openTxt
                    anchors.centerIn: parent
                    text: "Open monitor"
                    color: openM.containsMouse ? Theme.fgPrimary : Theme.fgPrimaryContainer
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                }
                MouseArea {
                    id: openM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onEntered: Core.playSound("hover", 0)
                    onClicked: {
                        Core.playSound("settingsButton", 0);
                        root.openSysMon();
                    }
                }
            }
        }
    }

    // Dependency status overview
    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            Text {
                text: "Dependencies"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 13
                font.weight: Font.DemiBold
            }
            Rectangle {
                visible: root.pmLabel.length > 0
                Layout.preferredHeight: 18
                Layout.preferredWidth: pmTxt.implicitWidth + 12
                radius: 9
                color: Theme.surfaceContainerHigh
                Text {
                    id: pmTxt
                    anchors.centerIn: parent
                    text: root.pmLabel
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontMono
                    font.pixelSize: 9
                    font.weight: Font.Medium
                }
            }
            Item { Layout.fillWidth: true }
            Rectangle {
                Layout.preferredHeight: 26
                Layout.preferredWidth: rfTxt.implicitWidth + 16
                radius: 13
                color: rfM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                Text {
                    id: rfTxt
                    anchors.centerIn: parent
                    text: "Refresh"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                    font.weight: Font.Medium
                }
                MouseArea {
                    id: rfM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onEntered: Core.playSound("hover", 0)
                    onClicked: {
                        Core.playSound("settingsButton", 0);
                        Core.dispatch("deps.refresh", {});
                    }
                }
            }
        }

        Text {
            visible: !root.canInstallDeps && root.unsupportedReason.length > 0
            Layout.fillWidth: true
            text: root.unsupportedReason
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 10
            wrapMode: Text.WordWrap
        }

        Repeater {
            model: [
                { key: "awww", pkgs: ["awww"], name: "awww", role: "Low-RAM animated wallpaper backend" },
                { key: "wfRecorder", pkgs: ["wf-recorder"], name: "wf-recorder", role: "Screen recording" },
                { key: "goa", pkgs: ["gnome-online-accounts", "gnome-online-accounts-gtk"], name: "gnome-online-accounts(-gtk)", role: "Google Calendar sync" }
            ]
            delegate: ColumnLayout {
                required property var modelData
                readonly property var info: root.depItems[modelData.key] || ({})
                readonly property bool ok: Boolean(root.deps[modelData.key])
                readonly property bool supported: info.supported === undefined ? true : Boolean(info.supported)
                readonly property string hint: String(info.hint || "")
                readonly property bool isInst: root.installingKey === modelData.key || modelData.pkgs.indexOf(root.installingKey) !== -1
                readonly property bool hasRowErr: root.installError.length > 0 && (root.installErrorDep === modelData.key || modelData.pkgs.indexOf(root.installErrorDep) !== -1)
                Layout.fillWidth: true
                spacing: 2

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8
                    Rectangle { width: 8; height: 8; radius: 4; color: ok ? "#52D874" : Theme.outlineVariant }
                    Text { text: modelData.name; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 11; font.weight: Font.Medium }
                    Text { text: modelData.role; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
                    Item { Layout.fillWidth: true }
                    Text { visible: ok; text: "Installed"; color: "#52D874"; font.family: Theme.fontSans; font.pixelSize: 10; font.weight: Font.DemiBold }
                    Rectangle {
                        visible: !ok && root.canInstallDeps && supported
                        Layout.preferredHeight: 24; Layout.preferredWidth: depBtnRow.implicitWidth + 16; radius: 12
                        color: isInst ? Theme.surfaceContainerHighest : (depInstM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                        border.width: 1
                        border.color: Theme.alpha(Theme.outlineVariant, 0.45)
                        opacity: (root.installingKey.length > 0 && !isInst) ? 0.5 : 1.0
                        Behavior on color { ColorAnimation { duration: Motion.fast } }
                        RowLayout {
                            id: depBtnRow
                            anchors.centerIn: parent
                            spacing: 5
                            Canvas {
                                id: depSpin
                                visible: isInst
                                Layout.preferredWidth: 11
                                Layout.preferredHeight: 11
                                property color col: Theme.primary
                                onColChanged: requestPaint()
                                onVisibleChanged: if (visible) requestPaint()
                                Component.onCompleted: requestPaint()
                                onPaint: {
                                    const ctx = getContext("2d");
                                    ctx.clearRect(0, 0, width, height);
                                    ctx.strokeStyle = col;
                                    ctx.lineWidth = 1.6;
                                    ctx.lineCap = "round";
                                    ctx.beginPath();
                                    ctx.arc(width / 2, height / 2, 3.8, 0, Math.PI * 1.45, false);
                                    ctx.stroke();
                                }
                                RotationAnimation on rotation {
                                    from: 0; to: 360; duration: 850
                                    loops: Animation.Infinite
                                    running: depSpin.visible
                                }
                            }
                            Text {
                                text: isInst ? "Installing…" : "Install"
                                color: Theme.fgSurface
                                font.family: Theme.fontSans; font.pixelSize: 10; font.weight: Font.Medium
                            }
                        }
                        MouseArea {
                            id: depInstM
                            anchors.fill: parent; hoverEnabled: true
                            enabled: root.installingKey.length === 0
                            cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                            onEntered: Core.playSound("hover", 0)
                            onClicked: {
                                Core.playSound("settingsButton", 0);
                                Core.dispatch("deps.install", { ids: [modelData.key] });
                            }
                        }
                    }
                    Text {
                        visible: !ok && (!root.canInstallDeps || !supported)
                        text: !supported ? "Manual" : "Not installed"
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 10
                        font.weight: Font.Medium
                    }
                }

                Text {
                    visible: (!ok && (hasRowErr || (!supported && hint.length > 0)))
                        || (ok && modelData.key === "goa" && !Boolean(root.deps.goaGtk))
                    Layout.fillWidth: true
                    Layout.leftMargin: 16
                    text: hasRowErr
                        ? root.installError
                        : (ok && modelData.key === "goa" && !Boolean(root.deps.goaGtk)
                            ? "Daemon installed; install gnome-online-accounts-gtk for a standalone accounts window."
                            : hint)
                    color: hasRowErr ? Theme.error : Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                    wrapMode: Text.WordWrap
                }
            }
        }

        Text {
            visible: root.installError.length > 0 && root.installErrorDep.length === 0
            Layout.fillWidth: true
            text: root.installError
            color: Theme.error
            font.family: Theme.fontSans
            font.pixelSize: 10
            wrapMode: Text.WordWrap
        }
    }
}
