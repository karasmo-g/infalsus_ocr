# Install script for directory: C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk

# Set the install prefix
if(NOT DEFINED CMAKE_INSTALL_PREFIX)
  set(CMAKE_INSTALL_PREFIX "C:/Users/user/Documents/infalsus_rating/target/release/build/fltk-sys/b8b331c855870b55/out")
endif()
string(REGEX REPLACE "/$" "" CMAKE_INSTALL_PREFIX "${CMAKE_INSTALL_PREFIX}")

# Set the install configuration name.
if(NOT DEFINED CMAKE_INSTALL_CONFIG_NAME)
  if(BUILD_TYPE)
    string(REGEX REPLACE "^[^A-Za-z0-9_]+" ""
           CMAKE_INSTALL_CONFIG_NAME "${BUILD_TYPE}")
  else()
    set(CMAKE_INSTALL_CONFIG_NAME "Release")
  endif()
  message(STATUS "Install configuration: \"${CMAKE_INSTALL_CONFIG_NAME}\"")
endif()

# Set the component getting installed.
if(NOT CMAKE_INSTALL_COMPONENT)
  if(COMPONENT)
    message(STATUS "Install component: \"${COMPONENT}\"")
    set(CMAKE_INSTALL_COMPONENT "${COMPONENT}")
  else()
    set(CMAKE_INSTALL_COMPONENT)
  endif()
endif()

# Is this installation the result of a crosscompile?
if(NOT DEFINED CMAKE_CROSSCOMPILING)
  set(CMAKE_CROSSCOMPILING "FALSE")
endif()

if(NOT CMAKE_INSTALL_LOCAL_ONLY)
  # Include the install script for the subdirectory.
  include("C:/Users/user/Documents/infalsus_rating/target/release/build/fltk-sys/b8b331c855870b55/out/build/fltk/cmake_install.cmake")
endif()

if(CMAKE_INSTALL_COMPONENT STREQUAL "Unspecified" OR NOT CMAKE_INSTALL_COMPONENT)
  if(CMAKE_INSTALL_CONFIG_NAME MATCHES "^([Dd][Ee][Bb][Uu][Gg])$")
    file(INSTALL DESTINATION "${CMAKE_INSTALL_PREFIX}/lib" TYPE STATIC_LIBRARY FILES "C:/Users/user/Documents/infalsus_rating/target/release/build/fltk-sys/b8b331c855870b55/out/build/Debug/cfltk.lib")
  elseif(CMAKE_INSTALL_CONFIG_NAME MATCHES "^([Rr][Ee][Ll][Ee][Aa][Ss][Ee])$")
    file(INSTALL DESTINATION "${CMAKE_INSTALL_PREFIX}/lib" TYPE STATIC_LIBRARY FILES "C:/Users/user/Documents/infalsus_rating/target/release/build/fltk-sys/b8b331c855870b55/out/build/Release/cfltk.lib")
  elseif(CMAKE_INSTALL_CONFIG_NAME MATCHES "^([Mm][Ii][Nn][Ss][Ii][Zz][Ee][Rr][Ee][Ll])$")
    file(INSTALL DESTINATION "${CMAKE_INSTALL_PREFIX}/lib" TYPE STATIC_LIBRARY FILES "C:/Users/user/Documents/infalsus_rating/target/release/build/fltk-sys/b8b331c855870b55/out/build/MinSizeRel/cfltk.lib")
  elseif(CMAKE_INSTALL_CONFIG_NAME MATCHES "^([Rr][Ee][Ll][Ww][Ii][Tt][Hh][Dd][Ee][Bb][Ii][Nn][Ff][Oo])$")
    file(INSTALL DESTINATION "${CMAKE_INSTALL_PREFIX}/lib" TYPE STATIC_LIBRARY FILES "C:/Users/user/Documents/infalsus_rating/target/release/build/fltk-sys/b8b331c855870b55/out/build/RelWithDebInfo/cfltk.lib")
  endif()
endif()

