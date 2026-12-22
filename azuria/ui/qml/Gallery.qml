import QtQuick

// Planche des états : les mêmes composants que la scène, chacun forcé dans un état.
Rectangle {
    id: root
    color: Theme.role.panel
    readonly property var states_: [["", "Repos"], ["hover", "Survol"], ["pressed", "Pressé"], ["selected", "Sélection clavier"], ["disabled", "Indisponible"]]

    Row {
        anchors.centerIn: parent
        spacing: Theme.space(12)
        Column {
            spacing: Theme.space(3)
            Label { role: "panelTitle"; text: "Résultat" }
            Repeater {
                model: root.states_
                Row {
                    required property var modelData
                    spacing: Theme.space(4)
                    Label { width: 112; height: Theme.control.entryHeight; role: "description"; tone: "secondary"; text: modelData[1] }
                    Entry { width: 420; forced: modelData[0] || "none"; item: ({ name: "Rider", description: "Environnement de développement", icon: "RD", tint: "iris" }) }
                }
            }
            Row {
                spacing: Theme.space(4)
                Label { width: 112; height: Theme.control.entryHeight; role: "description"; tone: "secondary"; text: "Survol, nom long" }
                Entry { width: 420; forced: "hover"; hintBelow: true; item: ({ name: "NetworkManager.SynchronizationContext.Tests.Integration.cs", description: "Script C# dans Projets / Azuria / Serveur / Réseau / Synchronisation", icon: "VS" }) }
            }
        }
        Column {
            spacing: Theme.space(3)
            Label { role: "panelTitle"; text: "Action" }
            Repeater {
                model: root.states_
                Row {
                    required property var modelData
                    spacing: Theme.space(2)
                    Action { width: 244; forced: modelData[0] || "none"; icon: "folder"; text: "Ouvrir l’emplacement" }
                    Action { width: 180; forced: modelData[0] || "none"; icon: "trash"; text: "Désinstaller…"; danger: true }
                }
            }
            Item { width: 1; height: Theme.space(2) }
            Label { role: "panelTitle"; text: "Typographie" }
            Label { role: "panelTitle"; text: "Titre de panneau, 16 medium" }
            Label { role: "entryTitle"; text: "Nom de résultat, 14 medium" }
            Label { role: "body"; text: "Texte standard, 14 regular" }
            Label { role: "description"; tone: "secondary"; text: "Description, 12 regular" }
            Label { role: "secondary"; tone: "secondary"; text: "Information secondaire, 11 regular" }
        }
    }
}
