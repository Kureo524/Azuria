import QtQuick
import Azuria.Native

// Galerie des composants (azuria shell gallery) : rôles du schéma, typographie, icônes et composants, avec les
// réglages du schéma pour juger le thème en direct. Sert aussi aux captures des PR. Fermée, elle est détruite.
Window {
    id: gallery
    width: 1040
    height: 760
    minimumWidth: 720
    minimumHeight: 480
    title: "Azuria — galerie"
    color: Theme.surface
    visible: false

    // Petite pastille cliquable (choix de variante, de mode, de couleur source).
    component Chip: Rectangle {
        id: chip
        property string text
        property bool selected: false
        property color swatch: "transparent"
        signal clicked()
        implicitWidth: row.implicitWidth + 24
        implicitHeight: 32
        radius: Tokens.rounding.small
        color: selected ? Theme.secondaryContainer : "transparent"
        border.width: selected ? 0 : 1
        border.color: Theme.outlineVariant
        Row {
            id: row
            anchors.centerIn: parent
            spacing: 6
            Rectangle {
                visible: chip.swatch.a > 0
                width: 14; height: 14; radius: 7
                anchors.verticalCenter: parent.verticalCenter
                color: chip.swatch
            }
            Label {
                anchors.verticalCenter: parent.verticalCenter
                text: chip.text
                font.pixelSize: Tokens.font.labelMedium
                font.weight: Font.Medium
                color: chip.selected ? Theme.onSecondaryContainer : Theme.onSurfaceVariant
            }
        }
        StateLayer { radius: chip.radius; onClicked: chip.clicked() }
    }

    component SectionTitle: Label {
        font.pixelSize: Tokens.font.titleMedium
        font.weight: Font.DemiBold
        color: Theme.primary
        topPadding: Tokens.spacing.lg
    }

    Flickable {
        anchors.fill: parent
        contentHeight: content.implicitHeight + Tokens.spacing.huge
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        Column {
            id: content
            x: Tokens.spacing.xxl
            y: Tokens.spacing.xxl
            width: parent.width - 2 * Tokens.spacing.xxl
            spacing: Tokens.spacing.md

            Row {
                spacing: Tokens.spacing.lg
                Rectangle {
                    width: 56; height: 56; radius: 28
                    color: Scheme.source
                    border.width: 2
                    border.color: Theme.outlineVariant
                }
                Column {
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 2
                    Label {
                        text: "Azuria " + Shell.version
                        font.pixelSize: Tokens.font.headlineSmall
                        font.weight: Font.DemiBold
                    }
                    Label {
                        text: "Source : " + Scheme.origin + " · " + Scheme.variant + " · " + (Scheme.dark ? "sombre" : "clair")
                        color: Theme.onSurfaceVariant
                        width: content.width - 80
                    }
                }
            }

            Label {
                visible: Shell.configWarnings.length > 0
                text: "Config : " + Shell.configWarnings.join(" · ")
                color: Theme.error
                wrapMode: Text.WordWrap
                width: content.width
            }

            SectionTitle { text: "Schéma" }
            Flow {
                width: content.width
                spacing: Tokens.spacing.sm
                Repeater {
                    model: Shell.variants
                    delegate: Chip {
                        required property string modelData
                        text: modelData
                        selected: Scheme.variant === modelData
                        onClicked: Shell.setScheme("", modelData, "")
                    }
                }
            }
            Flow {
                width: content.width
                spacing: Tokens.spacing.sm
                Chip { text: "Sombre"; selected: Scheme.dark; onClicked: Shell.setScheme("", "", "dark") }
                Chip { text: "Clair"; selected: !Scheme.dark; onClicked: Shell.setScheme("", "", "light") }
                Chip { text: "Fond d'écran"; selected: Scheme.origin.indexOf("couleur") !== 0; onClicked: Shell.setScheme("dynamic", "", "") }
                Repeater {
                    model: ["#6750a4", "#8fa4cc", "#b3261e", "#386a20", "#7d5260", "#e8b04a"]
                    delegate: Chip {
                        required property string modelData
                        text: modelData
                        swatch: modelData
                        selected: Scheme.origin === "couleur choisie " + modelData
                        onClicked: Shell.setScheme(modelData, "", "")
                    }
                }
            }

            SectionTitle { text: "Rôles" }
            Flow {
                width: content.width
                spacing: Tokens.spacing.sm
                Repeater {
                    model: Shell.roles
                    delegate: Rectangle {
                        required property string modelData
                        width: 150; height: 56
                        radius: Tokens.rounding.medium
                        color: Theme[modelData]
                        border.width: 1
                        border.color: Theme.outlineVariant
                        Label {
                            anchors.fill: parent
                            anchors.margins: Tokens.spacing.sm
                            text: modelData
                            font.pixelSize: Tokens.font.labelSmall
                            // Texte lisible sur toutes les pastilles : clair sur foncé, foncé sur clair.
                            color: Qt.colorEqual(parent.color, "transparent") || parent.color.hslLightness > 0.5 ? "#1c1b1f" : "#f4eff4"
                            verticalAlignment: Text.AlignBottom
                        }
                    }
                }
            }

            SectionTitle { text: "Services (en direct)" }
            Flow {
                width: content.width
                spacing: Tokens.spacing.md
                Surface {
                    width: 300; height: 96; level: 1
                    Column {
                        anchors.fill: parent; anchors.margins: Tokens.spacing.md; spacing: 4
                        Label { text: "Son · " + (Audio.available ? Audio.output : "aucune sortie"); font.weight: Font.Medium; width: parent.width }
                        Label { text: "Volume " + Math.round(Audio.volume * 100) + " %" + (Audio.muted ? " (coupé)" : ""); color: Theme.onSurfaceVariant }
                        Label { text: "Micro " + (Audio.micAvailable ? Math.round(Audio.micVolume * 100) + " %" + (Audio.micMuted ? " (coupé)" : "") : "absent"); color: Theme.onSurfaceVariant }
                    }
                    IconButton {
                        anchors.right: parent.right; anchors.bottom: parent.bottom; anchors.margins: Tokens.spacing.sm
                        icon: Audio.muted ? "volume_off" : "volume_up"
                        variant: "tonal"
                        onClicked: Audio.muted = !Audio.muted
                    }
                }
                Surface {
                    width: 220; height: 96; level: 1
                    Column {
                        anchors.fill: parent; anchors.margins: Tokens.spacing.md; spacing: 4
                        Label { text: "Batterie"; font.weight: Font.Medium }
                        Label {
                            text: Power.hasBattery ? Power.percent + " %" + (Power.charging ? " · en charge" : Power.pluggedIn ? " · secteur" : " · sur batterie") : "pas de batterie"
                            color: Theme.onSurfaceVariant
                        }
                    }
                }
                Surface {
                    width: 260; height: 96; level: 1
                    Column {
                        anchors.fill: parent; anchors.margins: Tokens.spacing.md; spacing: 4
                        Label { text: "Bureaux virtuels · " + Desktops.count; font.weight: Font.Medium }
                        Label { text: "Courant : " + (Desktops.names[Desktops.current] ?? "?"); color: Theme.onSurfaceVariant }
                    }
                }
                Surface {
                    width: 340; height: 96; level: 1
                    Column {
                        anchors.fill: parent; anchors.margins: Tokens.spacing.md; spacing: 4
                        Label { text: "Premier plan" + (Game.gameActive ? " · JEU" : "") + (Game.fullscreen ? " · plein écran" : ""); font.weight: Font.Medium }
                        Label { text: Game.foregroundExe.split("\\").pop() || "—"; color: Theme.onSurfaceVariant; width: parent.width }
                    }
                }
            }

            SectionTitle { text: "Typographie" }
            Label { text: "Display small · 36"; font.pixelSize: Tokens.font.displaySmall }
            Label { text: "Headline small · 24"; font.pixelSize: Tokens.font.headlineSmall }
            Label { text: "Title large · 22"; font.pixelSize: Tokens.font.titleLarge; font.weight: Font.Medium }
            Label { text: "Body large · 16 — Le vif zéphyr jubile sur les kumquats du clown gracieux."; font.pixelSize: Tokens.font.bodyLarge }
            Label { text: "Body medium · 14 — àâäéèêëîïôöùûüç ÀÉÈ œ € « » …"; color: Theme.onSurfaceVariant }
            Label { text: "Label small · 11"; font.pixelSize: Tokens.font.labelSmall; color: Theme.onSurfaceVariant }
            Label { text: "17:04"; font.family: Tokens.font.clock; font.pixelSize: 48; font.weight: Font.Medium; color: Theme.primary }

            SectionTitle { text: "Icônes (" + Object.keys(Icons.codepoints).length + ")" }
            Flow {
                width: content.width
                spacing: Tokens.spacing.xs
                Repeater {
                    model: Object.keys(Icons.codepoints)
                    delegate: Item {
                        required property string modelData
                        width: 40; height: 40
                        Icon {
                            id: glyph
                            anchors.centerIn: parent
                            name: modelData
                            size: 24
                            fill: hover.containsMouse ? 1 : 0
                            color: hover.containsMouse ? Theme.primary : Theme.onSurfaceVariant
                        }
                        MouseArea { id: hover; anchors.fill: parent; hoverEnabled: true }
                    }
                }
            }

            SectionTitle { text: "Composants" }
            Row {
                spacing: Tokens.spacing.lg
                Toggle { checked: true }
                Toggle { checked: false }
                IconButton { icon: "wifi"; selected: true }
                IconButton { icon: "bluetooth" }
                IconButton { icon: "dark_mode"; variant: "tonal" }
                IconButton { icon: "power_settings_new"; variant: "filled" }
            }
            Surface {
                width: content.width
                height: 64
                level: 1
                Tabs {
                    anchors.fill: parent
                    model: [{ icon: "dashboard", label: "Dashboard" }, { icon: "music_note", label: "Media" },
                            { icon: "speed", label: "Performance" }, { icon: "partly_cloudy_day", label: "Weather" }]
                }
            }
            Row {
                spacing: Tokens.spacing.md
                Repeater {
                    model: 5
                    delegate: Surface {
                        required property int index
                        level: index
                        width: 120; height: 72
                        Label {
                            anchors.centerIn: parent
                            text: "surface " + index
                            color: Theme.onSurfaceVariant
                        }
                    }
                }
            }
        }
    }
}
