import Quickshell
import QtQuick
import QtQuick.Layouts
import "../../theme"
import "../../services"

ColumnLayout {
    id: tabRoot
    Layout.fillWidth: true
    spacing: 12

    // Missing GOA banner with one-click install
    InstallDepBanner {
        visible: !ShellState.hasGoaCalendar
        message: "Install `gnome-online-accounts` & `gnome-online-accounts-gtk` for Google Calendar"
        packages: ["gnome-online-accounts", "gnome-online-accounts-gtk"]
        label: "Google Calendar"
    }

    // Google Calendar (GNOME Online Accounts) — greyed out with tooltip if goa / goa-gtk aren't installed
    Rectangle {
        id: goaBtn
        Layout.fillWidth: true
        Layout.preferredHeight: 42
        radius: 21
        color: (ShellState.hasGoaCalendar && goaBtnM.containsMouse) ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
        opacity: ShellState.hasGoaCalendar ? 1.0 : 0.48
        Behavior on color { ColorAnimation { duration: Motion.fast } }

        // Tooltip when GOA or goa-gtk is missing
        Rectangle {
            visible: !ShellState.hasGoaCalendar && goaBtnM.containsMouse
            z: 10
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottom: parent.top
            anchors.bottomMargin: 4
            width: Math.min(parent.width, goaTipTxt.implicitWidth + 18)
            height: goaTipTxt.implicitHeight + 10
            radius: 10
            color: Theme.surfaceContainerHighest
            border.width: 1
            border.color: Theme.glassBorder

            Text {
                id: goaTipTxt
                anchors.centerIn: parent
                textFormat: Text.StyledText
                text: Theme.formatCode("Install `gnome-online-accounts` & `gnome-online-accounts-gtk`")
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 10
                font.weight: Font.Medium
            }
        }

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 14
            anchors.rightMargin: 14
            spacing: 10

            Text { text: "󰊭"; color: Theme.primary; font.family: Theme.fontMono; font.pixelSize: 16 }
            Text {
                Layout.fillWidth: true
                text: "Google Calendar"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.Medium
            }
            Text {
                text: CalendarEvents.accounts.length > 0
                    ? (CalendarEvents.accounts.length + " connected")
                    : (ShellState.hasGoaCalendar ? "Connect" : "Unavailable")
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 11
            }
            Text { text: "󰅂"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 15 }
        }

        MouseArea {
            id: goaBtnM
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: ShellState.hasGoaCalendar ? Qt.PointingHandCursor : Qt.ArrowCursor
            onClicked: {
                if (!ShellState.hasGoaCalendar) return;
                ShellState.closeOverlay();
                CalendarEvents.openOnlineAccounts();
            }
        }
    }

    // Umbriel compositor settings button
    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: 50
        radius: 18
        color: umbBtnM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
        Behavior on color { ColorAnimation { duration: Motion.fast } }

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 14
            anchors.rightMargin: 14
            spacing: 10

            Text { text: "󰖲"; color: Theme.primary; font.family: Theme.fontMono; font.pixelSize: 16 }
            Column {
                Layout.fillWidth: true
                spacing: 1
                Text {
                    text: "Umbriel compositor"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.Medium
                }
                Text {
                    text: "Layout, blur, effects, keybinds & displays"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                }
            }
            Text { text: "󰅂"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 16 }
        }

        MouseArea {
            id: umbBtnM
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: ShellState.toggleOverlay("umbriel")
        }
    }

    // Isolate launched apps in separate systemd scopes
    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: 54
        radius: 18
        color: Theme.surfaceContainerHigh

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 14
            anchors.rightMargin: 12
            Column {
                Layout.fillWidth: true
                spacing: 2
                Text {
                    width: parent.width
                    text: "Isolate launched apps"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.Medium
                    elide: Text.ElideRight
                }
                Text {
                    width: parent.width
                    text: "Run apps in separate systemd scopes (OOM safe)"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                    elide: Text.ElideRight
                }
            }
            Rectangle {
                Layout.preferredWidth: 44
                Layout.preferredHeight: 24
                radius: 12
                color: ShellState.isolateLaunchedApps ? Theme.primary : Theme.surfaceContainerHighest
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    x: ShellState.isolateLaunchedApps ? (parent.width - width - 3) : 3
                    width: 18; height: 18; radius: 9
                    color: ShellState.isolateLaunchedApps ? Theme.fgPrimary : Theme.fgSurfaceVariant
                    Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                }
            }
        }
        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: ShellState.isolateLaunchedApps = !ShellState.isolateLaunchedApps
        }
    }

    // Open raw state.json shortcut
    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: 36
        radius: 18
        color: rawCfgM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
        Behavior on color { ColorAnimation { duration: Motion.fast } }

        Text {
            anchors.centerIn: parent
            text: "󰈔  Open settings.json"
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 11
            font.weight: Font.Medium
        }

        MouseArea {
            id: rawCfgM
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: {
                ShellState.closeOverlay();
                Quickshell.execDetached([
                    "sh", "-c",
                    "zed ~/.config/expressive-shell/settings.json || xdg-open ~/.config/expressive-shell/settings.json"
                ]);
            }
        }
    }
}
