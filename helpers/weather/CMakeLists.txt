# SPDX-FileCopyrightText: 2026 Project Ro-ASD
# SPDX-License-Identifier: GPL-3.0-or-later

cmake_minimum_required(VERSION 3.20)
project(ro-pulse-weather VERSION 0.1.10 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

find_package(ECM 6.0 REQUIRED NO_MODULE)
set(CMAKE_MODULE_PATH ${ECM_MODULE_PATH} ${CMAKE_MODULE_PATH})
set(KDE_COMPILERSETTINGS_LEVEL 6.0)
include(KDEInstallDirs)
include(KDECMakeSettings)
include(KDECompilerSettings NO_POLICY_SCOPE)
include(ECMAddTests)

find_package(Qt6 6.6 REQUIRED COMPONENTS Core Network)

find_package(KF6 6.0 REQUIRED COMPONENTS Config I18n)

set(CMAKE_AUTOMOC ON)

# Open-Meteo yanıtlarını JSON'a çeviren saf kod; hem program hem test kullanır.
add_library(ropulseweather_parse STATIC weatherjson.cpp)
target_link_libraries(ropulseweather_parse PUBLIC Qt6::Core)

add_executable(ro-pulse-weather main.cpp)
target_link_libraries(ro-pulse-weather PRIVATE
    ropulseweather_parse
    Qt6::Core
    KF6::ConfigCore
    KF6::I18n
    Qt6::Network
)

target_compile_definitions(ro-pulse-weather PRIVATE RO_PULSE_VERSION="${PROJECT_VERSION}")

ki18n_install(po)
install(TARGETS ro-pulse-weather ${KDE_INSTALL_TARGETS_DEFAULT_ARGS})

if(BUILD_TESTING)
    find_package(Qt6 REQUIRED COMPONENTS Network Test)
    ecm_add_test(weatherjsontest.cpp
        TEST_NAME weatherjsontest
        LINK_LIBRARIES ropulseweather_parse Qt6::Test
    )
    ecm_add_test(weatherclitest.cpp
        TEST_NAME weatherclitest
        LINK_LIBRARIES Qt6::Core Qt6::Network Qt6::Test
    )
    target_compile_definitions(weatherclitest PRIVATE HELPER="$<TARGET_FILE:ro-pulse-weather>")
    add_dependencies(weatherclitest ro-pulse-weather)
endif()
