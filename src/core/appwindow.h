#pragma once

#include <windows.h>
#include <shobjidl.h>

// Ce qui fait d'une fenêtre une « fenêtre d'appli » (celles de la barre des tâches), et le gestionnaire de bureaux
// virtuels documenté de Windows (IVirtualDesktopManager). Partagé par la liste des fenêtres et les bureaux.
namespace azuria {

// Mêmes règles que la barre des tâches : visible, avec un titre, sans propriétaire ou marquée « appli », pas une
// palette d'outils ; jamais les fenêtres d'Azuria. `otherDesktop` : les fenêtres des autres bureaux sont masquées
// par le shell (DWM_CLOAKED_SHELL) ; on les compte aussi.
bool isAppWindow(HWND h, bool otherDesktop);

// Gestionnaire de bureaux virtuels (null si indisponible). Fil principal seulement.
IVirtualDesktopManager *desktopManager();

} // namespace azuria
