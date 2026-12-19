import QtQuick
import "theme"
import "components"

QtObject {
    id: shellRoot

    property string activeOverlay: ""

    function toggleOverlay(name) {
        activeOverlay = (activeOverlay === name) ? "" : name;
    }

    function closeOverlay() {
        activeOverlay = "";
    }

    property TopBar topBar: TopBar {
        activeOverlay: shellRoot.activeOverlay
        onToggleOverlay: name => shellRoot.toggleOverlay(name)
        onCloseOverlay: shellRoot.closeOverlay()
    }

    property BottomDock bottomDock: BottomDock {
        bottomOverlayOpen: shellRoot.activeOverlay === "launcher"
            || shellRoot.activeOverlay === "wallpapers"
            || shellRoot.activeOverlay === "session"
        onToggleLauncher: shellRoot.toggleOverlay("launcher")
    }

    property Connections ipcConn: Connections {
        target: Core
        function onIpcCommand(cmd) {
            if (cmd === "close") {
                shellRoot.closeOverlay();
            } else if (cmd === "toggle launcher" || cmd === "launcher") {
                shellRoot.toggleOverlay("launcher");
            } else if (cmd === "toggle wallpapers" || cmd === "wallpapers") {
                shellRoot.toggleOverlay("wallpapers");
            } else if (cmd === "toggle session" || cmd === "session") {
                shellRoot.toggleOverlay("session");
            } else if (cmd === "toggle qs" || cmd === "toggle quicksettings") {
                shellRoot.toggleOverlay("qs");
            } else if (cmd === "toggle calendar") {
                shellRoot.toggleOverlay("calendar");
            } else if (cmd === "toggle media") {
                shellRoot.toggleOverlay("media");
            } else if (cmd === "toggle notifications" || cmd === "toggle notifs") {
                shellRoot.toggleOverlay("notifications");
            } else if (cmd === "toggle dock" || cmd === "dock") {
                const cur = (Core.config && Core.config.dockMode) ? Core.config.dockMode : "popup";
                const next = cur === "popup" ? "always" : (cur === "always" ? "off" : "popup");
                Core.dispatch("dock.setMode", { mode: next });
            } else if (cmd.startsWith("dock-mode ")) {
                const mode = cmd.slice("dock-mode ".length).trim();
                Core.dispatch("dock.setMode", { mode: mode });
            }
        }
    }
}
