cmake_minimum_required(VERSION 3.21)

# Banc d'essai de la phase 0 (docs/plan-refonte.md) : fenêtre Qt transparente par écran, cadre + tiroir
# animé, clics qui traversent, fond d'écran dans le WorkerW. Jetable : rien ici n'engage le futur shell.
project(QtTiroirs VERSION 0.1.0 LANGUAGES C CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

find_package(Qt6 6.8 REQUIRED COMPONENTS Quick Gui GuiPrivate)
qt_standard_project_setup(REQUIRES 6.8)

qt_add_executable(qt-tiroirs WIN32
    main.cpp
    native.h
    native.cpp
    wallpapercache.h
    wallpapercache.cpp
    wallpaperlayer.h
    wallpaperlayer.cpp
    frameshape.h
    frameshape.cpp
    framesurface.h
    framesurface.cpp
    third_party/bc7enc/bc7enc.c
)

qt_add_qml_module(qt-tiroirs
    URI Tiroirs
    VERSION 1.0
    QML_FILES
        qml/Main.qml
        qml/DrawerWindow.qml
        qml/BackgroundController.qml
)

target_compile_definitions(qt-tiroirs PRIVATE UNICODE _UNICODE WIN32_LEAN_AND_MEAN NOMINMAX)
target_link_libraries(qt-tiroirs PRIVATE Qt6::Quick Qt6::GuiPrivate user32 gdi32 dwmapi psapi d3d11 d2d1 windowsapp CoreMessaging)

if(MSVC)
    target_compile_options(qt-tiroirs PRIVATE /W3 /utf-8 /permissive-)
endif()

install(TARGETS qt-tiroirs RUNTIME DESTINATION .)
