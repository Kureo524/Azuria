# Bibliothèques tierces vendorisées (voir AZURIA.md dans chaque dossier).

file(GLOB MCU_SOURCES CONFIGURE_DEPENDS ${CMAKE_CURRENT_SOURCE_DIR}/material-color-utilities/cpp/*/*.cc)
add_library(material_color_utilities STATIC ${MCU_SOURCES})
target_include_directories(material_color_utilities PUBLIC ${CMAKE_CURRENT_SOURCE_DIR}/material-color-utilities)
if(MSVC)
    # Code écrit pour Clang/GCC : littéraux composés (C4576) et M_PI, refusés par MSVC en mode strict.
    # En-têtes standard que Clang/GCC incluent par transitivité, pas MSVC.
    target_compile_options(material_color_utilities PRIVATE /W0 /permissive /wd4576
        /FIoptional /FIalgorithm /FIcstdint /FIstring /FIvector /FIcmath)
    target_compile_definitions(material_color_utilities PRIVATE _USE_MATH_DEFINES)
endif()

add_library(bc7enc STATIC bc7enc/bc7enc.c)
target_include_directories(bc7enc PUBLIC ${CMAKE_CURRENT_SOURCE_DIR}/bc7enc)
if(MSVC)
    target_compile_options(bc7enc PRIVATE /W0)
endif()
