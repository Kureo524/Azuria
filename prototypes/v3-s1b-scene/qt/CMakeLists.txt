cmake_minimum_required(VERSION 3.21)
project(s1b_qt LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

find_package(Qt6 6.10 REQUIRED COMPONENTS Gui Qml Quick)
qt_standard_project_setup(REQUIRES 6.8)

qt_add_executable(s1b-qt WIN32
    main.cpp
    catalog.h catalog.cpp
    nativeframe.h nativeframe.cpp
    shell.h shell.cpp
)

qt_add_qml_module(s1b-qt
    URI Scene
    VERSION 1.0
    QML_FILES
        qml/Launcher.qml
        qml/Entry.qml
        qml/SearchField.qml
        qml/Satellite.qml
        qml/Spring.qml
)

target_compile_definitions(s1b-qt PRIVATE SCENE_SHARED_DIR="${CMAKE_CURRENT_SOURCE_DIR}/../shared")
target_link_libraries(s1b-qt PRIVATE Qt6::Gui Qt6::Qml Qt6::Quick d3d11 dxgi d2d1 dcomp dwmapi user32 psapi)
