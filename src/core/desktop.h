#pragma once

#include <QString>

// Ce que Windows sait du bureau, lu par des API documentées.
namespace azuria::desktop {

// Chemin du fond d'écran affiché par Windows sur l'écran principal (IDesktopWallpaper). Vide si inconnu.
QString currentWallpaper();

} // namespace azuria::desktop
