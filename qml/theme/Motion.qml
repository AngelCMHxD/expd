pragma Singleton
import QtQuick

QtObject {
    readonly property real spatialSpring: 9.0
    readonly property real spatialDamping: 0.46

    readonly property real popSpring: 13.0
    readonly property real popDamping: 0.44

    readonly property real morphSpring: 8.5
    readonly property real morphDamping: 0.46

    readonly property int fast: 160
    readonly property int medium: 280
    readonly property int expressive: 380
}
