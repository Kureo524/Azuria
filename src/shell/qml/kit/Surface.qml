import QtQuick
import Azuria.Native

// Bloc de surface M3 : carte, fond de panneau. `level` choisit le rôle surfaceContainer* (0 = Lowest à 4 = Highest).
Rectangle {
    property int level: 2
    radius: Tokens.rounding.large
    color: [Theme.surfaceContainerLowest, Theme.surfaceContainerLow, Theme.surfaceContainer,
            Theme.surfaceContainerHigh, Theme.surfaceContainerHighest][Math.max(0, Math.min(4, level))]
}
