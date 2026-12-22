import QtQuick

// Contenu du launcher. Sa forme est dessinée par FrameShape ; ce composant ne connaît que sa grille.
Item {
    id: root
    property var items: []
    property int current: 0
    property int actionsIndex: -1
    property alias query: search.text
    property alias searchInput: search.input
    property string forcedHover: ""     // planche : nom de l'élément survolé
    property var menu: null             // satellite ouvert : le clavier le pilote tant qu'il est là
    property bool keyboardMoved: false  // la sélection a bougé au clavier : son infobulle peut s'afficher
    readonly property alias list: list
    readonly property alias search: search
    readonly property alias heading: heading
    readonly property string title: query.startsWith(">") ? "Commandes" : query ? "Résultats" : "Favoris"
    readonly property int rows: Math.max(1, Math.min(Theme.layout.visibleRows, items.length))
    readonly property real listHeight: rows * Theme.control.entryHeight + (rows - 1) * Theme.control.entryGap
    readonly property real wantedHeight: search.y + search.height + Theme.space(1)
    signal actionsRequested(int index, point from, bool keyboard)
    onQueryChanged: keyboardMoved = false
    signal accepted(var item)
    signal escaped()

    function askActions(index, keyboard) {
        const e = list.itemAtIndex(index)
        if (e) actionsRequested(index, e.dots.mapToItem(root.parent, e.dots.width / 2, e.dots.height / 2), keyboard)
    }

    Label {
        id: heading
        x: Theme.edge; y: Theme.space(3)
        role: "heading"; tone: "secondary"
        text: root.title
    }
    ListView {
        id: list
        x: Theme.layout.panelInset
        y: heading.y + heading.height + Theme.space(2)
        width: root.width - 2 * x
        height: root.listHeight
        spacing: Theme.control.entryGap
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        cacheBuffer: 0
        highlightFollowsCurrentItem: false
        currentIndex: root.current
        onCurrentIndexChanged: positionViewAtIndex(currentIndex, ListView.Contain)
        model: root.items
        Accessible.role: Accessible.List
        Accessible.name: root.title
        delegate: Entry {
            required property int index
            required property var modelData
            width: ListView.view.width
            item: modelData
            selected: index === root.current
            actionsOut: index === root.actionsIndex
            forced: root.forcedHover === modelData.name ? "hover" : ""
            hintOnSelection: root.keyboardMoved
            onTapped: { root.current = index; root.accepted(modelData) }
            onActionsRequested: { root.current = index; root.askActions(index, false) }
        }
    }
    // État vide : un bloc d'une ou deux lignes, centré dans la hauteur d'une ligne de résultat, sur la grille de 4.
    readonly property bool suggestCommands: items.length === 0 && !query.startsWith(">")
    Label {
        id: empty
        visible: root.items.length === 0
        x: Theme.edge
        y: Theme.snap(list.y + (list.height - height - (root.suggestCommands ? suggestion.height : 0)) / 2)
        tone: "secondary"
        text: "Aucun résultat pour « " + root.query + " »"
        width: root.width - 2 * x
    }
    Label {
        id: suggestion
        visible: root.suggestCommands
        x: Theme.edge
        y: empty.y + empty.height
        role: "description"; tone: "secondary"
        text: "Tapez > pour les commandes"
        width: root.width - 2 * x
    }
    Separator {
        id: line
        x: Theme.edge; width: root.width - 2 * x
        y: Theme.snap(list.y + list.height + Theme.space(2))     // filet calé sur les pixels à toutes les échelles
    }
    SearchField {
        id: search
        width: root.width
        y: line.y + line.height
        onMoved: (d) => {
            if (root.menu) { root.menu.move(d); return }
            root.keyboardMoved = true
            root.current = Math.max(0, Math.min(root.items.length - 1, root.current + d))
        }
        onAccepted: root.menu ? root.menu.activate() : root.items[root.current] && root.accepted(root.items[root.current])
        onEscaped: root.escaped()
        onActionsRequested: if (!root.menu) root.askActions(root.current, true)
    }
}
