# Tests de la logique pure du cœur (Qt Test, lancés par CTest).
function(azuria_test name)
    qt_add_executable(${name} ${name}.cpp)
    target_link_libraries(${name} PRIVATE azuria_core Qt6::Test)
    set_target_properties(${name} PROPERTIES WIN32_EXECUTABLE FALSE)  # sortie en console
    add_test(NAME ${name} COMMAND ${name})
endfunction()

azuria_test(tst_springs)
azuria_test(tst_scheme)
azuria_test(tst_config)
azuria_test(tst_cli)
azuria_test(tst_services)
azuria_test(tst_appbar)
azuria_test(tst_tiling)
azuria_test(tst_wallpaper)
azuria_test(tst_spectrum)
