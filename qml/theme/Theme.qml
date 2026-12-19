pragma Singleton
import QtQuick

QtObject {
    id: root

    readonly property var pal: Core.palette || ({})
    readonly property bool darkMode: pal.darkMode !== undefined ? Boolean(pal.darkMode) : true

    function c(key, fallback) {
        return (pal && pal[key]) ? pal[key] : fallback;
    }

    function alpha(col, a) {
        const q = Qt.color(col);
        return Qt.rgba(q.r, q.g, q.b, a);
    }

    function initialForName(name) {
        const s = String(name || "").trim();
        return s.length > 0 ? s[0].toUpperCase() : "?";
    }

    readonly property int themeAnimMs: 320

    property color primary: c("primary", "#80d5c4")
    Behavior on primary { ColorAnimation { duration: root.themeAnimMs; easing.type: Easing.InOutCubic } }

    property color fgPrimary: c("onPrimary", "#00372f")
    Behavior on fgPrimary { ColorAnimation { duration: root.themeAnimMs; easing.type: Easing.InOutCubic } }

    property color primaryContainer: c("primaryContainer", "#005045")
    Behavior on primaryContainer { ColorAnimation { duration: root.themeAnimMs; easing.type: Easing.InOutCubic } }

    property color fgPrimaryContainer: c("onPrimaryContainer", "#9cf2e0")
    Behavior on fgPrimaryContainer { ColorAnimation { duration: root.themeAnimMs; easing.type: Easing.InOutCubic } }

    property color secondary: c("secondary", "#b1ccc4")
    Behavior on secondary { ColorAnimation { duration: root.themeAnimMs; easing.type: Easing.InOutCubic } }

    property color secondaryContainer: c("secondaryContainer", "#334b45")
    Behavior on secondaryContainer { ColorAnimation { duration: root.themeAnimMs; easing.type: Easing.InOutCubic } }

    property color fgSecondaryContainer: c("onSecondaryContainer", "#cde8e0")
    Behavior on fgSecondaryContainer { ColorAnimation { duration: root.themeAnimMs; easing.type: Easing.InOutCubic } }

    property color tertiary: c("tertiary", "#a9cbe3")
    Behavior on tertiary { ColorAnimation { duration: root.themeAnimMs; easing.type: Easing.InOutCubic } }

    property color surface: c("surface", "#0e1513")
    Behavior on surface { ColorAnimation { duration: root.themeAnimMs; easing.type: Easing.InOutCubic } }

    property color surfaceContainerLow: c("surfaceContainerLow", "#161d1b")
    Behavior on surfaceContainerLow { ColorAnimation { duration: root.themeAnimMs; easing.type: Easing.InOutCubic } }

    property color surfaceContainer: c("surfaceContainer", "#1a211f")
    Behavior on surfaceContainer { ColorAnimation { duration: root.themeAnimMs; easing.type: Easing.InOutCubic } }

    property color surfaceContainerHigh: c("surfaceContainerHigh", "#252b2a")
    Behavior on surfaceContainerHigh { ColorAnimation { duration: root.themeAnimMs; easing.type: Easing.InOutCubic } }

    property color surfaceContainerHighest: c("surfaceContainerHighest", "#303634")
    Behavior on surfaceContainerHighest { ColorAnimation { duration: root.themeAnimMs; easing.type: Easing.InOutCubic } }

    property color fgSurface: c("onSurface", "#dee4e1")
    Behavior on fgSurface { ColorAnimation { duration: root.themeAnimMs; easing.type: Easing.InOutCubic } }

    property color fgSurfaceVariant: c("onSurfaceVariant", "#bec9c5")
    Behavior on fgSurfaceVariant { ColorAnimation { duration: root.themeAnimMs; easing.type: Easing.InOutCubic } }

    property color outline: c("outline", "#89938f")
    Behavior on outline { ColorAnimation { duration: root.themeAnimMs; easing.type: Easing.InOutCubic } }

    property color outlineVariant: c("outlineVariant", "#3f4946")
    Behavior on outlineVariant { ColorAnimation { duration: root.themeAnimMs; easing.type: Easing.InOutCubic } }

    property color error: c("error", "#ffb4ab")
    Behavior on error { ColorAnimation { duration: root.themeAnimMs; easing.type: Easing.InOutCubic } }

    property color fgError: "#690005"

    property color glassSurface: alpha(c("surfaceContainer", "#1a211f"), darkMode ? 0.62 : 0.74)
    Behavior on glassSurface { ColorAnimation { duration: root.themeAnimMs; easing.type: Easing.InOutCubic } }

    property color glassSurfaceSoft: alpha(c("surfaceContainerHigh", "#252b2a"), darkMode ? 0.42 : 0.56)
    Behavior on glassSurfaceSoft { ColorAnimation { duration: root.themeAnimMs; easing.type: Easing.InOutCubic } }

    property color glassSurfaceHigh: alpha(c("surfaceContainerHigh", "#252b2a"), darkMode ? 0.74 : 0.82)
    Behavior on glassSurfaceHigh { ColorAnimation { duration: root.themeAnimMs; easing.type: Easing.InOutCubic } }

    property color glassBorder: alpha(c("outlineVariant", "#3f4946"), darkMode ? 0.50 : 0.42)
    Behavior on glassBorder { ColorAnimation { duration: root.themeAnimMs; easing.type: Easing.InOutCubic } }

    readonly property string fontSans: (Core.config && Core.config.fontSans) ? Core.config.fontSans : "Poppins"
    readonly property string fontMono: (Core.config && Core.config.fontMono) ? Core.config.fontMono : "JetBrainsMono Nerd Font"

    readonly property int radiusSmall: 10
    readonly property int radiusMedium: 16
    readonly property int radiusLarge: 24
    readonly property int radiusExtraLarge: 28
    readonly property int radiusPill: 999
}
