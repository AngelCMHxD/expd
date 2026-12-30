cmake_minimum_required(VERSION 3.24)
project(expd VERSION 2.1.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)

find_package(Qt6 REQUIRED COMPONENTS Gui GuiPrivate Qml Quick QuickControls2 Svg)
find_package(LayerShellQt REQUIRED)
find_package(PkgConfig REQUIRED)
pkg_check_modules(PIPEWIRE REQUIRED libpipewire-0.3)
pkg_check_modules(PULSE REQUIRED libpulse)
option(EXPD_ENABLE_FFMPEG "Enable optional FFmpeg video wallpaper support" ON)
if(EXPD_ENABLE_FFMPEG)
    pkg_check_modules(FFMPEG IMPORTED_TARGET libavformat libavcodec libswscale libavutil)
endif()

set(RUST_FFI_LIB "${CMAKE_SOURCE_DIR}/target/release/libexpressive_ffi.a")

add_custom_target(expressive_ffi_build ALL
    COMMAND cargo build --release -p expressive-ffi
    WORKING_DIRECTORY "${CMAKE_SOURCE_DIR}"
    BYPRODUCTS "${RUST_FFI_LIB}"
    COMMENT "Building Rust expressive-ffi staticlib (release)"
)

add_executable(expd
    host/main.cpp
    host/CliHelp.h
    host/InstanceLock.h
    host/LayerWindow.h
    host/LayerWindow.cpp
    host/ShellBridge.h
    host/ShellBridge.cpp
    host/ImageProvider.h
    host/ImageProvider.cpp
    host/VideoDecode.h
    host/VideoDecode.cpp
    host/WallpaperSurface.h
    host/WallpaperSurface.cpp
)

add_dependencies(expd expressive_ffi_build)

target_include_directories(expd PRIVATE
    "${CMAKE_SOURCE_DIR}/crates/expressive-ffi/include"
    "${CMAKE_SOURCE_DIR}/host"
)

if(FFMPEG_FOUND)
    target_compile_definitions(expd PRIVATE EXPD_HAVE_FFMPEG=1)
endif()

target_link_libraries(expd PRIVATE
    Qt6::Gui
    Qt6::GuiPrivate
    Qt6::Qml
    Qt6::Quick
    Qt6::QuickControls2
    Qt6::Svg
    LayerShellQt::Interface
    "${RUST_FFI_LIB}"
    ${PIPEWIRE_LIBRARIES}
    ${PULSE_LIBRARIES}
    $<$<BOOL:${FFMPEG_FOUND}>:PkgConfig::FFMPEG>
    pam
    xkbcommon
    bz2
    lzma
    pthread
    dl
    m
)

include(GNUInstallDirs)
install(TARGETS expd RUNTIME DESTINATION "${CMAKE_INSTALL_BINDIR}")
install(PROGRAMS
    "${CMAKE_SOURCE_DIR}/scripts/expd-pkg-install"
    "${CMAKE_SOURCE_DIR}/scripts/expd-pkg-remove"
    DESTINATION "${CMAKE_INSTALL_BINDIR}"
)
install(DIRECTORY "${CMAKE_SOURCE_DIR}/qml/" DESTINATION "${CMAKE_INSTALL_DATADIR}/expd/qml")
install(FILES "${CMAKE_SOURCE_DIR}/LICENSE" DESTINATION "${CMAKE_INSTALL_DATADIR}/licenses/expd")
install(DIRECTORY "${CMAKE_SOURCE_DIR}/completions/" DESTINATION "${CMAKE_INSTALL_DATADIR}/expd/completions")
install(FILES "${CMAKE_SOURCE_DIR}/completions/expd.fish" DESTINATION "${CMAKE_INSTALL_DATADIR}/fish/vendor_completions.d")
install(FILES "${CMAKE_SOURCE_DIR}/completions/expd.bash" DESTINATION "${CMAKE_INSTALL_DATADIR}/bash-completion/completions" RENAME expd)
install(FILES "${CMAKE_SOURCE_DIR}/completions/_expd" DESTINATION "${CMAKE_INSTALL_DATADIR}/zsh/site-functions")
