# Cœur d'Azuria : logique et services Windows, sans QML (docs/techno.md).
add_library(azuria_core STATIC
    appbar.h appbar.cpp
    appwindow.h appwindow.cpp
    audio.h audio.cpp
    cli.h cli.cpp
    config.h config.cpp
    desktop.h desktop.cpp
    desktops.h desktops.cpp
    desktopview.h desktopview.cpp
    explorer.h explorer.cpp
    gameguard.h gameguard.cpp
    hotkeys.h hotkeys.cpp
    power.h power.cpp
    ipc.h ipc.cpp
    keyboard.h keyboard.cpp
    network.h network.cpp
    scheme.h scheme.cpp
    spectrum.h spectrum.cpp
    springs.h springs.cpp
    standins.h standins.cpp
    tiler.h tiler.cpp
    tiling.h tiling.cpp
    wallpaper.h wallpaper.cpp
    windowlist.h windowlist.cpp
)
target_include_directories(azuria_core PUBLIC ${CMAKE_CURRENT_SOURCE_DIR})
target_link_libraries(azuria_core
    PUBLIC Qt6::Core Qt6::Gui Qt6::Network
    PRIVATE material_color_utilities ole32 user32 shell32 advapi32 dwmapi shcore windowsapp iphlpapi wlanapi)
