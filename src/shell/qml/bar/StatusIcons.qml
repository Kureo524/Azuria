import QtQuick
import Azuria.Native

// Icônes d'état de la barre (docs/plan-refonte.md, phase 4) : son, micro, disposition clavier, réseau, batterie.
// Toutes suivent leur service en direct (événements de Windows, aucun sondage). La molette règle le volume sur
// l'icône du son ; un clic coupe ou rétablit le son ou le micro.
Column {
    id: root
    spacing: Tokens.spacing.sm

    readonly property int iconSize: 20

    // Son
    Item {
        width: root.width
        height: root.iconSize + 4
        visible: Audio.available
        Icon {
            anchors.centerIn: parent
            size: root.iconSize
            name: Audio.muted || Audio.volume === 0 ? "volume_off" : Audio.volume < 0.5 ? "volume_down" : "volume_up"
            color: Audio.muted ? Theme.outline : Theme.onSurfaceVariant
        }
        MouseArea {
            anchors.fill: parent
            onClicked: Audio.muted = !Audio.muted
            onWheel: wheel => Audio.volume = Math.max(0, Math.min(1, Audio.volume + (wheel.angleDelta.y > 0 ? 0.05 : -0.05)))
        }
    }

    // Micro
    Item {
        width: root.width
        height: root.iconSize + 4
        visible: Audio.micAvailable
        Icon {
            anchors.centerIn: parent
            size: root.iconSize
            name: Audio.micMuted ? "mic_off" : "mic"
            color: Audio.micMuted ? Theme.outline : Theme.onSurfaceVariant
        }
        MouseArea {
            anchors.fill: parent
            onClicked: Audio.micMuted = !Audio.micMuted
        }
    }

    // Disposition clavier
    Text {
        width: root.width
        horizontalAlignment: Text.AlignHCenter
        visible: Keyboard.shortName !== ""
        text: Keyboard.shortName
        color: Theme.onSurfaceVariant
        font.family: Tokens.font.sans
        font.pixelSize: Tokens.font.labelMedium
        font.weight: Font.Medium
    }

    // Réseau
    Item {
        width: root.width
        height: root.iconSize + 4
        Icon {
            anchors.centerIn: parent
            size: root.iconSize
            name: !Network.connected ? (Network.wifi ? "signal_wifi_statusbar_not_connected" : "wifi_off")
                : !Network.wifi ? "lan"
                : Network.signal >= 75 ? "signal_wifi_4_bar"
                : Network.signal >= 50 ? "network_wifi_3_bar"
                : Network.signal >= 25 ? "network_wifi_2_bar" : "network_wifi_1_bar"
            color: Network.connected && !Network.internet ? Theme.tertiary : Theme.onSurfaceVariant
            fill: 1
        }
    }

    // Batterie
    Item {
        width: root.width
        height: root.iconSize + 4
        visible: Power.hasBattery
        Icon {
            anchors.centerIn: parent
            size: root.iconSize
            fill: 1
            name: Power.charging ? "battery_charging_full"
                : Power.percent >= 95 ? "battery_full"
                : Power.percent <= 10 ? "battery_alert"
                : "battery_" + Math.max(0, Math.min(6, Math.floor(Power.percent / 14.3))) + "_bar"
            // Avertissement en tertiary, erreur réservée à error (docs/da.md §2).
            color: Power.percent <= 10 && !Power.pluggedIn ? Theme.error
                 : Power.percent <= 20 && !Power.pluggedIn ? Theme.tertiary : Theme.onSurfaceVariant
        }
    }
}
