import QtQuick
import QtQuick.Layouts
import ".."
import "../../theme"

// Exact v1 Android 17 / M3E grouped notification card:
// - Single notification row (with corner app badge on context avatar, hover dismiss, chevron expand, BigPicture & actions)
// - Collapsed group row (app icon + up to 2 single-line previews + hover dismiss + `[ N v ]` expand pill)
// - Expanded group view (header + hairline-divided child rows with individual expand & dismiss)
Item {
    id: grpSlot

    required property int groupCount
    required property real listWidth
    required property string appKey
    required property string appName
    required property string appIcon
    required property string latestTime
    required property int itemCount
    required property string itemsJson
    required property bool removing
    required property bool animateIn
    required property int index

    signal dismissNotification(int id)
    signal dismissGroup(var ids)
    signal openNotification(var item)
    signal invokeAction(int id, string actionId)

    readonly property var items: {
        try { return JSON.parse(itemsJson); }
        catch (e) { return []; }
    }
    readonly property var firstItem: items.length > 0 ? items[0] : null
    readonly property bool isGroup: items.length > 1

    property bool appeared: !animateIn
    property bool expanded: false
    property bool localRemoving: false
    readonly property bool isRemoving: removing || localRemoving
    readonly property bool isShown: appeared && !isRemoving
    readonly property bool isFirst: index === 0
    readonly property bool isLast: index === grpSlot.groupCount - 1

    readonly property real cardInnerHeight: grpCard.implicitHeight
    readonly property real targetHeight: cardInnerHeight + (isLast ? 0 : 3)

    Component.onCompleted: {
        if (animateIn) {
            Qt.callLater(function() {
                if (grpSlot) grpSlot.appeared = true;
            });
        }
    }

    width: grpSlot.listWidth
    height: isShown ? targetHeight : 0
    clip: true

    Behavior on height {
        NumberAnimation {
            duration: 230
            easing.type: Easing.OutCubic
        }
    }

    Timer {
        id: dismissGrpTimer
        interval: 235
        onTriggered: {
            const ids = [];
            for (let i = 0; i < grpSlot.items.length; i++) {
                ids.push(grpSlot.items[i].id);
            }
            if (grpSlot.isGroup) grpSlot.dismissGroup(ids);
            else if (grpSlot.firstItem) grpSlot.dismissNotification(grpSlot.firstItem.id);
        }
    }

    function requestDismissGroup() {
        if (localRemoving) return;
        localRemoving = true;
        dismissGrpTimer.restart();
    }

    // Inline helper component for expanded BigPicture preview
    component BigImagePreview: ClippingRect {
        id: bigImgBox
        property string src: ""
        property bool onlyIfLarge: false

        readonly property bool isLoaded: previewImg.status === Image.Ready
        readonly property bool qualifies: !onlyIfLarge || previewImg.implicitWidth >= 100 || previewImg.implicitHeight >= 100
        readonly property real aspect: (previewImg.implicitWidth > 0 && previewImg.implicitHeight > 0)
            ? (previewImg.implicitHeight / previewImg.implicitWidth)
            : 0.56

        visible: src.length > 0 && isLoaded && qualifies
        Layout.fillWidth: true
        Layout.preferredHeight: visible ? Math.max(88, Math.min(168, Math.round(width * aspect))) : 0
        Layout.topMargin: visible ? 6 : 0
        radius: 14
        color: Theme.surfaceContainerHighest

        Image {
            id: previewImg
            anchors.fill: parent
            source: bigImgBox.src
            fillMode: Image.PreserveAspectCrop
            sourceSize.width: 480
            sourceSize.height: 300
            asynchronous: true
            smooth: true
            mipmap: true
        }
    }

    // Inline helper component for action links
    component ActionRow: Flow {
        id: actFlow
        property int notifId: -1
        property var actions: []

        visible: actions && actions.length > 0
        Layout.fillWidth: true
        Layout.topMargin: visible ? 6 : 0
        spacing: 14

        Repeater {
            model: actFlow.actions || []

            delegate: Text {
                required property var modelData
                text: modelData.label || ""
                color: actM.containsMouse ? Theme.fgSurface : Theme.primary
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.DemiBold
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                MouseArea {
                    id: actM
                    anchors.fill: parent
                    anchors.margins: -4
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: grpSlot.invokeAction(actFlow.notifId, modelData.id || "")
                }
            }
        }
    }

    Rectangle {
        id: grpCard
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        implicitHeight: isGroup
            ? (grpSlot.expanded ? expandedGroupCol.implicitHeight : (collapsedGroupRow.implicitHeight + 24))
            : (singleRow.implicitHeight + 24)
        height: implicitHeight
        clip: true

        Behavior on height {
            NumberAnimation { duration: 240; easing.type: Easing.OutCubic }
        }

        opacity: grpSlot.isShown ? 1.0 : 0.0
        scale: grpSlot.isShown ? 1.0 : 0.92
        transformOrigin: Item.Top

        Behavior on opacity { NumberAnimation { duration: 170; easing.type: Easing.OutQuad } }
        Behavior on scale { SpringAnimation { spring: 11.0; damping: 0.58; epsilon: 0.002 } }

        topLeftRadius: grpSlot.isFirst ? 22 : 6
        topRightRadius: grpSlot.isFirst ? 22 : 6
        bottomLeftRadius: grpSlot.isLast ? 22 : 6
        bottomRightRadius: grpSlot.isLast ? 22 : 6

        Behavior on topLeftRadius { NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
        Behavior on topRightRadius { NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
        Behavior on bottomLeftRadius { NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
        Behavior on bottomRightRadius { NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }

        HoverHandler {
            id: cardHoverHandler
        }

        readonly property bool isCardHovered: cardHoverHandler.hovered
            || cardHover.containsMouse
            || sDismissM.containsMouse || sExpM.containsMouse
            || gCloseM.containsMouse || gPillM.containsMouse

        color: (!grpSlot.expanded && isCardHovered)
            ? Theme.surfaceContainerHighest
            : Theme.surfaceContainerHigh
        Behavior on color { ColorAnimation { duration: Motion.fast } }

        MouseArea {
            id: cardHover
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            onClicked: mouse => {
                if (mouse.button === Qt.RightButton) {
                    grpSlot.requestDismissGroup();
                } else if (grpSlot.isGroup) {
                    if (!grpSlot.expanded) grpSlot.expanded = true;
                } else if (grpSlot.firstItem) {
                    grpSlot.openNotification(grpSlot.firstItem);
                }
            }
        }

        // ── 1. Single notification row ──
        RowLayout {
            id: singleRow
            visible: !grpSlot.isGroup && grpSlot.firstItem !== null
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.leftMargin: 14
            anchors.rightMargin: 12
            anchors.topMargin: 12
            spacing: 12

            Item {
                Layout.preferredWidth: 38
                Layout.preferredHeight: 38
                Layout.alignment: Qt.AlignTop

                ClippingRect {
                    anchors.centerIn: parent
                    width: 36
                    height: 36
                    radius: 18
                    color: Theme.primaryContainer

                    Image {
                        id: singleIconImg
                        anchors.fill: parent
                        anchors.margins: (grpSlot.firstItem && grpSlot.firstItem.isContextImage) ? 0 : 4
                        visible: grpSlot.firstItem !== null && (grpSlot.firstItem.iconSource || "").length > 0 && status === Image.Ready && implicitWidth > 1 && implicitHeight > 1
                        source: grpSlot.firstItem ? (grpSlot.firstItem.iconSource || "") : ""
                        fillMode: (grpSlot.firstItem && grpSlot.firstItem.isContextImage) ? Image.PreserveAspectCrop : Image.PreserveAspectFit
                        sourceSize.width: 72
                        sourceSize.height: 72
                        asynchronous: true
                        smooth: true
                        mipmap: true
                    }

                    Text {
                        anchors.centerIn: parent
                        visible: !singleIconImg.visible
                        text: "󰂚"
                        color: Theme.fgPrimaryContainer
                        font.family: Theme.fontMono
                        font.pixelSize: 16
                    }
                }

                Rectangle {
                    visible: grpSlot.firstItem !== null
                        && grpSlot.firstItem.isContextImage
                        && (grpSlot.firstItem.appBadgeSource || "").length > 0
                        && singleBadgeImg.status === Image.Ready && singleBadgeImg.implicitWidth > 1 && singleBadgeImg.implicitHeight > 1
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    width: 16
                    height: 16
                    radius: 8
                    color: Theme.surfaceContainerHigh
                    border.width: 1.5
                    border.color: Theme.surfaceContainerHigh

                    Image {
                        id: singleBadgeImg
                        anchors.centerIn: parent
                        width: 11
                        height: 11
                        sourceSize.width: 22
                        sourceSize.height: 22
                        asynchronous: true
                        smooth: true
                        mipmap: true
                        source: grpSlot.firstItem ? (grpSlot.firstItem.appBadgeSource || "") : ""
                    }
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                Layout.minimumWidth: 0
                spacing: 2

                RowLayout {
                    Layout.fillWidth: true
                    Layout.minimumWidth: 0
                    spacing: 6

                    ColumnLayout {
                        Layout.fillWidth: true
                        Layout.minimumWidth: 0
                        spacing: 2

                        Text {
                            visible: grpSlot.expanded && grpSlot.firstItem !== null && grpSlot.firstItem.summary !== grpSlot.appName
                            Layout.fillWidth: true
                            Layout.minimumWidth: 0
                            elide: Text.ElideRight
                            text: grpSlot.appName + "  ·  " + grpSlot.latestTime
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                        }

                        RowLayout {
                            Layout.fillWidth: true
                            Layout.minimumWidth: 0
                            spacing: 5

                            Text {
                                Layout.fillWidth: true
                                Layout.minimumWidth: 0
                                Layout.maximumWidth: implicitWidth
                                text: grpSlot.firstItem ? (grpSlot.firstItem.summary || grpSlot.appName) : ""
                                elide: Text.ElideRight
                                color: Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 12
                                font.weight: Font.DemiBold
                            }

                            Text {
                                visible: !grpSlot.expanded || (grpSlot.firstItem !== null && grpSlot.firstItem.summary === grpSlot.appName)
                                text: "·  " + grpSlot.latestTime
                                color: Theme.fgSurfaceVariant
                                font.family: Theme.fontSans
                                font.pixelSize: 11
                            }

                            Item { Layout.fillWidth: true }
                        }
                    }

                    Rectangle {
                        Layout.preferredWidth: 24
                        Layout.preferredHeight: 24
                        Layout.alignment: Qt.AlignTop
                        radius: 12
                        readonly property bool shown: grpCard.isCardHovered
                        opacity: shown ? 1.0 : 0.0
                        color: Theme.alpha(Theme.fgSurface, 0.10)
                        Behavior on opacity { NumberAnimation { duration: 120 } }

                        Rectangle {
                            anchors.fill: parent
                            radius: parent.radius
                            color: Theme.primaryContainer
                            opacity: sDismissM.containsMouse ? 1.0 : 0.0
                            Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }
                        }

                        Text {
                            anchors.centerIn: parent
                            text: "󰅖"
                            color: sDismissM.containsMouse ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                            font.family: Theme.fontMono
                            font.pixelSize: 11
                        }

                        MouseArea {
                            id: sDismissM
                            anchors.fill: parent
                            hoverEnabled: true
                            enabled: parent.shown
                            cursorShape: Qt.PointingHandCursor
                            onClicked: grpSlot.requestDismissGroup()
                        }
                    }

                    Rectangle {
                        Layout.preferredWidth: 24
                        Layout.preferredHeight: 24
                        Layout.alignment: Qt.AlignTop
                        radius: 12
                        color: Theme.alpha(Theme.fgSurface, 0.10)

                        Rectangle {
                            anchors.fill: parent
                            radius: parent.radius
                            color: Theme.surfaceContainerHighest
                            opacity: sExpM.containsMouse ? 1.0 : 0.0
                            Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }
                        }

                        Text {
                            anchors.centerIn: parent
                            text: grpSlot.expanded ? "󰅃" : "󰅀"
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontMono
                            font.pixelSize: 12
                        }

                        MouseArea {
                            id: sExpM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: grpSlot.expanded = !grpSlot.expanded
                        }
                    }
                }

                Text {
                    Layout.fillWidth: true
                    Layout.minimumWidth: 0
                    visible: grpSlot.firstItem !== null && (grpSlot.firstItem.body || "").length > 0
                    text: grpSlot.firstItem ? grpSlot.firstItem.body : ""
                    wrapMode: grpSlot.expanded ? Text.WordWrap : Text.NoWrap
                    maximumLineCount: grpSlot.expanded ? 12 : 1
                    elide: Text.ElideRight
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }

                Item {
                    Layout.fillWidth: true
                    Layout.preferredHeight: grpSlot.expanded ? singleExtraCol.implicitHeight : 0
                    clip: true
                    opacity: grpSlot.expanded ? 1.0 : 0.0

                    Behavior on Layout.preferredHeight {
                        NumberAnimation { duration: 240; easing.type: Easing.OutCubic }
                    }
                    Behavior on opacity {
                        NumberAnimation { duration: 160; easing.type: Easing.OutQuad }
                    }

                    ColumnLayout {
                        id: singleExtraCol
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.top: parent.top
                        spacing: 2

                        BigImagePreview {
                            src: grpSlot.firstItem
                                ? (grpSlot.firstItem.attachmentImage || grpSlot.firstItem.contextImage || "")
                                : ""
                            onlyIfLarge: grpSlot.firstItem ? !(grpSlot.firstItem.attachmentImage || "").length : true
                        }

                        ActionRow {
                            notifId: grpSlot.firstItem ? grpSlot.firstItem.id : -1
                            actions: grpSlot.firstItem ? grpSlot.firstItem.actions : []
                        }
                    }
                }
            }
        }

        // ── 2. Collapsed group row ──
        RowLayout {
            id: collapsedGroupRow
            opacity: (grpSlot.isGroup && !grpSlot.expanded) ? 1.0 : 0.0
            visible: grpSlot.isGroup && opacity > 0.01
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.leftMargin: 14
            anchors.rightMargin: 12
            anchors.topMargin: 12
            spacing: 12

            Behavior on opacity { NumberAnimation { duration: 170; easing.type: Easing.OutQuad } }

            ClippingRect {
                Layout.preferredWidth: 36
                Layout.preferredHeight: 36
                Layout.alignment: Qt.AlignTop
                radius: 18
                color: Theme.primaryContainer

                Image {
                    id: grpAppImg
                    anchors.fill: parent
                    anchors.margins: 4
                    visible: grpSlot.appIcon.length > 0 && status === Image.Ready && implicitWidth > 1 && implicitHeight > 1
                    source: grpSlot.appIcon
                    fillMode: Image.PreserveAspectFit
                    sourceSize.width: 72
                    sourceSize.height: 72
                    asynchronous: true
                    smooth: true
                    mipmap: true
                }

                Text {
                    anchors.centerIn: parent
                    visible: !grpAppImg.visible
                    text: "󰂚"
                    color: Theme.fgPrimaryContainer
                    font.family: Theme.fontMono
                    font.pixelSize: 16
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                Layout.minimumWidth: 0
                spacing: 4

                RowLayout {
                    Layout.fillWidth: true
                    Layout.minimumWidth: 0
                    spacing: 6

                    Text {
                        Layout.fillWidth: true
                        Layout.minimumWidth: 0
                        elide: Text.ElideRight
                        text: grpSlot.appName + "  ·  " + grpSlot.latestTime
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.Medium
                    }

                    Rectangle {
                        Layout.preferredWidth: 22
                        Layout.preferredHeight: 22
                        radius: 11
                        readonly property bool shown: grpCard.isCardHovered
                        opacity: shown ? 1.0 : 0.0
                        color: Theme.alpha(Theme.fgSurface, 0.10)
                        Behavior on opacity { NumberAnimation { duration: 120 } }

                        Rectangle {
                            anchors.fill: parent
                            radius: parent.radius
                            color: Theme.primaryContainer
                            opacity: gCloseM.containsMouse ? 1.0 : 0.0
                            Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }
                        }

                        Text {
                            anchors.centerIn: parent
                            text: "󰅖"
                            color: gCloseM.containsMouse ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                            font.family: Theme.fontMono
                            font.pixelSize: 11
                        }

                        MouseArea {
                            id: gCloseM
                            anchors.fill: parent
                            hoverEnabled: true
                            enabled: parent.shown
                            cursorShape: Qt.PointingHandCursor
                            onClicked: grpSlot.requestDismissGroup()
                        }
                    }

                    Rectangle {
                        Layout.preferredHeight: 22
                        Layout.preferredWidth: gPillRow.implicitWidth + 12
                        radius: 11
                        color: Theme.alpha(Theme.fgSurface, 0.12)

                        Rectangle {
                            anchors.fill: parent
                            radius: parent.radius
                            color: Theme.primaryContainer
                            opacity: (gPillM.containsMouse || grpCard.isCardHovered) ? 1.0 : 0.0
                            Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }
                        }

                        Row {
                            id: gPillRow
                            anchors.centerIn: parent
                            spacing: 3

                            Text {
                                text: grpSlot.itemCount
                                color: (gPillM.containsMouse || grpCard.isCardHovered) ? Theme.fgPrimaryContainer : Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 10
                                font.weight: Font.DemiBold
                            }
                            Text {
                                text: "󰅀"
                                color: (gPillM.containsMouse || grpCard.isCardHovered) ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                                font.family: Theme.fontMono
                                font.pixelSize: 11
                            }
                        }

                        MouseArea {
                            id: gPillM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: grpSlot.expanded = true
                        }
                    }
                }

                Repeater {
                    model: grpSlot.items.slice(0, 2)

                    delegate: RowLayout {
                        required property var modelData
                        Layout.fillWidth: true
                        spacing: 6

                        ClippingRect {
                            visible: Boolean(modelData.isContextImage) && (modelData.iconSource || "").length > 0
                            Layout.preferredWidth: 16
                            Layout.preferredHeight: 16
                            radius: 8
                            color: Theme.surfaceContainerHighest

                            Image {
                                anchors.fill: parent
                                source: modelData.iconSource || ""
                                fillMode: Image.PreserveAspectCrop
                                sourceSize.width: 32
                                sourceSize.height: 32
                                asynchronous: true
                                smooth: true
                                mipmap: true
                            }
                        }

                        Text {
                            readonly property string bodyStr: String(modelData.body || "")
                            Layout.fillWidth: bodyStr.length === 0
                            Layout.maximumWidth: bodyStr.length > 0 ? 130 : -1
                            elide: Text.ElideRight
                            maximumLineCount: 1
                            textFormat: Text.PlainText
                            text: String(modelData.summary || grpSlot.appName)
                            color: Theme.alpha(Theme.fgSurface, 0.90)
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                            font.weight: Font.Medium
                        }

                        Text {
                            readonly property string bodyStr: String(modelData.body || "")
                            visible: bodyStr.length > 0
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                            maximumLineCount: 1
                            textFormat: Text.PlainText
                            text: bodyStr
                            color: Theme.fgSurfaceVariant
                            opacity: 0.85
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                        }
                    }
                }

                Text {
                    visible: grpSlot.itemCount > 2
                    Layout.fillWidth: true
                    text: "+ " + (grpSlot.itemCount - 2) + " more · Click to expand"
                    color: grpCard.isCardHovered ? Theme.primary : Theme.fgSurfaceVariant
                    opacity: grpCard.isCardHovered ? 0.95 : 0.72
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                    font.weight: Font.Medium
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                }
            }
        }

        // ── 3. Expanded group view ──
        ColumnLayout {
            id: expandedGroupCol
            opacity: (grpSlot.isGroup && grpSlot.expanded) ? 1.0 : 0.0
            visible: grpSlot.isGroup && opacity > 0.01
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 0

            Behavior on opacity { NumberAnimation { duration: 170; easing.type: Easing.OutQuad } }

            Item {
                Layout.fillWidth: true
                Layout.preferredHeight: 56

                HoverHandler {
                    id: expHdrHoverHandler
                }

                MouseArea {
                    id: expHdrHover
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                    onClicked: mouse => {
                        if (mouse.button === Qt.RightButton) grpSlot.requestDismissGroup();
                        else grpSlot.expanded = false;
                    }
                }

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 14
                    anchors.rightMargin: 12
                    spacing: 12

                    ClippingRect {
                        Layout.preferredWidth: 36
                        Layout.preferredHeight: 36
                        radius: 18
                        color: Theme.primaryContainer

                        Image {
                            id: expAppImg
                            anchors.fill: parent
                            anchors.margins: 4
                            visible: grpSlot.appIcon.length > 0 && status === Image.Ready && implicitWidth > 1 && implicitHeight > 1
                            source: grpSlot.appIcon
                            fillMode: Image.PreserveAspectFit
                            sourceSize.width: 72
                            sourceSize.height: 72
                            asynchronous: true
                            smooth: true
                            mipmap: true
                        }

                        Text {
                            anchors.centerIn: parent
                            visible: !expAppImg.visible
                            text: "󰂚"
                            color: Theme.fgPrimaryContainer
                            font.family: Theme.fontMono
                            font.pixelSize: 16
                        }
                    }

                    Text {
                        Layout.fillWidth: true
                        Layout.minimumWidth: 0
                        elide: Text.ElideRight
                        text: grpSlot.appName + "  ·  " + grpSlot.latestTime
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                        font.weight: Font.Medium
                    }

                    Rectangle {
                        Layout.preferredWidth: 22
                        Layout.preferredHeight: 22
                        radius: 11
                        readonly property bool shown: expHdrHoverHandler.hovered || expHdrHover.containsMouse || expCloseM.containsMouse || expPillM.containsMouse
                        opacity: shown ? 1.0 : 0.0
                        color: Theme.alpha(Theme.fgSurface, 0.10)
                        Behavior on opacity { NumberAnimation { duration: 120 } }

                        Rectangle {
                            anchors.fill: parent
                            radius: parent.radius
                            color: Theme.primaryContainer
                            opacity: expCloseM.containsMouse ? 1.0 : 0.0
                            Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }
                        }

                        Text {
                            anchors.centerIn: parent
                            text: "󰅖"
                            color: expCloseM.containsMouse ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                            font.family: Theme.fontMono
                            font.pixelSize: 11
                        }

                        MouseArea {
                            id: expCloseM
                            anchors.fill: parent
                            hoverEnabled: true
                            enabled: parent.shown
                            cursorShape: Qt.PointingHandCursor
                            onClicked: grpSlot.requestDismissGroup()
                        }
                    }

                    Rectangle {
                        Layout.preferredHeight: 22
                        Layout.preferredWidth: expPillRow.implicitWidth + 12
                        radius: 11
                        color: Theme.alpha(Theme.fgSurface, 0.12)

                        Rectangle {
                            anchors.fill: parent
                            radius: parent.radius
                            color: Theme.primaryContainer
                            opacity: expPillM.containsMouse ? 1.0 : 0.0
                            Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }
                        }

                        Row {
                            id: expPillRow
                            anchors.centerIn: parent
                            spacing: 3

                            Text {
                                text: grpSlot.itemCount
                                color: expPillM.containsMouse ? Theme.fgPrimaryContainer : Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 10
                                font.weight: Font.DemiBold
                            }
                            Text {
                                text: "󰅃"
                                color: expPillM.containsMouse ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                                font.family: Theme.fontMono
                                font.pixelSize: 11
                            }
                        }

                        MouseArea {
                            id: expPillM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: grpSlot.expanded = false
                        }
                    }
                }
            }

            Repeater {
                model: (grpSlot.isGroup && expandedGroupCol.visible) ? grpSlot.items : []

                delegate: Item {
                    id: childSlot
                    required property var modelData
                    property bool childExpanded: false
                    property bool childRemoving: false

                    readonly property real naturalH: childInner.implicitHeight + 22 + 1
                    Layout.fillWidth: true
                    Layout.preferredHeight: childRemoving ? 0 : naturalH
                    clip: true

                    Behavior on Layout.preferredHeight {
                        NumberAnimation { duration: 210; easing.type: Easing.OutCubic }
                    }

                    Timer {
                        id: childDismissTimer
                        interval: 215
                        onTriggered: grpSlot.dismissNotification(childSlot.modelData.id)
                    }

                    function requestDismissChild() {
                        if (childRemoving) return;
                        if (grpSlot.items.length <= 1) {
                            grpSlot.requestDismissGroup();
                            return;
                        }
                        childRemoving = true;
                        childDismissTimer.restart();
                    }

                    Rectangle {
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.top: parent.top
                        height: 1
                        color: Theme.alpha(Theme.fgSurface, 0.08)
                    }

                    Rectangle {
                        id: childBg
                        anchors.fill: parent
                        anchors.topMargin: 1
                        readonly property bool rowHovered: childHoverHandler.hovered || childHov.containsMouse || cDisM.containsMouse || cExpM.containsMouse
                        color: rowHovered
                            ? Theme.alpha(Theme.fgSurface, 0.05)
                            : Theme.alpha(Theme.fgSurface, 0.0)
                        opacity: childSlot.childRemoving ? 0.0 : 1.0
                        Behavior on opacity { NumberAnimation { duration: 140 } }
                        Behavior on color { ColorAnimation { duration: Motion.fast } }

                        HoverHandler {
                            id: childHoverHandler
                        }

                        MouseArea {
                            id: childHov
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            acceptedButtons: Qt.LeftButton | Qt.RightButton
                            onClicked: mouse => {
                                if (mouse.button === Qt.RightButton) {
                                    childSlot.requestDismissChild();
                                } else {
                                    grpSlot.openNotification(childSlot.modelData);
                                }
                            }
                        }

                        RowLayout {
                            id: childInner
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            anchors.leftMargin: 14
                            anchors.rightMargin: 12
                            anchors.topMargin: 11
                            spacing: 12

                            Item {
                                Layout.preferredWidth: 36
                                Layout.preferredHeight: 36
                                Layout.alignment: Qt.AlignTop

                                ClippingRect {
                                    visible: Boolean(childSlot.modelData.isContextImage) && (childSlot.modelData.iconSource || "").length > 0
                                    anchors.fill: parent
                                    radius: 18
                                    color: Theme.primaryContainer

                                    Image {
                                        anchors.fill: parent
                                        source: childSlot.modelData.iconSource || ""
                                        fillMode: Image.PreserveAspectCrop
                                        sourceSize.width: 72
                                        sourceSize.height: 72
                                        asynchronous: true
                                        smooth: true
                                        mipmap: true
                                    }
                                }
                            }

                            ColumnLayout {
                                Layout.fillWidth: true
                                Layout.minimumWidth: 0
                                spacing: 2

                                RowLayout {
                                    Layout.fillWidth: true
                                    Layout.minimumWidth: 0
                                    spacing: 5

                                    Text {
                                        Layout.fillWidth: true
                                        Layout.minimumWidth: 0
                                        Layout.maximumWidth: implicitWidth
                                        elide: Text.ElideRight
                                        text: childSlot.modelData.summary || grpSlot.appName
                                        color: Theme.fgSurface
                                        font.family: Theme.fontSans
                                        font.pixelSize: 12
                                        font.weight: Font.DemiBold
                                    }

                                    Text {
                                        text: "·  " + childSlot.modelData.time
                                        color: Theme.fgSurfaceVariant
                                        font.family: Theme.fontSans
                                        font.pixelSize: 11
                                    }

                                    Item { Layout.fillWidth: true }
                                }

                                Text {
                                    Layout.fillWidth: true
                                    Layout.minimumWidth: 0
                                    visible: (childSlot.modelData.body || "").length > 0
                                    text: childSlot.modelData.body
                                    wrapMode: childSlot.childExpanded ? Text.WordWrap : Text.NoWrap
                                    maximumLineCount: childSlot.childExpanded ? 12 : 1
                                    elide: Text.ElideRight
                                    color: Theme.fgSurfaceVariant
                                    font.family: Theme.fontSans
                                    font.pixelSize: 11
                                }

                                Item {
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: childSlot.childExpanded ? childExtraCol.implicitHeight : 0
                                    clip: true
                                    opacity: childSlot.childExpanded ? 1.0 : 0.0

                                    Behavior on Layout.preferredHeight {
                                        NumberAnimation { duration: 240; easing.type: Easing.OutCubic }
                                    }
                                    Behavior on opacity {
                                        NumberAnimation { duration: 160; easing.type: Easing.OutQuad }
                                    }

                                    ColumnLayout {
                                        id: childExtraCol
                                        anchors.left: parent.left
                                        anchors.right: parent.right
                                        anchors.top: parent.top
                                        spacing: 2

                                        BigImagePreview {
                                            src: childSlot.modelData.attachmentImage || childSlot.modelData.contextImage || ""
                                            onlyIfLarge: !(childSlot.modelData.attachmentImage || "").length
                                        }

                                        ActionRow {
                                            notifId: childSlot.modelData.id
                                            actions: childSlot.modelData.actions
                                        }
                                    }
                                }
                            }

                            Rectangle {
                                Layout.preferredWidth: 24
                                Layout.preferredHeight: 24
                                Layout.alignment: Qt.AlignTop
                                radius: 12
                                readonly property bool shown: childBg.rowHovered
                                opacity: shown ? 1.0 : 0.0
                                color: Theme.alpha(Theme.fgSurface, 0.10)
                                Behavior on opacity { NumberAnimation { duration: 120 } }

                                Rectangle {
                                    anchors.fill: parent
                                    radius: parent.radius
                                    color: Theme.primaryContainer
                                    opacity: cDisM.containsMouse ? 1.0 : 0.0
                                    Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }
                                }

                                Text {
                                    anchors.centerIn: parent
                                    text: "󰅖"
                                    color: cDisM.containsMouse ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                                    font.family: Theme.fontMono
                                    font.pixelSize: 11
                                }

                                MouseArea {
                                    id: cDisM
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    enabled: parent.shown
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: childSlot.requestDismissChild()
                                }
                            }

                            Rectangle {
                                Layout.preferredWidth: 24
                                Layout.preferredHeight: 24
                                Layout.alignment: Qt.AlignTop
                                radius: 12
                                color: Theme.alpha(Theme.fgSurface, 0.10)

                                Rectangle {
                                    anchors.fill: parent
                                    radius: parent.radius
                                    color: Theme.surfaceContainerHighest
                                    opacity: cExpM.containsMouse ? 1.0 : 0.0
                                    Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }
                                }

                                Text {
                                    anchors.centerIn: parent
                                    text: childSlot.childExpanded ? "󰅃" : "󰅀"
                                    color: Theme.fgSurfaceVariant
                                    font.family: Theme.fontMono
                                    font.pixelSize: 12
                                }

                                MouseArea {
                                    id: cExpM
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: childSlot.childExpanded = !childSlot.childExpanded
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
