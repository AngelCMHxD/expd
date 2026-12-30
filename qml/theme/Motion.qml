pragma Singleton
import QtQuick

QtObject {
    readonly property var cfg: Core.config || ({})
    readonly property bool springsEnabled: cfg.springsEnabled !== undefined ? Boolean(cfg.springsEnabled) : true

    readonly property real _morphStiff: Number(cfg.morphStiffness || 420)
    readonly property real _morphRatio: Number(cfg.morphDampingRatio || 0.72)
    readonly property real _popStiff: Number(cfg.popStiffness || 480)
    readonly property real _popRatio: Number(cfg.popDampingRatio || 0.68)

    readonly property real spatialSpring: springsEnabled ? (_morphStiff / 46.67) : 0.0
    readonly property real spatialDamping: Math.max(0.18, Math.min(1.0, _morphRatio * 0.64))

    readonly property real popSpring: springsEnabled ? (_popStiff / 36.9) : 0.0
    readonly property real popDamping: Math.max(0.18, Math.min(1.0, _popRatio * 0.647))

    readonly property real morphSpring: springsEnabled ? (_morphStiff / 49.4) : 0.0
    readonly property real morphDamping: Math.max(0.18, Math.min(1.0, _morphRatio * 0.64))

    readonly property int fast: springsEnabled ? 160 : 0
    readonly property int medium: springsEnabled ? 280 : 0
    readonly property int expressive: springsEnabled ? 380 : 0
}
