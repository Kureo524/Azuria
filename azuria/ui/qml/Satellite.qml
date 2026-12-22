import QtQuick

// Menu contextuel : les trois points quittent le résultat, s'étirent, et deviennent le panneau. Le point du milieu porte
// la surface ; les deux autres le précèdent et le suivent, puis s'y fondent. `progress` va de 0 à 1, dans les deux sens.
Item {
    id: root
    property real progress: 0
    property point from: Qt.point(0, 0)
    property real panelX: 0
    property real panelY: 0
    property var item: ({})
    property int current: -1
    property bool keyboard: false       // sélection venue du clavier : elle seule porte le fond et le filet
    property string forcedHover: ""
    readonly property real panelWidth: Theme.layout.satelliteWidth
    readonly property real panelHeight: content.height
    readonly property alias content: content
    readonly property alias actions: actions
    signal chosen(string action)

    // Deux temps qui se chevauchent : la matière sort du résultat en s'étirant vers l'extérieur, puis s'ouvre.
    // `head` est l'avant de la goutte, `tail` son arrière : il part plus tard, d'où l'étirement.
    readonly property real head: ease(Math.min(1, progress / 0.5))
    readonly property real tail: ease(Math.max(0, Math.min(1, (progress - 0.14) / 0.5)))
    readonly property real grow: ease(Math.max(0, (progress - 0.3) / 0.7))
    // La largeur arrive avant la hauteur : la surface est déjà à sa largeur quand le texte apparaît, jamais coupé.
    readonly property real widen: ease(Math.max(0, Math.min(1, (progress - 0.3) / 0.45)))
    function ease(k) { return k * k * (3 - 2 * k) }
    function mix(a, b, k) { return a + (b - a) * k }

    visible: progress > 0.001
    Accessible.role: Accessible.PopupMenu
    Accessible.name: "Actions pour " + (item.name || "")

    Floating {
        id: surface
        readonly property real pill: 14                 // épaisseur de la goutte qui porte les points
        readonly property real cy: root.mix(root.from.y, root.panelY + root.panelHeight / 2, root.grow)   // reste à hauteur du résultat, puis s'ouvre
        readonly property real leftEdge: root.mix(root.mix(root.from.x - 13, root.panelX, root.tail), root.panelX, root.widen)
        readonly property real rightEdge: root.mix(root.mix(root.from.x + 13, root.panelX + 34, root.head), root.panelX + root.panelWidth, root.widen)
        x: leftEdge
        width: rightEdge - leftEdge
        height: root.mix(pill, root.panelHeight, root.grow)
        y: root.mix(cy - pill / 2, root.panelY, root.grow)
        // Reste une pastille tant qu'elle est fine, puis rejoint le rayon du panneau sans jamais devenir un carré.
        radius: Math.min(height / 2, root.mix(pill, Theme.radius.panel, root.grow) + 10 * Math.sin(Math.PI * root.grow))
        lift: Math.max(0, (root.grow - 0.25) / 0.75)    // l'ombre n'arrive qu'une fois les surfaces séparées
        opacity: Math.min(1, root.progress * 8)
    }
    Repeater {
        model: 3
        Rectangle {
            required property int index
            // Les points voyagent dans la goutte, s'écartent avec elle, puis s'effacent quand le contenu arrive.
            readonly property real spread: root.mix(6, 8, Math.sin(Math.PI * root.head))
            width: 3; height: 3; radius: 1.5
            x: root.mix(root.from.x, (surface.leftEdge + surface.rightEdge) / 2, root.head) + (index - 1) * spread - 1.5
            y: surface.y + surface.height / 2 - 1.5
            color: Theme.color.text.primary
            opacity: 1 - Math.max(0, Math.min(1, (root.grow - 0.3) / 0.25))
        }
    }

    Item {
        id: reveal      // pendant l'ouverture, le contenu ne dépasse jamais de la surface
        x: surface.x; y: surface.y; width: surface.width; height: surface.height
        clip: root.progress < 1
        Item {
            id: content
            // Attaché au coin de la surface : l'en-tête est entier dès qu'il apparaît.
            x: 0; y: 0
            width: root.panelWidth
            height: actions.y + actions.height + Theme.space(3)
            // N'apparaît que sur une surface presque finie : aucun libellé coupé pendant la naissance ni le repli.
            opacity: Math.max(0, Math.min(1, (root.grow - 0.8) / 0.2))
            visible: opacity > 0

            AppIcon {
                id: icon
                x: Theme.layout.satellitePadding; y: Theme.space(4)
                initials: root.item.icon || ""
                tint: root.item.tint || "primary"
            }
            Column {
                x: icon.x + icon.width + Theme.control.iconTextGap
                width: parent.width - x - Theme.layout.satellitePadding
                anchors.verticalCenter: icon.verticalCenter
                Label { role: "entryTitle"; width: parent.width; text: root.item.name || "" }
                Label { role: "description"; tone: "secondary"; width: parent.width; text: root.item.description || "" }
            }
            Separator {
                id: line
                x: Theme.layout.satellitePadding; width: parent.width - 2 * x
                y: icon.y + icon.height + Theme.space(3)
            }
            Column {
                id: actions
                x: Theme.space(2); width: parent.width - 2 * x
                y: line.y + line.height + Theme.space(2)
                spacing: Theme.control.actionGap
                Repeater {
                    id: repeater
                    model: [
                        { icon: "open", text: "Ouvrir" },
                        { icon: "admin", text: "Exécuter en administrateur" },
                        { icon: "folder", text: "Ouvrir l’emplacement" },
                        { icon: "star", text: root.item.favorite ? "Retirer des favoris" : "Ajouter aux favoris" },
                        { icon: "trash", text: "Désinstaller…", danger: true }
                    ]
                    Column {
                        required property var modelData
                        required property int index
                        readonly property alias action: action
                        width: actions.width
                        // Une action sensible est séparée des autres.
                        Item { width: 1; height: modelData.danger ? Theme.space(1) : 0 }
                        Separator { visible: !!modelData.danger; x: Theme.layout.satellitePadding - Theme.space(2); width: parent.width - 2 * x }
                        Item { width: 1; height: modelData.danger ? Theme.space(1) : 0 }
                        Action {
                            id: action
                            width: parent.width
                            icon: modelData.icon
                            text: modelData.text
                            danger: !!modelData.danger
                            selected: index === root.current && root.keyboard
                            forced: root.forcedHover === modelData.text ? "hover" : ""
                            onEntered: { root.current = index; root.keyboard = false }   // la souris garde la surface légère du survol
                            onTapped: root.chosen(modelData.text)
                        }
                    }
                }
            }
        }
    }
    readonly property int count: repeater.count
    function actionAt(i) { const c = repeater.itemAt(i); return c ? c.action : null }
    // Clavier : ↑ ↓ parcourent les actions (sans boucler), Entrée exécute la sélection.
    function move(delta) { keyboard = true; current = Math.max(0, Math.min(count - 1, current < 0 ? 0 : current + delta)) }
    function activate() { const a = actionAt(current); if (a) chosen(a.text) }
}
