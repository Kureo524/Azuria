# L'exe Azuria : fenêtres, enregistrement QML, et ligne de commande (même exe).
find_package(Qt6 REQUIRED COMPONENTS Concurrent)

qt_add_executable(azuria WIN32
    main.cpp
    shell.h shell.cpp
    schemeservice.h schemeservice.cpp
    frame/frameshape.h frame/frameshape.cpp
    frame/framesurface.h frame/framesurface.cpp
    frame/frames.h frame/frames.cpp
    wallpaper/background.h wallpaper/background.cpp
    wallpaper/wallpapercache.h wallpaper/wallpapercache.cpp
    wallpaper/wallpaperlayer.h wallpaper/wallpaperlayer.cpp
    wallpaper/spectrumbars.h wallpaper/spectrumbars.cpp
    bar/appiconprovider.h
    azuria.rc
)
target_include_directories(azuria PRIVATE ${CMAKE_CURRENT_SOURCE_DIR} frame)

set_source_files_properties(qml/Tokens.qml qml/Icons.qml PROPERTIES QT_QML_SINGLETON_TYPE TRUE)

qt_add_qml_module(azuria
    URI Azuria
    VERSION 1.0
    QML_FILES
        qml/Tokens.qml
        qml/Icons.qml
        qml/Gallery.qml
        qml/kit/Label.qml
        qml/kit/Icon.qml
        qml/kit/Surface.qml
        qml/kit/StateLayer.qml
        qml/kit/IconButton.qml
        qml/kit/Toggle.qml
        qml/kit/Tabs.qml
        qml/frame/Drawer.qml
        qml/frame/Drawers.qml
        qml/frame/Placeholder.qml
        qml/frame/ScreenDrawers.qml
        qml/wallpaper/WallpaperFade.qml
        qml/wallpaper/WallpaperRoot.qml
        qml/wallpaper/DesktopLayer.qml
        qml/wallpaper/DesktopRoot.qml
        qml/bar/Bar.qml
        qml/bar/BarRoot.qml
        qml/bar/StatusIcons.qml
        qml/bar/Workspaces.qml
    RESOURCES
        assets/fonts/GoogleSansFlex.ttf
        assets/fonts/Rubik.ttf
        assets/fonts/MaterialSymbolsRounded.ttf
)

target_compile_definitions(azuria PRIVATE AZURIA_VERSION="${PROJECT_VERSION}")
target_link_libraries(azuria PRIVATE azuria_core bc7enc Qt6::Quick Qt6::GuiPrivate Qt6::Concurrent d3d11
    psapi user32 gdi32 dwmapi d2d1 windowsapp CoreMessaging)

install(TARGETS azuria RUNTIME DESTINATION .)
