/*
    SPDX-FileCopyrightText: 2026 Project Ro-ASD

    SPDX-License-Identifier: GPL-3.0-or-later
*/

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

import org.kde.kirigami as Kirigami
import org.kde.kcmutils as KCM
import org.kde.private.kcm_ro_pulse

KCM.SimpleKCM {
    id: root

    // Same names and values as preset() in crates/pulse-core/src/config.rs; the values live in ropulse.cpp.
    readonly property var presets: [
        { name: "default", text: i18nc("@action:button preset", "Default"),
          description: i18nc("@info preset", "Black pill at the top center, blurred album art, all modules on.") },
        { name: "simple", text: i18nc("@action:button preset", "Simple"),
          description: i18nc("@info preset", "Small, no album art, hidden when idle; weather, timer and devices off.") },
        { name: "vivid", text: i18nc("@action:button preset", "Vivid"),
          description: i18nc("@info preset", "Large island, vivid album art, pink accent, events stay longer.") },
        { name: "focus", text: i18nc("@action:button preset", "Focus"),
          description: i18nc("@info preset", "Never shown over windows that cover the screen; devices off.") },
        { name: "panel", text: i18nc("@action:button preset", "Panel style"),
          description: i18nc("@info preset", "Dark gray, soft corners, top left; opens on click.") },
        { name: "glass", text: i18nc("@action:button preset", "Glass"),
          description: i18nc("@info preset", "Translucent surface, green accent, soft corners.") },
        { name: "ro", text: i18nc("@action:button preset", "Ro"),
          description: i18nc("@info preset", "Ro theme colors: Complementary surface, system accent, no album art background.") },
        { name: "lowpower", text: i18nc("@action:button preset", "Low power"),
          description: i18nc("@info preset", "No animation or album art, no window when idle, no network requests for weather.") }
    ]

    property string hoveredPreset: ""

    // Widest an item can be without running out of a narrow page (or a high scale).
    readonly property real roomWidth: width - Kirigami.Units.gridUnit * 3

    function presetDescription(name) {
        const preset = root.presets.find(p => p.name === name);
        return preset ? preset.description : "";
    }

    // Pulse'u tamamen açıp kapatan anahtar; kapalıyken diğer ayarlar devre dışı.
    header: ColumnLayout {
        spacing: Kirigami.Units.smallSpacing

        QQC2.Switch {
            Layout.leftMargin: Kirigami.Units.gridUnit
            Layout.topMargin: Kirigami.Units.largeSpacing
            text: i18nc("@option:check", "Use Pulse")
            checked: kcm.settings.enabled
            onToggled: kcm.settings.enabled = checked
        }

        QQC2.Label {
            Layout.fillWidth: true
            Layout.leftMargin: Kirigami.Units.gridUnit
            Layout.rightMargin: Kirigami.Units.gridUnit
            Layout.bottomMargin: Kirigami.Units.largeSpacing
            wrapMode: Text.Wrap
            opacity: 0.7
            text: kcm.settings.enabled
                  ? i18nc("@info", "The live island at the edge of the screen.")
                  : i18nc("@info", "Pulse is off: the island does not run, and notifications, music, clipboard and indicators stay in Control Center.")
        }

        Kirigami.Separator {
            Layout.fillWidth: true
        }
    }

    Kirigami.FormLayout {
        enabled: kcm.settings.enabled

        // ---- Presets ------------------------------------------------------

        Kirigami.Separator {
            Kirigami.FormData.isSection: true
            Kirigami.FormData.label: i18nc("@title:section", "Presets")
        }

        ColumnLayout {
            Layout.fillWidth: true
            Layout.maximumWidth: Kirigami.Units.gridUnit * 30
            spacing: Kirigami.Units.smallSpacing

            GridLayout {
                // Fewer columns in a narrow window or at a high scale
                columns: root.width >= Kirigami.Units.gridUnit * 28 ? 4 : 2
                rowSpacing: Kirigami.Units.smallSpacing
                columnSpacing: Kirigami.Units.smallSpacing

                Repeater {
                    model: root.presets

                    delegate: QQC2.Button {
                        required property var modelData

                        Layout.fillWidth: true
                        text: modelData.text
                        checkable: true
                        checked: kcm.currentPreset === modelData.name
                        Accessible.description: modelData.description
                        onClicked: {
                            kcm.applyPreset(modelData.name);
                            // The binding above decides; a click must not leave it unchecked or checked by itself.
                            checked = Qt.binding(() => kcm.currentPreset === modelData.name);
                        }
                        onHoveredChanged: {
                            if (hovered) {
                                root.hoveredPreset = modelData.name;
                            } else if (root.hoveredPreset === modelData.name) {
                                root.hoveredPreset = "";
                            }
                        }
                    }
                }
            }

            QQC2.Label {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                opacity: 0.7
                text: root.presetDescription(root.hoveredPreset || kcm.currentPreset)
                      || i18nc("@info", "Pick a preset or change the settings one by one below. The island updates when you apply.")
            }
        }

        // ---- Appearance ---------------------------------------------------

        Kirigami.Separator {
            Kirigami.FormData.isSection: true
            Kirigami.FormData.label: i18nc("@title:section", "Appearance")
        }

        ChoiceCombo {
            Kirigami.FormData.label: i18nc("@label:listbox", "Island color:")
            settingName: "Surface"
            current: kcm.settings.surface
            choices: [
                { value: "black", text: i18nc("@item:inlistbox island color", "Black") },
                { value: "gray", text: i18nc("@item:inlistbox island color", "Dark gray") },
                { value: "glass", text: i18nc("@item:inlistbox island color", "Translucent") },
                { value: "accent", text: i18nc("@item:inlistbox island color", "Accent tint") },
                { value: "ro", text: i18nc("@item:inlistbox island color", "Ro theme (Complementary)") }
            ]
            onPicked: value => kcm.settings.surface = value
        }

        ChoiceCombo {
            Kirigami.FormData.label: i18nc("@label:listbox", "Accent color:")
            settingName: "Accent"
            current: kcm.settings.accent
            choices: [
                { value: "blue", text: i18nc("@item:inlistbox accent color", "Blue") },
                { value: "green", text: i18nc("@item:inlistbox accent color", "Green") },
                { value: "orange", text: i18nc("@item:inlistbox accent color", "Orange") },
                { value: "purple", text: i18nc("@item:inlistbox accent color", "Purple") },
                { value: "pink", text: i18nc("@item:inlistbox accent color", "Pink") },
                { value: "system", text: i18nc("@item:inlistbox accent color", "System accent") }
            ]
            onPicked: value => kcm.settings.accent = value
        }

        ChoiceCombo {
            Kirigami.FormData.label: i18nc("@label:listbox", "Album art background:")
            settingName: "AlbumArt"
            current: kcm.settings.albumArt
            choices: [
                { value: "off", text: i18nc("@item:inlistbox album art", "Off") },
                { value: "blur", text: i18nc("@item:inlistbox album art", "Blurred") },
                { value: "vivid", text: i18nc("@item:inlistbox album art", "Vivid") }
            ]
            onPicked: value => kcm.settings.albumArt = value
        }

        ChoiceCombo {
            Kirigami.FormData.label: i18nc("@label:listbox", "Corners:")
            settingName: "Shape"
            current: kcm.settings.shape
            choices: [
                { value: "pill", text: i18nc("@item:inlistbox corner shape", "Pill") },
                { value: "soft", text: i18nc("@item:inlistbox corner shape", "Soft") }
            ]
            onPicked: value => kcm.settings.shape = value
        }

        ChoiceCombo {
            Kirigami.FormData.label: i18nc("@label:listbox", "Size:")
            settingName: "Size"
            current: kcm.settings.size
            choices: [
                { value: "s", text: i18nc("@item:inlistbox island size", "Small") },
                { value: "m", text: i18nc("@item:inlistbox island size", "Normal") },
                { value: "l", text: i18nc("@item:inlistbox island size", "Large") }
            ]
            onPicked: value => kcm.settings.size = value
        }

        RowLayout {
            Kirigami.FormData.label: i18nc("@label:listbox", "Position:")
            spacing: Kirigami.Units.smallSpacing

            ChoiceCombo {
                readonly property bool dragged: kcm.settings.position === "free"
                readonly property var spots: [
                    { value: "top-left", text: i18nc("@item:inlistbox island position", "Top left") },
                    { value: "top-center", text: i18nc("@item:inlistbox island position", "Top center") },
                    { value: "top-right", text: i18nc("@item:inlistbox island position", "Top right") },
                    { value: "bottom-left", text: i18nc("@item:inlistbox island position", "Bottom left") },
                    { value: "bottom-center", text: i18nc("@item:inlistbox island position", "Bottom center") },
                    { value: "bottom-right", text: i18nc("@item:inlistbox island position", "Bottom right") }
                ]

                settingName: "Position"
                Accessible.name: i18nc("@label:listbox", "Position:")
                current: dragged ? "free" : `${kcm.settings.edge}-${kcm.settings.position}`
                // Sürüklenen yer yalnız ada oradayken listededir; buradan seçilemez.
                choices: dragged ? spots.concat([{
                    value: "free",
                    text: kcm.settings.edge === "bottom"
                          ? i18nc("@item:inlistbox island position", "Where you dragged it (bottom)")
                          : i18nc("@item:inlistbox island position", "Where you dragged it (top)")
                }]) : spots
                onPicked: value => {
                    if (value === "free") {
                        return;
                    }
                    const [edge, position] = value.split("-");
                    kcm.settings.edge = edge;
                    kcm.settings.position = position;
                }
            }

            QQC2.Button {
                text: i18nc("@action:button", "Reset position")
                icon.name: "edit-undo-symbolic"
                enabled: kcm.settings.position !== "center" || kcm.settings.edge !== "top" || kcm.settings.output !== ""
                onClicked: kcm.resetPosition()
            }
        }

        QQC2.Label {
            Layout.fillWidth: true
            Layout.maximumWidth: Kirigami.Units.gridUnit * 22
            wrapMode: Text.Wrap
            opacity: 0.7
            font: Kirigami.Theme.smallFont
            text: kcm.settings.output === ""
                  ? i18nc("@info", "On the primary screen. Drag the island to move it along the top or bottom edge, or to another screen.")
                  : i18nc("@info %1 is a connector name such as HDMI-A-1", "On screen %1; while it is disconnected, on the primary screen. Drag the island to move it.", kcm.settings.output)
        }

        // ---- Behavior -----------------------------------------------------

        Kirigami.Separator {
            Kirigami.FormData.isSection: true
            Kirigami.FormData.label: i18nc("@title:section", "Behavior")
        }

        ChoiceCombo {
            Kirigami.FormData.label: i18nc("@label:listbox", "When idle:")
            settingName: "Idle"
            current: kcm.settings.idle
            choices: [
                { value: "show", text: i18nc("@item:inlistbox idle island", "Show") },
                { value: "hide", text: i18nc("@item:inlistbox idle island", "Hide") }
            ]
            onPicked: value => kcm.settings.idle = value
        }

        ChoiceCombo {
            Kirigami.FormData.label: i18nc("@label:listbox", "While music plays:")
            settingName: "MusicView"
            current: kcm.settings.musicView
            choices: [
                { value: "brief", text: i18nc("@item:inlistbox island while music plays", "Show briefly on a new track") },
                { value: "always", text: i18nc("@item:inlistbox island while music plays", "Keep the track visible") }
            ]
            onPicked: value => kcm.settings.musicView = value
        }

        ChoiceCombo {
            Kirigami.FormData.label: i18nc("@label:listbox", "Over full-screen windows:")
            settingName: "Fullscreen"
            current: kcm.settings.fullscreen
            choices: [
                { value: "show", text: i18nc("@item:inlistbox full-screen windows", "Always show") },
                { value: "peek", text: i18nc("@item:inlistbox full-screen windows", "Show briefly on events") },
                { value: "never", text: i18nc("@item:inlistbox full-screen windows", "Never show") }
            ]
            onPicked: value => kcm.settings.fullscreen = value
        }

        // Ada gizlenince ekranı kaplayan pencerenin üstünde kalan çizgi; süre dolunca o da kalkar.
        RowLayout {
            Kirigami.FormData.label: i18nc("@label:spinbox", "Hide the line after:")
            spacing: Kirigami.Units.smallSpacing

            QQC2.SpinBox {
                id: handleTimeout
                from: 1
                to: 60
                value: kcm.settings.handleTimeout
                onValueModified: kcm.settings.handleTimeout = value
                textFromValue: (value, locale) => i18ncp("@item:valuesuffix spinbox", "%1 second", "%1 seconds", value)
                valueFromText: (text, locale) => parseInt(text) || 10
                Accessible.name: i18nc("@label:spinbox", "Hide the line after:")

                KCM.SettingStateBinding {
                    configObject: kcm.settings
                    settingName: "HandleTimeout"
                }
            }
        }

        QQC2.Label {
            Layout.fillWidth: true
            Layout.maximumWidth: Kirigami.Units.gridUnit * 22
            wrapMode: Text.Wrap
            opacity: 0.7
            font: Kirigami.Theme.smallFont
            text: i18nc("@info", "Over a maximized or full-screen window the island shrinks to a thin line, then the line disappears too. The next event brings the island back.")
        }

        ChoiceCombo {
            Kirigami.FormData.label: i18nc("@label:listbox", "Open:")
            settingName: "Expand"
            current: kcm.settings.expand
            choices: [
                { value: "hover", text: i18nc("@item:inlistbox open island", "On hover") },
                { value: "click", text: i18nc("@item:inlistbox open island", "On click") }
            ]
            onPicked: value => kcm.settings.expand = value
        }

        ChoiceCombo {
            Kirigami.FormData.label: i18nc("@label:listbox", "Event duration:")
            settingName: "EventDuration"
            current: kcm.settings.eventDuration
            choices: [
                { value: "s", text: i18nc("@item:inlistbox event duration", "Short") },
                { value: "m", text: i18nc("@item:inlistbox event duration", "Normal") },
                { value: "l", text: i18nc("@item:inlistbox event duration", "Long") }
            ]
            onPicked: value => kcm.settings.eventDuration = value
        }

        ChoiceCombo {
            Kirigami.FormData.label: i18nc("@label:listbox", "Animation:")
            settingName: "Animation"
            current: kcm.settings.animation
            choices: [
                { value: "spring", text: i18nc("@item:inlistbox animation", "Springy") },
                { value: "smooth", text: i18nc("@item:inlistbox animation", "Smooth") },
                { value: "off", text: i18nc("@item:inlistbox animation", "Off") }
            ]
            onPicked: value => kcm.settings.animation = value
        }

        SettingCheckBox {
            text: i18nc("@option:check", "Track controls in the volume indicator while music plays")
            settingName: "VolumeMusicControls"
            checked: kcm.settings.volumeMusicControls
            onToggled: kcm.settings.volumeMusicControls = checked
        }

        // ---- Pulse and Control Center ------------------------------------
        // docs/PLACEMENT.md: "system" = Control Center and Plasma's own popups.

        Kirigami.Separator {
            Kirigami.FormData.isSection: true
            Kirigami.FormData.label: i18nc("@title:section", "Pulse and Control Center")
        }

        QQC2.Label {
            Layout.fillWidth: true
            Layout.maximumWidth: Kirigami.Units.gridUnit * 22
            wrapMode: Text.Wrap
            opacity: 0.7
            text: i18nc("@info", "Choose where each one appears. When Pulse is off, everything stays in Control Center.")
        }

        ChoiceCombo {
            Kirigami.FormData.label: i18nc("@label:listbox", "Notifications:")
            settingName: "PlaceNotifications"
            current: kcm.settings.placeNotifications
            choices: [
                { value: "pulse", text: i18nc("@item:inlistbox where it appears", "Pulse only") },
                { value: "system", text: i18nc("@item:inlistbox notifications", "Control Center and pop-ups only") },
                { value: "both", text: i18nc("@item:inlistbox where it appears", "Both") }
            ]
            onPicked: value => kcm.settings.placeNotifications = value
        }

        ChoiceCombo {
            Kirigami.FormData.label: i18nc("@label:listbox", "Music:")
            settingName: "PlaceMusic"
            current: kcm.settings.placeMusic
            choices: [
                { value: "pulse", text: i18nc("@item:inlistbox where it appears", "Pulse only") },
                { value: "system", text: i18nc("@item:inlistbox where it appears", "Control Center only") },
                { value: "both", text: i18nc("@item:inlistbox where it appears", "Both") }
            ]
            onPicked: value => kcm.settings.placeMusic = value
        }

        ChoiceCombo {
            Kirigami.FormData.label: i18nc("@label:listbox", "Clipboard history:")
            settingName: "PlaceClipboard"
            current: kcm.settings.placeClipboard
            choices: [
                { value: "pulse", text: i18nc("@item:inlistbox where it appears", "Pulse only") },
                { value: "system", text: i18nc("@item:inlistbox where it appears", "Control Center only") },
                { value: "both", text: i18nc("@item:inlistbox where it appears", "Both") }
            ]
            onPicked: value => kcm.settings.placeClipboard = value
        }

        ChoiceCombo {
            Kirigami.FormData.label: i18nc("@label:listbox", "Volume and brightness:")
            settingName: "PlaceOsd"
            current: kcm.settings.placeOsd
            choices: [
                { value: "pulse", text: i18nc("@item:inlistbox where it appears", "Pulse only") },
                { value: "system", text: i18nc("@item:inlistbox volume indicator", "Plasma's indicator only") },
                { value: "both", text: i18nc("@item:inlistbox where it appears", "Both") }
            ]
            onPicked: value => kcm.settings.placeOsd = value
        }

        // ---- Modules ------------------------------------------------------

        Kirigami.Separator {
            Kirigami.FormData.isSection: true
            Kirigami.FormData.label: i18nc("@title:section", "Modules")
        }

        SettingCheckBox {
            Kirigami.FormData.label: i18nc("@label", "Show on the island:")
            text: i18nc("@option:check module", "Weather")
            settingName: "ModuleWeather"
            checked: kcm.settings.moduleWeather
            onToggled: kcm.settings.moduleWeather = checked
        }

        SettingCheckBox {
            text: i18nc("@option:check module", "Timer")
            settingName: "ModuleTimer"
            checked: kcm.settings.moduleTimer
            onToggled: kcm.settings.moduleTimer = checked
        }

        SettingCheckBox {
            text: i18nc("@option:check module", "Bluetooth devices")
            settingName: "ModuleBluetooth"
            checked: kcm.settings.moduleBluetooth
            onToggled: kcm.settings.moduleBluetooth = checked
        }

        // ---- Weather ------------------------------------------------------

        Kirigami.Separator {
            Kirigami.FormData.isSection: true
            Kirigami.FormData.label: i18nc("@title:section", "Weather")
        }

        QQC2.TextField {
            id: weatherSearchField
            Kirigami.FormData.label: i18nc("@label:textbox", "Location:")
            Layout.preferredWidth: Math.min(Kirigami.Units.gridUnit * 18, root.roomWidth)
            placeholderText: i18nc("@info:placeholder", "Search for a city")
            Component.onCompleted: text = kcm.weatherPlace
            onTextEdited: weatherSearchDelay.restart()
            onAccepted: {
                weatherSearchDelay.stop();
                kcm.searchPlaces(text);
            }

            Timer {
                id: weatherSearchDelay
                interval: 350
                onTriggered: kcm.searchPlaces(weatherSearchField.text)
            }

            // Picking a place, Reset and reloading all change the source; the field shows its place name.
            Connections {
                target: kcm
                function onWeatherSourceChanged() {
                    weatherSearchDelay.stop();
                    weatherSearchField.text = kcm.weatherPlace;
                }
            }
        }

        ListView {
            id: weatherResultsList
            implicitWidth: Kirigami.Units.gridUnit * 18
            implicitHeight: Kirigami.Units.gridUnit * 7
            visible: kcm.searchState === RoPulse.Found
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            model: kcm.places

            QQC2.ScrollBar.vertical: QQC2.ScrollBar {}

            delegate: QQC2.ItemDelegate {
                required property var modelData

                width: ListView.view.width
                text: modelData.name
                onClicked: {
                    kcm.weatherSource = modelData.source;
                    kcm.clearSearch();
                }
            }
        }

        QQC2.Label {
            Layout.preferredWidth: Math.min(Kirigami.Units.gridUnit * 18, root.roomWidth)
            visible: text.length > 0
            wrapMode: Text.Wrap
            opacity: 0.7
            text: {
                switch (kcm.searchState) {
                case RoPulse.Searching:
                    return i18nc("@info", "Searching…");
                case RoPulse.NotFound:
                    return i18nc("@info", "No places found");
                case RoPulse.Failed:
                    return i18nc("@info", "Could not search for places. Check the network connection.");
                case RoPulse.HelperMissing:
                    return i18nc("@info", "The weather helper (ro-pulse-weather) is not installed.");
                default:
                    return kcm.weatherSource.length > 0 ? "" : i18nc("@info", "No location set; the weather page stays empty.");
                }
            }
        }

        QQC2.Label {
            Layout.preferredWidth: Math.min(Kirigami.Units.gridUnit * 18, root.roomWidth)
            wrapMode: Text.Wrap
            font: Kirigami.Theme.smallFont
            opacity: 0.7
            text: i18nc("@info", "The location is shared with the Ro weather widget. Weather data comes from KDE's weather service.")
        }
    }

    component ChoiceCombo: QQC2.ComboBox {
        id: combo

        required property string settingName
        required property string current
        required property var choices

        signal picked(string value)

        textRole: "text"
        valueRole: "value"
        // En uzun seçenek sığsın ("Yalnız Kontrol Merkezi ve balonlar" gibi).
        implicitContentWidthPolicy: QQC2.ComboBox.WidestText
        model: choices
        currentIndex: Math.max(0, choices.findIndex(choice => choice.value === current))
        onActivated: combo.picked(combo.currentValue)

        KCM.SettingStateBinding {
            configObject: kcm.settings
            settingName: combo.settingName
        }
    }

    component SettingCheckBox: QQC2.CheckBox {
        id: checkBox

        required property string settingName

        Layout.maximumWidth: root.roomWidth

        KCM.SettingStateBinding {
            configObject: kcm.settings
            settingName: checkBox.settingName
        }
    }
}
