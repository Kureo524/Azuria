pragma Singleton
import QtQuick

// Jetons de la DA « Material You » (docs/da.md §4 à §7). Valeurs de la spécification Material 3.
QtObject {
    // §4 — échelle des coins.
    readonly property QtObject rounding: QtObject {
        readonly property int extraSmall: 4
        readonly property int small: 8
        readonly property int medium: 12
        readonly property int large: 16
        readonly property int largeIncreased: 20
        readonly property int extraLarge: 28
        readonly property int extraLargeIncreased: 32
        readonly property int extraExtraLarge: 48
    }

    // §5 — espacements (grille de 4).
    readonly property QtObject spacing: QtObject {
        readonly property int xs: 4
        readonly property int sm: 8
        readonly property int md: 12
        readonly property int lg: 16
        readonly property int xl: 20
        readonly property int xxl: 24
        readonly property int xxxl: 32
        readonly property int huge: 48
    }

    // §6 — typographie (échelle M3) et familles embarquées.
    readonly property QtObject font: QtObject {
        readonly property string sans: "Google Sans Flex"
        readonly property string clock: "Rubik"
        readonly property string icons: "Material Symbols Rounded"
        readonly property int labelSmall: 11
        readonly property int labelMedium: 12
        readonly property int bodyMedium: 14
        readonly property int bodyLarge: 16
        readonly property int titleMedium: 16
        readonly property int titleLarge: 22
        readonly property int headlineSmall: 24
        readonly property int displaySmall: 36
    }

    // §7 — durées M3 (ms), pour les effets simples ; les mouvements passent par Motion (ressorts).
    readonly property QtObject duration: QtObject {
        readonly property int short2: 100
        readonly property int short4: 200
        readonly property int medium2: 300
        readonly property int medium4: 400
        readonly property int long2: 500
    }

    // §7 — courbes M3 (Easing.BezierSpline).
    readonly property var standard: [0.2, 0, 0, 1, 1, 1]
    readonly property var emphasizedDecelerate: [0.05, 0.7, 0.1, 1, 1, 1]
    readonly property var emphasizedAccelerate: [0.3, 0, 0.8, 0.15, 1, 1]

    // Opacités des couches d'état M3 (survol, appui).
    readonly property real stateHover: 0.08
    readonly property real statePressed: 0.10
}
