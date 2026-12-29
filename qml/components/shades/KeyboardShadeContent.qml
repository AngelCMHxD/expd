import QtQuick
import QtQuick.Layouts
import "../../theme"

Item {
    id: root
    signal requestClose()
    readonly property real preferredHeight: contentCol.implicitHeight + 30

    readonly property var umb: Core.umbriel || ({})
    readonly property var layouts: umb.keyboardLayouts || []
    readonly property int activeIndex: Number(umb.currentKeyboardLayoutIndex || 0)

    function shortCodeFor(name) {
        const s = String(name || "").toLowerCase();
        if (s.includes("english (uk)") || s.includes("british")) return "GB";
        if (s.includes("english")) return "US";
        if (s.includes("spanish") || s.includes("español")) return "ES";
        if (s.includes("japanese")) return "あ";
        if (s.includes("french")) return "FR";
        if (s.includes("german")) return "DE";
        if (s.includes("portuguese")) return "PT";
        if (s.includes("italian")) return "IT";
        if (s.includes("russian")) return "RU";
        return String(name || "??").slice(0, 2).toUpperCase();
    }

    ColumnLayout {
        id: contentCol
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: 15
        spacing: 14

        Item {
            Layout.fillWidth: true
            Layout.preferredHeight: 30

            Text {
                anchors.centerIn: parent
                text: "Keyboard"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 15
                font.weight: Font.DemiBold
            }

            Rectangle {
                visible: String(root.umb.compositorId || "umbriel") === "umbriel"
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                width: 30
                height: 30
                radius: 15
                color: cfgM.containsMouse ? Theme.surfaceContainerHighest : "transparent"

                Text {
                    anchors.centerIn: parent
                    text: "󰒓"
                    color: Theme.fgSurface
                    font.family: Theme.fontMono
                    font.pixelSize: 18
                }

                MouseArea {
                    id: cfgM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        root.requestClose();
                        Core.dispatch("launcher.runShell", { cmd: "zed ~/.config/umbriel/config.toml || xdg-open ~/.config/umbriel/config.toml" });
                    }
                }
            }
        }

        Column {
            id: layoutList
            Layout.fillWidth: true
            spacing: 3

            Repeater {
                id: layoutRepeater
                model: root.layouts

                delegate: Rectangle {
                    id: kbItem
                    required property string modelData
                    required property int index

                    readonly property bool isActive: index === root.activeIndex
                    readonly property bool isFirst: index === 0
                    readonly property bool isLast: index === layoutRepeater.count - 1

                    width: layoutList.width
                    height: 54

                    topLeftRadius: isActive ? 27 : (isFirst ? 22 : 6)
                    topRightRadius: isActive ? 27 : (isFirst ? 22 : 6)
                    bottomLeftRadius: isActive ? 27 : (isLast ? 22 : 6)
                    bottomRightRadius: isActive ? 27 : (isLast ? 22 : 6)

                    color: isActive
                        ? Theme.primary
                        : (kbM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)

                    scale: kbM.pressed ? 0.97 : 1.0
                    Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                    Behavior on topLeftRadius { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                    Behavior on topRightRadius { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                    Behavior on bottomLeftRadius { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                    Behavior on bottomRightRadius { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                    Behavior on color { ColorAnimation { duration: Motion.fast } }

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 18
                        anchors.rightMargin: 18
                        spacing: 14

                        Text {
                            Layout.preferredWidth: 26
                            horizontalAlignment: Text.AlignHCenter
                            text: root.shortCodeFor(kbItem.modelData)
                            color: kbItem.isActive ? Theme.fgPrimary : Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 12
                            font.weight: Font.DemiBold
                            Behavior on color { ColorAnimation { duration: Motion.fast } }
                        }

                        Text {
                            Layout.fillWidth: true
                            text: kbItem.modelData
                            elide: Text.ElideRight
                            color: kbItem.isActive ? Theme.fgPrimary : Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 14
                            font.weight: kbItem.isActive ? Font.Medium : Font.DemiBold
                            Behavior on color { ColorAnimation { duration: Motion.fast } }
                        }
                    }

                    MouseArea {
                        id: kbM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Core.dispatch("umbriel.switchKeyboardLayout", { index: kbItem.index })
                    }
                }
            }
        }
    }
}
