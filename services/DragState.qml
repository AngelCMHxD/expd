pragma Singleton
import QtQuick
import Quickshell

// Coordinates native Wayland drag-and-drop across shell surfaces (Launcher, Dock, Desktop)
// and external applications (browsers, file managers, editors, etc.).
Singleton {
    id: root

    property bool active: false
    // "launcher-app" | "dock-pinned" | "dock-running" | "desktop-items" | ""
    property string kind: ""

    // App drag payload (for launcher-app, dock-pinned, dock-running)
    property string appId: ""
    property string appName: ""
    property string appIcon: ""

    // Desktop file/folder drag payload (for desktop-items)
    property var desktopItems: []
    property var startPositions: ({})
    property real pressOffsetX: 0
    property real pressOffsetY: 0

    // Set to true by a shell DropArea when it handles the drop internally
    property bool droppedInternally: false

    // Convert an absolute filesystem path to a properly percent-encoded file:// URI
    function toFileUri(absPath) {
        const s = String(absPath || "");
        if (!s) return "";
        if (s.startsWith("file://")) return s;
        const parts = s.split("/").map(seg => encodeURIComponent(seg));
        return "file://" + parts.join("/");
    }

    // Convert a file:// URI (or URL object) to a local filesystem path, or "" if non-local
    function fromFileUri(uri) {
        let s = String(uri || "").trim();
        if (!s) return "";
        if (s.startsWith("file://localhost/")) {
            s = s.slice("file://localhost".length);
        } else if (s.startsWith("file://")) {
            s = s.slice("file://".length);
        } else if (s.startsWith("/")) {
            // Already a local path
        } else {
            return "";
        }
        try {
            return decodeURIComponent(s);
        } catch (e) {
            return s;
        }
    }

    // Build an RFC 2483 text/uri-list payload for native Wayland / XDG drag-and-drop
    function buildUriList(paths) {
        if (!paths || paths.length === 0) return "";
        const uris = [];
        for (let i = 0; i < paths.length; i++) {
            const u = toFileUri(paths[i]);
            if (u) uris.push(u);
        }
        return uris.length > 0 ? (uris.join("\r\n") + "\r\n") : "";
    }

    // Extract local file paths from a DropEvent (supports drop.urls and text/uri-list)
    function extractDropPaths(drop) {
        const out = [];
        const seen = {};
        if (!drop) return out;
        if (drop.hasUrls && drop.urls) {
            for (let i = 0; i < drop.urls.length; i++) {
                const p = fromFileUri(drop.urls[i]);
                if (p && !seen[p]) {
                    seen[p] = true;
                    out.push(p);
                }
            }
        }
        if (out.length === 0 && typeof drop.getDataAsString === "function") {
            const raw = drop.getDataAsString("text/uri-list") || "";
            const lines = raw.split(/\r?\n/);
            for (let i = 0; i < lines.length; i++) {
                const line = lines[i].trim();
                if (!line || line.startsWith("#")) continue;
                const p = fromFileUri(line);
                if (p && !seen[p]) {
                    seen[p] = true;
                    out.push(p);
                }
            }
        }
        return out;
    }

    function startAppDrag(dragKind, id, name, icon) {
        droppedInternally = false;
        kind = dragKind;
        appId = String(id || "");
        appName = String(name || id || "");
        appIcon = String(icon || "");
        desktopItems = [];
        startPositions = ({});
        pressOffsetX = 0;
        pressOffsetY = 0;
        active = true;
    }

    function startDesktopDrag(items, starts, offX, offY) {
        droppedInternally = false;
        kind = "desktop-items";
        appId = "";
        appName = "";
        appIcon = "";
        desktopItems = items || [];
        startPositions = starts || ({});
        pressOffsetX = Number(offX || 0);
        pressOffsetY = Number(offY || 0);
        active = true;
    }

    function endDrag() {
        active = false;
        kind = "";
        appId = "";
        appName = "";
        appIcon = "";
        desktopItems = [];
        startPositions = ({});
        pressOffsetX = 0;
        pressOffsetY = 0;
        droppedInternally = false;
    }
}
