# Cœur d'Azuria : logique et services Windows, sans QML (docs/techno.md).
add_library(azuria_core STATIC
    cli.h cli.cpp
    config.h config.cpp
    desktop.h desktop.cpp
    ipc.h ipc.cpp
    scheme.h scheme.cpp
    springs.h springs.cpp
)
target_include_directories(azuria_core PUBLIC ${CMAKE_CURRENT_SOURCE_DIR})
target_link_libraries(azuria_core
    PUBLIC Qt6::Core Qt6::Gui Qt6::Network
    PRIVATE material_color_utilities ole32)
