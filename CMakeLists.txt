cmake_minimum_required(VERSION 3.24)
project(expressive-shell VERSION 2.0.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)

find_package(Qt6 REQUIRED COMPONENTS Gui Qml Quick QuickControls2 Svg)
find_package(LayerShellQt REQUIRED)
find_package(PkgConfig REQUIRED)
pkg_check_modules(PIPEWIRE REQUIRED libpipewire-0.3)
pkg_check_modules(PULSE REQUIRED libpulse)

set(RUST_FFI_LIB "${CMAKE_SOURCE_DIR}/target/release/libexpressive_ffi.a")

add_custom_target(expressive_ffi_build ALL
    COMMAND cargo build --release -p expressive-ffi
    WORKING_DIRECTORY "${CMAKE_SOURCE_DIR}"
    BYPRODUCTS "${RUST_FFI_LIB}"
    COMMENT "Building Rust expressive-ffi staticlib (release)"
)

add_executable(expressive-shell
    host/main.cpp
    host/LayerWindow.h
    host/LayerWindow.cpp
    host/ShellBridge.h
    host/ShellBridge.cpp
    host/ImageProvider.h
    host/ImageProvider.cpp
)

add_dependencies(expressive-shell expressive_ffi_build)

target_include_directories(expressive-shell PRIVATE
    "${CMAKE_SOURCE_DIR}/crates/expressive-ffi/include"
    "${CMAKE_SOURCE_DIR}/host"
)

target_link_libraries(expressive-shell PRIVATE
    Qt6::Gui
    Qt6::Qml
    Qt6::Quick
    Qt6::QuickControls2
    Qt6::Svg
    LayerShellQt::Interface
    "${RUST_FFI_LIB}"
    ${PIPEWIRE_LIBRARIES}
    ${PULSE_LIBRARIES}
    pam
    pthread
    dl
    m
)
