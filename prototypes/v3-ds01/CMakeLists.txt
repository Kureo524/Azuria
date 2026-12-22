cmake_minimum_required(VERSION 3.21)
project(ds01 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

find_package(Qt6 6.10 REQUIRED COMPONENTS Gui Qml Quick)
qt_standard_project_setup(REQUIRES 6.8)

qt_add_executable(ds01 WIN32 main.cpp)
set_source_files_properties(qml/Theme.qml PROPERTIES QT_QML_SINGLETON_TYPE TRUE)
qt_add_qml_module(ds01
    URI Ds01
    VERSION 1.0
    QML_FILES
        qml/Theme.qml qml/Spring.qml
        qml/Label.qml qml/Glyph.qml qml/AppIcon.qml qml/Slot.qml qml/Separator.qml qml/Floating.qml
        qml/Entry.qml qml/Action.qml qml/SearchField.qml qml/MoreButton.qml
        qml/FrameShape.qml qml/Launcher.qml qml/Satellite.qml
        qml/Wallpaper.qml qml/Gallery.qml qml/Main.qml
)
target_compile_definitions(ds01 PRIVATE DS01_DIR="${CMAKE_CURRENT_SOURCE_DIR}")
target_link_libraries(ds01 PRIVATE Qt6::Gui Qt6::Qml Qt6::Quick)
