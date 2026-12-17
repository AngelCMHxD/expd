#!/usr/bin/env python3
"""Read fresh Name, Comment, and GenericName from XDG .desktop files as JSON."""

import json
import os
import sys


def get_locale_prefs():
    loc = os.environ.get("LC_ALL") or os.environ.get("LC_MESSAGES") or os.environ.get("LANG") or ""
    loc = loc.split(".", 1)[0].split("@", 1)[0]
    prefs = []
    if loc and loc not in ("C", "POSIX"):
        prefs.append(loc)
        if "_" in loc:
            prefs.append(loc.split("_", 1)[0])
    return prefs


def parse_desktop_file(path, locale_prefs):
    in_entry = False
    values = {}
    try:
        with open(path, "r", encoding="utf-8", errors="replace") as f:
            for raw_line in f:
                line = raw_line.strip()
                if not line or line.startswith("#"):
                    continue
                if line.startswith("[") and line.endswith("]"):
                    if line == "[Desktop Entry]":
                        in_entry = True
                        continue
                    if in_entry:
                        break
                    continue
                if not in_entry or "=" not in line:
                    continue
                k, v = line.split("=", 1)
                k = k.strip()
                v = v.strip()
                base = k.split("[", 1)[0]
                if base in ("Name", "Comment", "GenericName"):
                    values[k] = v
    except OSError:
        return None

    def pick(base):
        for loc in locale_prefs:
            key = f"{base}[{loc}]"
            if key in values:
                return values[key]
        return values.get(base, "")

    return {
        "name": pick("Name"),
        "comment": pick("Comment"),
        "genericName": pick("GenericName"),
    }


def xdg_app_dirs():
    data_home = os.environ.get("XDG_DATA_HOME") or os.path.expanduser("~/.local/share")
    data_dirs = os.environ.get("XDG_DATA_DIRS") or "/usr/local/share:/usr/share"
    dirs = [os.path.join(data_home, "applications")]
    for d in data_dirs.split(":"):
        d = d.strip()
        if d:
            dirs.append(os.path.join(d, "applications"))
    # Deduplicate while preserving priority (highest priority first)
    seen = set()
    ordered = []
    for d in dirs:
        norm = os.path.normpath(d)
        if norm not in seen and os.path.isdir(norm):
            seen.add(norm)
            ordered.append(norm)
    return ordered


def main():
    locale_prefs = get_locale_prefs()
    result = {}
    # Iterate lowest priority to highest priority so higher priority overrides
    for base_dir in reversed(xdg_app_dirs()):
        for root, _, files in os.walk(base_dir):
            for fname in files:
                if not fname.endswith(".desktop"):
                    continue
                full = os.path.join(root, fname)
                rel = os.path.relpath(full, base_dir)
                app_id = rel[:-8].replace(os.sep, "-")
                meta = parse_desktop_file(full, locale_prefs)
                if meta is not None:
                    result[app_id] = meta
    json.dump(result, sys.stdout, ensure_ascii=False)


if __name__ == "__main__":
    main()
