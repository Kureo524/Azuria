import QtQuick

// Les tiroirs d'un écran : un par bord (docs/da.md §8). Vides pour l'instant : chacun sera rempli par sa phase.
// Seul le tableau de bord s'ouvre au survol ; les autres par `azuria shell toggle <nom>` (raccourcis en phase 5).
QtObject {
    id: root
    required property var modelData

    property Drawer dashboard: Drawer {
        targetScreen: root.modelData
        name: "dashboard"
        edge: "top"
        length: 620
        depth: 260
        hoverOpen: true       // docs/da.md §8 : survol du bord haut
        Placeholder { icon: "dashboard"; title: "Tableau de bord"; phase: "Rempli en phase 6." }
    }
    property Drawer launcher: Drawer {
        targetScreen: root.modelData
        name: "launcher"
        edge: "bottom"
        length: 560
        depth: 300
        Placeholder { icon: "search"; title: "Lanceur"; phase: "Rempli en phase 5." }
    }
    property Drawer sidebar: Drawer {
        targetScreen: root.modelData
        name: "sidebar"
        edge: "right"
        length: 520
        depth: 340
        Placeholder { icon: "notifications"; title: "Barre latérale"; phase: "Remplie en phase 7." }
    }
    property Drawer bar: Drawer {
        targetScreen: root.modelData
        name: "bar"
        edge: "left"
        length: 420
        depth: 260
        Placeholder { icon: "apps"; title: "Barre"; phase: "Devient la barre verticale permanente en phase 4." }
    }
}
