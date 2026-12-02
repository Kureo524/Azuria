# L'exe Azuria : fenêtres, enregistrement QML, et ligne de commande (même exe).
find_package(Qt6 REQUIRED COMPONENTS Concurrent)

qt_add_executable(azuria WIN32
    main.cpp
    shell.h shell.cpp
    schemeservice.h schemeservice.cpp
    azuria.rc
)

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
    RESOURCES
        assets/fonts/GoogleSansFlex.ttf
        assets/fonts/Rubik.ttf
        assets/fonts/MaterialSymbolsRounded.ttf
)

target_compile_definitions(azuria PRIVATE AZURIA_VERSION="${PROJECT_VERSION}")
target_link_libraries(azuria PRIVATE azuria_core Qt6::Quick Qt6::Concurrent psapi)

install(TARGETS azuria RUNTIME DESTINATION .)
