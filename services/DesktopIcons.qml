pragma Singleton
import QtQuick
import Quickshell
import Quickshell.Io
import "../theme"

Singleton {
    id: root

    property var items: []
    property string desktopDir: ""

    function resolveIcon(iconName, isDir) {
        if (iconName && iconName.length > 0) {
            if (iconName.startsWith("/") || iconName.startsWith("file://")) {
                return iconName.startsWith("/") ? ("file://" + iconName) : iconName;
            }
            const p = Quickshell.iconPath(iconName, true);
            if (p) return p;
        }
        return Quickshell.iconPath(isDir ? "folder" : "text-x-generic", true) || "";
    }

    Process {
        id: scanProc
        command: [
            "python3", "-c",
            "import configparser, json, mimetypes, os, subprocess\n" +
            "try:\n" +
            "    ddir = subprocess.check_output(['xdg-user-dir', 'DESKTOP'], text=True, stderr=subprocess.DEVNULL).strip()\n" +
            "except Exception:\n" +
            "    ddir = ''\n" +
            "if not ddir or not os.path.isdir(ddir):\n" +
            "    ddir = os.path.expanduser('~/Desktop')\n" +
            "out = []\n" +
            "if os.path.isdir(ddir):\n" +
            "    names = sorted(os.listdir(ddir), key=lambda s: (not os.path.isdir(os.path.join(ddir, s)), s.lower()))\n" +
            "    for name in names:\n" +
            "        if name.startswith('.'): continue\n" +
            "        full = os.path.join(ddir, name)\n" +
            "        is_dir = os.path.isdir(full)\n" +
            "        is_desktop = (not is_dir) and name.endswith('.desktop')\n" +
            "        label = name\n" +
            "        icon = 'folder' if is_dir else 'text-x-generic'\n" +
            "        exec_cmd = ''\n" +
            "        thumb = ''\n" +
            "        if is_desktop:\n" +
            "            cp = configparser.ConfigParser(interpolation=None)\n" +
            "            try:\n" +
            "                cp.read(full, encoding='utf-8')\n" +
            "                if cp.has_section('Desktop Entry'):\n" +
            "                    sec = cp['Desktop Entry']\n" +
            "                    label = sec.get('Name', name[:-8])\n" +
            "                    icon = sec.get('Icon', 'application-x-executable')\n" +
            "                    exec_cmd = sec.get('Exec', '')\n" +
            "            except Exception:\n" +
            "                label = name[:-8]\n" +
            "        elif not is_dir:\n" +
            "            mime, _ = mimetypes.guess_type(full)\n" +
            "            if mime:\n" +
            "                if mime.startswith('image/'):\n" +
            "                    thumb = 'file://' + full\n" +
            "                    icon = 'image-x-generic'\n" +
            "                else:\n" +
            "                    icon = mime.replace('/', '-')\n" +
            "        out.append({'name': name, 'label': label, 'path': full, 'isDir': is_dir, 'isDesktop': is_desktop, 'icon': icon, 'thumb': thumb, 'execCmd': exec_cmd})\n" +
            "print(json.dumps({'dir': ddir, 'items': out}))"
        ]
        stdout: SplitParser {
            onRead: line => {
                if (!line || !line.trim()) return;
                try {
                    const data = JSON.parse(line);
                    root.desktopDir = data.dir || "";
                    const list = Array.isArray(data.items) ? data.items : [];
                    root.items = list.map((it, idx) => ({
                        idx: idx,
                        name: it.name,
                        label: it.label,
                        path: it.path,
                        isDir: Boolean(it.isDir),
                        isDesktop: Boolean(it.isDesktop),
                        iconSource: it.thumb || root.resolveIcon(it.icon, it.isDir),
                        isThumb: Boolean(it.thumb),
                        execCmd: it.execCmd || ""
                    }));
                } catch (e) {}
            }
        }
    }

    function refresh() {
        if (!scanProc.running) scanProc.running = true;
    }

    function openItem(item) {
        if (!item) return;
        if (item.isDesktop) {
            // Try gio launch first, fallback to stripped Exec
            ShellState.execApp([
                "sh", "-c",
                "gio launch \"$1\" >/dev/null 2>&1 || gtk-launch \"$(basename \"$1\")\" >/dev/null 2>&1 || sh -c \"$(printf '%s' \"$2\" | sed 's/ %[fFuUdDnNickvm]//g')\" &",
                "_", item.path, item.execCmd || ""
            ]);
        } else {
            ShellState.execApp(["xdg-open", item.path]);
        }
    }

    function trashItem(item) {
        if (!item) return;
        Quickshell.execDetached(["sh", "-c", "gio trash \"$1\" 2>/dev/null || rm -rf \"$1\"", "_", item.path]);
        refreshDelay.restart();
    }

    function moveItemsToFolder(paths, destDir) {
        if (!paths || paths.length === 0 || !destDir) return;
        Quickshell.execDetached(["mv", "-t", destDir, ...paths]);
        refreshDelay.restart();
    }

    function copyItemsToFolder(paths, destDir) {
        if (!paths || paths.length === 0 || !destDir) return;
        Quickshell.execDetached(["cp", "-r", "-t", destDir, ...paths]);
        refreshDelay.restart();
    }

    function importExternalFiles(paths, destDir, moveFiles, targetX, targetY) {
        if (!paths || paths.length === 0) return;
        const dir = destDir || desktopDir;
        if (!dir) return;
        // Filter out files already inside destDir to avoid self-copy errors
        const cleanDest = dir.replace(/\/+$/, "");
        const filtered = paths.filter(p => {
            const parent = String(p || "").replace(/\/+$/, "").replace(/\/[^/]+$/, "");
            return parent !== cleanDest;
        });
        if (filtered.length === 0) return;

        // Pre-place dropped items near (targetX, targetY) when dropping onto the desktop root
        if (cleanDest === desktopDir.replace(/\/+$/, "") && typeof targetX === "number" && typeof targetY === "number") {
            const updates = {};
            for (let i = 0; i < filtered.length; i++) {
                const base = filtered[i].replace(/\/+$/, "").split("/").pop();
                if (base) {
                    updates[base] = { x: Math.round(targetX + i * 18), y: Math.round(targetY + i * 18) };
                }
            }
            ShellState.setDesktopIconPositions(updates);
        }

        if (moveFiles) {
            Quickshell.execDetached(["mv", "-t", cleanDest, ...filtered]);
        } else {
            Quickshell.execDetached(["cp", "-r", "-t", cleanDest, ...filtered]);
        }
        refreshDelay.restart();
    }

    function createAppShortcut(appId, appName, appIcon, targetX, targetY) {
        const raw = String(appId || "").trim();
        if (!raw || !desktopDir) return;

        const entry = DesktopEntries.heuristicLookup(raw) || DesktopEntries.heuristicLookup(raw.toLowerCase());
        const idClean = (entry && entry.id) ? String(entry.id) : raw;
        const fileName = idClean.endsWith(".desktop") ? idClean : (idClean + ".desktop");
        const safeName = fileName.replace(/\//g, "_");
        const displayName = (entry && entry.name) ? entry.name : (appName || idClean);
        const iconName = (entry && entry.icon) ? entry.icon : (appIcon || "application-x-executable");
        const cmdArr = (entry && entry.command && entry.command.length > 0) ? entry.command : [idClean];
        const execLine = cmdArr.map(tok => {
            const s = String(tok);
            return /\s/.test(s) ? ("\"" + s.replace(/"/g, "\\\"") + "\"") : s;
        }).join(" ");

        if (typeof targetX === "number" && typeof targetY === "number") {
            ShellState.setDesktopIconPos(safeName, Math.round(targetX), Math.round(targetY));
        }

        const pyScript = [
            "import os, shutil, sys",
            "app_id, safe_name, disp_name, icon_name, exec_line, dest_dir = sys.argv[1:7]",
            "os.makedirs(dest_dir, exist_ok=True)",
            "dest_path = os.path.join(dest_dir, safe_name)",
            "xdg_dirs = [os.path.expanduser('~/.local/share/applications'),",
            "            os.path.expanduser('~/.local/share/flatpak/exports/share/applications'),",
            "            '/var/lib/flatpak/exports/share/applications',",
            "            '/usr/local/share/applications', '/usr/share/applications']",
            "for d in os.environ.get('XDG_DATA_DIRS', '').split(':'):",
            "    if d: xdg_dirs.append(os.path.join(d, 'applications'))",
            "cand_names = [safe_name, app_id if app_id.endswith('.desktop') else app_id + '.desktop']",
            "src = ''",
            "for d in xdg_dirs:",
            "    if not os.path.isdir(d): continue",
            "    for cn in cand_names:",
            "        p = os.path.join(d, cn)",
            "        if os.path.isfile(p): src = p; break",
            "    if src: break",
            "    low = cand_names[0].lower()",
            "    try:",
            "        for fn in os.listdir(d):",
            "            if fn.lower() == low:",
            "                p = os.path.join(d, fn)",
            "                if os.path.isfile(p): src = p; break",
            "    except Exception: pass",
            "    if src: break",
            "if src:",
            "    shutil.copy2(src, dest_path)",
            "else:",
            "    with open(dest_path, 'w', encoding='utf-8') as f:",
            "        f.write('[Desktop Entry]\\nType=Application\\nName=' + disp_name + '\\nIcon=' + icon_name + '\\nExec=' + exec_line + '\\n')",
            "try: os.chmod(dest_path, 0o755)",
            "except Exception: pass"
        ].join("\n");

        Quickshell.execDetached(["python3", "-c", pyScript, idClean, safeName, displayName, iconName, execLine, desktopDir]);
        refreshDelay.restart();
        return safeName;
    }

    function openDesktopFolder() {
        if (desktopDir) Quickshell.execDetached(["xdg-open", desktopDir]);
    }

    Timer {
        id: refreshDelay
        interval: 250
        onTriggered: root.refresh()
    }

    Component.onCompleted: refresh()

    Timer {
        interval: 5000
        running: true
        repeat: true
        onTriggered: root.refresh()
    }
}