if(CMAKE_INSTALL_COMPONENT STREQUAL "Unspecified" OR NOT CMAKE_INSTALL_COMPONENT)
  if(CMAKE_INSTALL_CONFIG_NAME MATCHES "^([Dd][Ee][Bb][Uu][Gg])$")
    file(INSTALL DESTINATION "${CMAKE_INSTALL_PREFIX}/include/cfltk" TYPE FILE FILES
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_box.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_browser.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_button.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_dialog.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_draw.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_enums.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_group.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_image.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_input.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_lock.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_macros.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_menu.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_misc.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_prefs.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_printer.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_surface.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_table.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_term.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_text.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_tree.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_utils.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_valuator.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_widget.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_widget.hpp"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_window.h"
      )
  elseif(CMAKE_INSTALL_CONFIG_NAME MATCHES "^([Rr][Ee][Ll][Ee][Aa][Ss][Ee])$")
    file(INSTALL DESTINATION "${CMAKE_INSTALL_PREFIX}/include/cfltk" TYPE FILE FILES
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_box.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_browser.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_button.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_dialog.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_draw.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_enums.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_group.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_image.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_input.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_lock.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_macros.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_menu.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_misc.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_prefs.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_printer.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_surface.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_table.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_term.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_text.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_tree.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_utils.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_valuator.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_widget.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_widget.hpp"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_window.h"
      )
  elseif(CMAKE_INSTALL_CONFIG_NAME MATCHES "^([Mm][Ii][Nn][Ss][Ii][Zz][Ee][Rr][Ee][Ll])$")
    file(INSTALL DESTINATION "${CMAKE_INSTALL_PREFIX}/include/cfltk" TYPE FILE FILES
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_box.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_browser.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_button.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_dialog.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_draw.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_enums.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_group.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_image.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_input.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_lock.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_macros.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_menu.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_misc.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_prefs.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_printer.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_surface.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_table.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_term.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_text.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_tree.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_utils.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_valuator.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_widget.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_widget.hpp"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_window.h"
      )
  elseif(CMAKE_INSTALL_CONFIG_NAME MATCHES "^([Rr][Ee][Ll][Ww][Ii][Tt][Hh][Dd][Ee][Bb][Ii][Nn][Ff][Oo])$")
    file(INSTALL DESTINATION "${CMAKE_INSTALL_PREFIX}/include/cfltk" TYPE FILE FILES
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_box.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_browser.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_button.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_dialog.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_draw.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_enums.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_group.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_image.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_input.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_lock.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_macros.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_menu.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_misc.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_prefs.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_printer.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_surface.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_table.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_term.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_text.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_tree.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_utils.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_valuator.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_widget.h"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_widget.hpp"
      "C:/Users/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fltk-sys-1.5.24/cfltk/include/cfltk/cfl_window.h"
      )
  endif()
endif()

if(CMAKE_INSTALL_COMPONENT STREQUAL "Unspecified" OR NOT CMAKE_INSTALL_COMPONENT)
  if(EXISTS "$ENV{DESTDIR}${CMAKE_INSTALL_PREFIX}/lib/cmake/cfltk/cfltkTargets.cmake")
    file(DIFFERENT _cmake_export_file_changed FILES
         "$ENV{DESTDIR}${CMAKE_INSTALL_PREFIX}/lib/cmake/cfltk/cfltkTargets.cmake"
         "C:/Users/user/Documents/infalsus_rating/target/release/build/fltk-sys/b8b331c855870b55/out/build/CMakeFiles/Export/4d3192243aff936008bcd16677187fc9/cfltkTargets.cmake")
    if(_cmake_export_file_changed)
      file(GLOB _cmake_old_config_files "$ENV{DESTDIR}${CMAKE_INSTALL_PREFIX}/lib/cmake/cfltk/cfltkTargets-*.cmake")
      if(_cmake_old_config_files)
        string(REPLACE ";" ", " _cmake_old_config_files_text "${_cmake_old_config_files}")
        message(STATUS "Old export file \"$ENV{DESTDIR}${CMAKE_INSTALL_PREFIX}/lib/cmake/cfltk/cfltkTargets.cmake\" will be replaced.  Removing files [${_cmake_old_config_files_text}].")
        unset(_cmake_old_config_files_text)
        file(REMOVE ${_cmake_old_config_files})
      endif()
      unset(_cmake_old_config_files)
    endif()
    unset(_cmake_export_file_changed)
  endif()
  file(INSTALL DESTINATION "${CMAKE_INSTALL_PREFIX}/lib/cmake/cfltk" TYPE FILE FILES "C:/Users/user/Documents/infalsus_rating/target/release/build/fltk-sys/b8b331c855870b55/out/build/CMakeFiles/Export/4d3192243aff936008bcd16677187fc9/cfltkTargets.cmake")
  if(CMAKE_INSTALL_CONFIG_NAME MATCHES "^([Dd][Ee][Bb][Uu][Gg])$")
    file(INSTALL DESTINATION "${CMAKE_INSTALL_PREFIX}/lib/cmake/cfltk" TYPE FILE FILES "C:/Users/user/Documents/infalsus_rating/target/release/build/fltk-sys/b8b331c855870b55/out/build/CMakeFiles/Export/4d3192243aff936008bcd16677187fc9/cfltkTargets-debug.cmake")
  endif()
  if(CMAKE_INSTALL_CONFIG_NAME MATCHES "^([Mm][Ii][Nn][Ss][Ii][Zz][Ee][Rr][Ee][Ll])$")
    file(INSTALL DESTINATION "${CMAKE_INSTALL_PREFIX}/lib/cmake/cfltk" TYPE FILE FILES "C:/Users/user/Documents/infalsus_rating/target/release/build/fltk-sys/b8b331c855870b55/out/build/CMakeFiles/Export/4d3192243aff936008bcd16677187fc9/cfltkTargets-minsizerel.cmake")
  endif()
  if(CMAKE_INSTALL_CONFIG_NAME MATCHES "^([Rr][Ee][Ll][Ww][Ii][Tt][Hh][Dd][Ee][Bb][Ii][Nn][Ff][Oo])$")
    file(INSTALL DESTINATION "${CMAKE_INSTALL_PREFIX}/lib/cmake/cfltk" TYPE FILE FILES "C:/Users/user/Documents/infalsus_rating/target/release/build/fltk-sys/b8b331c855870b55/out/build/CMakeFiles/Export/4d3192243aff936008bcd16677187fc9/cfltkTargets-relwithdebinfo.cmake")
  endif()
  if(CMAKE_INSTALL_CONFIG_NAME MATCHES "^([Rr][Ee][Ll][Ee][Aa][Ss][Ee])$")
    file(INSTALL DESTINATION "${CMAKE_INSTALL_PREFIX}/lib/cmake/cfltk" TYPE FILE FILES "C:/Users/user/Documents/infalsus_rating/target/release/build/fltk-sys/b8b331c855870b55/out/build/CMakeFiles/Export/4d3192243aff936008bcd16677187fc9/cfltkTargets-release.cmake")
  endif()
