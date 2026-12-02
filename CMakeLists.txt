cmake_minimum_required(VERSION 3.21)

# Azuria : environnement de bureau pour Windows 11 (docs/techno.md, docs/plan-refonte.md).
project(Azuria VERSION 0.2.0 LANGUAGES C CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

find_package(Qt6 6.10 REQUIRED COMPONENTS Core Gui GuiPrivate Network Quick Test)
qt_standard_project_setup(REQUIRES 6.10)

if(MSVC)
    add_compile_options(/utf-8 /permissive- /W3)
    add_compile_definitions(UNICODE _UNICODE NOMINMAX WIN32_LEAN_AND_MEAN)
endif()

enable_testing()

add_subdirectory(third_party)
add_subdirectory(src/core)
add_subdirectory(src/shell)
add_subdirectory(tests)
