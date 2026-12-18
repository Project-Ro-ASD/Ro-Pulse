# SPDX-FileCopyrightText: 2026 Project Ro-ASD
# SPDX-License-Identifier: GPL-3.0-or-later

cmake_minimum_required(VERSION 3.20)
project(kcm-ro-pulse VERSION 0.1.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

# Ro Pulse settings page under System Settings > Appearance & Style. Only public
# KDE extension points: a KCM plugin and its metadata. KDEInstallDirs asks qtpaths
# for Qt's plugin directory, so Qt is looked up after it (an earlier
# find_package(Qt6) makes ECM warn about GNUInstallDirs).

find_package(ECM 6.0 REQUIRED NO_MODULE)
set(CMAKE_MODULE_PATH ${ECM_MODULE_PATH} ${CMAKE_MODULE_PATH})
set(KDE_COMPILERSETTINGS_LEVEL 6.0)
include(KDEInstallDirs)
include(KDECMakeSettings)
include(KDECompilerSettings NO_POLICY_SCOPE)

find_package(Qt6 6.6 REQUIRED COMPONENTS Core DBus Qml Quick)
find_package(KF6 6.0 REQUIRED COMPONENTS Config CoreAddons I18n KCMUtils)

add_definitions(-DTRANSLATION_DOMAIN=\"kcm_ro_pulse\")

set(BUILD_SHARED_LIBS ON)
set(CMAKE_AUTOMOC ON)

kcmutils_add_qml_kcm(kcm_ro_pulse INSTALL_NAMESPACE "plasma/kcms/systemsettings")

target_sources(kcm_ro_pulse PRIVATE
    ropulse.cpp
)

kcmutils_generate_module_data(kcm_ro_pulse
    MODULE_DATA_HEADER ropulsedata.h
    MODULE_DATA_CLASS_NAME RoPulseData
    SETTINGS_HEADERS ropulsesettings.h
    SETTINGS_CLASSES RoPulseSettings
)

kconfig_add_kcfg_files(kcm_ro_pulse ropulsesettings.kcfgc GENERATE_MOC)

target_include_directories(kcm_ro_pulse PRIVATE ${CMAKE_CURRENT_BINARY_DIR})

target_link_libraries(kcm_ro_pulse PRIVATE
    Qt6::DBus
    Qt6::Qml
    Qt6::Quick
    KF6::ConfigCore
    KF6::CoreAddons
    KF6::I18n
    KF6::KCMUtils
    KF6::KCMUtilsQuick
)

ki18n_install(po)