endif()

if(CMAKE_INSTALL_COMPONENT STREQUAL "Unspecified" OR NOT CMAKE_INSTALL_COMPONENT)
  file(INSTALL DESTINATION "${CMAKE_INSTALL_PREFIX}/lib/cmake/cfltk" TYPE FILE FILES
    "C:/Users/user/Documents/infalsus_rating/target/release/build/fltk-sys/b8b331c855870b55/out/build/cfltkConfig.cmake"
    "C:/Users/user/Documents/infalsus_rating/target/release/build/fltk-sys/b8b331c855870b55/out/build/cfltkConfigVersion.cmake"
    )
endif()

if(CMAKE_INSTALL_COMPONENT STREQUAL "Unspecified" OR NOT CMAKE_INSTALL_COMPONENT)
  file(INSTALL DESTINATION "${CMAKE_INSTALL_PREFIX}/share/pkgconfig" TYPE FILE FILES "C:/Users/user/Documents/infalsus_rating/target/release/build/fltk-sys/b8b331c855870b55/out/build/cfltk.pc")
endif()

string(REPLACE ";" "\n" CMAKE_INSTALL_MANIFEST_CONTENT
       "${CMAKE_INSTALL_MANIFEST_FILES}")
if(CMAKE_INSTALL_LOCAL_ONLY)
  file(WRITE "C:/Users/user/Documents/infalsus_rating/target/release/build/fltk-sys/b8b331c855870b55/out/build/install_local_manifest.txt"
     "${CMAKE_INSTALL_MANIFEST_CONTENT}")
endif()
if(CMAKE_INSTALL_COMPONENT)
  if(CMAKE_INSTALL_COMPONENT MATCHES "^[a-zA-Z0-9_.+-]+$")
    set(CMAKE_INSTALL_MANIFEST "install_manifest_${CMAKE_INSTALL_COMPONENT}.txt")
  else()
    string(MD5 CMAKE_INST_COMP_HASH "${CMAKE_INSTALL_COMPONENT}")
    set(CMAKE_INSTALL_MANIFEST "install_manifest_${CMAKE_INST_COMP_HASH}.txt")
    unset(CMAKE_INST_COMP_HASH)
  endif()
else()
  set(CMAKE_INSTALL_MANIFEST "install_manifest.txt")
endif()

if(NOT CMAKE_INSTALL_LOCAL_ONLY)
  file(WRITE "C:/Users/user/Documents/infalsus_rating/target/release/build/fltk-sys/b8b331c855870b55/out/build/${CMAKE_INSTALL_MANIFEST}"
     "${CMAKE_INSTALL_MANIFEST_CONTENT}")
endif()
