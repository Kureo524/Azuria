import QtQuick

// La scène : fond, cadre, launcher, satellite. Ctrl+Espace ouvre ou ferme ; Menu ou Maj+F10 : actions ; Échap : retour ;
// F2 fond clair ou sombre ; F3 planche des états ; F4 repères d'alignement ; Ctrl+Q quitte.
Window {
    id: win
    width: 1536; height: 864
    color: "black"
    title: "Azuria DS-01"
    Binding { target: Theme; property: "still"; value: win.still }
    Binding { target: Theme; property: "dpr"; value: win.Screen.devicePixelRatio }

    property bool still: false          // captures : pas d'animation
    property bool isOpen: true
    property bool guides: false
    property bool gallery: false
    property int satIndex: -1
    property var satItem: ({})
    property point satFrom: Qt.point(0, 0)

    readonly property var catalog: [
        { name: "Rider", description: "Environnement de développement", icon: "RD", tint: "iris", favorite: true },
        { name: "Firefox", description: "Navigateur web", icon: "FF", tint: "silver", favorite: true },
        { name: "Azuria", description: "Dossier de projet", icon: "AZ", tint: "primary", favorite: true },
        { name: "PowerShell", description: "Terminal système", icon: "PS", tint: "mist", favorite: true },
        { name: "Neverness to Everness", description: "Lancer via Steam", icon: "ST", tint: "primary" },
        { name: "NetworkManager.cs", description: "Script C#", icon: "VS", tint: "iris" },
        { name: "NetworkManager.uasset", description: "Asset Unreal", icon: "UE", tint: "silver" },
        { name: "Netflix", description: "Application Windows", icon: "NF", tint: "silver" },
        { name: "OneNote", description: "Application de notes", icon: "ON", tint: "iris" },
        { name: "Réseau et Internet", description: "Paramètres Windows", icon: "PW", tint: "primary" },
        { name: "Blender", description: "Modélisation 3D", icon: "BL", tint: "silver" },
        { name: "Unity Hub", description: "Moteur de jeu", icon: "UN", tint: "silver" },
        { name: "Documents", description: "Dossier", icon: "DO", tint: "mist" }
    ]
    readonly property var commands: [
        { name: "Fond d’écran", description: ">wallpaper", icon: "FE", tint: "mist" },
        { name: "Écrans", description: ">display", icon: "EC", tint: "primary" },
        { name: "Presse-papiers", description: ">clipboard", icon: "PP", tint: "silver" }
    ]
    function fold(s) { return s.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase() }
    function find(query) {
        const q = fold(query.trim())
        if (q.startsWith(">"))
            return commands.filter(c => (fold(c.name) + c.description).includes(q.slice(1).trim()))
        if (!q)
            return catalog.filter(e => e.favorite)
        const at = catalog.map(e => ({ e: e, i: fold(e.name).indexOf(q) }))
        return at.filter(m => m.i === 0).concat(at.filter(m => m.i > 0)).map(m => m.e)
    }

    function toggle() { satIndex = -1; isOpen = !isOpen; if (isOpen) launcher.searchInput.forceActiveFocus() }
    function goBack() { if (satIndex >= 0) satIndex = -1; else isOpen = false }
    function openActions(index, from) {
        satItem = launcher.items[index]
        satFrom = from
        satellite.current = -1
        satIndex = index
    }

    Spring { id: openSpring; target: win.isOpen ? 1 : 0; value: win.still ? 1 : 0; stiffness: Theme.motion.panelStiffness; instant: win.still }
    Spring { id: heightSpring; target: launcher.wantedHeight; value: launcher.wantedHeight; epsilon: 0.05; stiffness: Theme.motion.panelStiffness; instant: win.still }
    Spring { id: satSpring; target: win.satIndex >= 0 ? 1 : 0; stiffness: Theme.motion.satelliteStiffness; instant: win.still }

    Wallpaper { id: wall; anchors.fill: parent }
    MouseArea { anchors.fill: parent; onPressed: win.satIndex >= 0 ? win.satIndex = -1 : win.isOpen = false }
    FrameShape {
        id: frame
        anchors.fill: parent
        panelHeight: heightSpring.value * openSpring.value
        resting: !heightSpring.moving && !openSpring.moving
    }
    Item {
        id: reveal      // le contenu se découvre à mesure que le panneau sort du cadre
        x: frame.panelLeft; width: frame.panelWidth
        y: frame.panelTop; height: frame.h
        clip: openSpring.moving || heightSpring.moving
        visible: openSpring.value > 0.02
        MouseArea { anchors.fill: parent }
    }
    Launcher {
        id: launcher
        parent: reveal
        width: reveal.width
        height: wantedHeight
        y: 0
        opacity: Math.min(1, openSpring.value * 1.4)
        items: win.find(query)
        onQueryChanged: { current = 0; win.satIndex = -1 }
        actionsIndex: satSpring.value > 0.001 ? shownIndex : -1
        property int shownIndex: -1
        onActionsRequested: (index, from) => {
            shownIndex = index
            win.openActions(index, reveal.mapToItem(win.contentItem, from.x, from.y))
        }
        onAccepted: if (!win.still) win.isOpen = false
        onEscaped: win.goBack()
    }
    Satellite {
        id: satellite
        anchors.fill: parent
        progress: satSpring.value
        item: win.satItem
        from: win.satFrom
        panelX: Theme.snap(frame.panelRight + Theme.layout.satelliteGap)
        // Centré un peu sous le résultat, il flotte : jamais posé sur le bord bas, jamais hors de l'écran.
        readonly property real margin: frame.t + Theme.layout.satelliteMargin
        panelY: Theme.snap(Math.max(margin, Math.min(win.height - margin - panelHeight, win.satFrom.y + Theme.space(4) - panelHeight / 2)))
        onChosen: win.satIndex = -1
    }
    Gallery { anchors.fill: parent; visible: win.gallery }

    // Repères : les axes du design system, pour juger les alignements à l'œil.
    Repeater {
        model: win.guides ? [Theme.edge, Theme.iconAxis, Theme.textEdge, frame.panelWidth - Theme.edge] : []
        Rectangle { required property var modelData; x: frame.panelLeft + modelData - 0.5; y: frame.panelTop; width: 1; height: frame.h; color: "#FF4081" }
    }
    Label {
        visible: TokenStore.error.length > 0
        x: Theme.space(6); y: Theme.space(6); width: parent.width - 2 * x
        color: Theme.color.semantic.danger
        text: TokenStore.error
    }

    Shortcut { sequence: "Ctrl+Space"; onActivated: win.toggle() }
    Shortcut { sequence: "F2"; onActivated: wall.light = !wall.light }
    Shortcut { sequence: "F3"; onActivated: win.gallery = !win.gallery }
    Shortcut { sequence: "F4"; onActivated: win.guides = !win.guides }
    Shortcut { sequence: "Ctrl+Q"; onActivated: Qt.quit() }
    Component.onCompleted: launcher.searchInput.forceActiveFocus()

    // --- Captures et contrôles automatiques ----------------------------------------------------------------------------
    readonly property var poses: [
        { name: "1-favoris" },
        { name: "2-recherche", query: "ne", current: 1, hover: "NetworkManager.uasset" },
        { name: "3-commandes", query: ">" },
        { name: "4-satellite", sat: 0, hoverAction: "Ouvrir l’emplacement" },
        { name: "5-satellite-clair", sat: 0, light: true },
        { name: "6a-naissance", sat: 1, progress: 0.2 },
        { name: "6b-naissance", sat: 1, progress: 0.4 },
        { name: "6c-naissance", sat: 1, progress: 0.6 },
        { name: "6d-naissance", sat: 1, progress: 0.8 },
        { name: "7-aucun-resultat", query: "zzz" },
        { name: "8-emergence", open: 0.35 },
        { name: "9-etats", gallery: true }
    ]
    function pose(p) {
        satIndex = -1
        launcher.query = p.query || ""
        launcher.current = p.current || 0
        launcher.forcedHover = p.hover || ""
        satellite.forcedHover = p.hoverAction || ""
        wall.light = !!p.light
        gallery = !!p.gallery
        openSpring.value = p.open || 1
        if (p.sat !== undefined) {
            launcher.current = p.sat
            launcher.list.forceLayout()
            launcher.askActions(p.sat)
        }
        satSpring.value = p.progress || (p.sat !== undefined ? 1 : 0)
    }
    // Points à retrouver dans l'image : `min` est la part de pixels proches de la couleur attendue.
    function probes() {
        if (gallery) return []
        const f = frame, p = [
            { name: "cadre en haut", x: win.width / 2, y: 0, w: 40, h: f.t - 2 / Theme.dpr, color: Theme.role.frame, min: 0.95 },
            { name: "cadre à gauche", x: 0, y: win.height / 2, w: f.t - 2 / Theme.dpr, h: 40, color: Theme.role.frame, min: 0.95 },
            { name: "jonction cadre et panneau, sans couture", x: f.panelLeft + 2, y: f.panelFloor - 4, w: 16, h: 8, color: Theme.role.frame, min: 0.98 },
            { name: "congé gauche rempli", x: f.panelLeft - f.f * 0.12, y: f.panelFloor - f.f * 0.12, w: 1, h: 1, color: Theme.role.frame, min: 0.9 }
        ]
        if (openSpring.value === 1) {
            p.push({ name: "panneau", x: f.panelLeft + 4, y: f.panelTop + f.h / 2, w: 6, h: 20, color: Theme.role.panel, min: 0.98 })
            const l = launcher.search.loupe, o = l.mapToItem(win.contentItem, 0, 0)
            p.push({ name: "loupe dessinée", x: o.x, y: o.y, w: l.width, h: l.height, color: l.color, min: 0.03 })
        }
        if (satIndex >= 0 && satSpring.value === 1) {
            p.push({ name: "satellite", x: satellite.panelX + 4, y: satellite.panelY + 60, w: 3, h: 30, color: Theme.role.floating, min: 0.95 })
            p.push({ name: "fond visible entre launcher et satellite", x: f.panelRight + 3, y: satellite.panelY + 20, w: 4, h: 40, color: Theme.role.panel, min: 0 })
        }
        return p
    }
    // Ce qu'une retouche ne doit jamais casser. Chaque contrôle porte sur l'état affiché.
    function check() {
        const out = []
        const add = (name, ok, detail) => out.push({ name: name, ok: !!ok, detail: String(detail) })
        const near = (a, b) => Math.abs(a - b) <= 0.5
        const px = (item, x) => item.mapToItem(reveal, x, 0).x
        const C = Theme.color
        for (const [name, a, b, min] of [
            ["texte principal / panneau", C.text.primary, Theme.role.panel, 4.5],
            ["texte secondaire / panneau", C.text.secondary, Theme.role.panel, 4.5],
            ["texte secondaire / sélection", C.text.secondaryOnSelected, C.state.selected, 4.5],
            ["texte secondaire / survol", C.text.secondary, C.state.hover, 4.5],
            ["texte secondaire / satellite", C.text.secondary, Theme.role.floating, 4.5],
            ["action sensible / sélection", C.semantic.dangerOnSelected, C.state.selected, 4.5],
            ["texte secondaire / source du satellite", C.text.secondary, C.state.source, 4.5],
            ["action sensible / satellite", C.semantic.danger, Theme.role.floating, 4.5],
            ["filet de sélection / panneau", C.state.focus, Theme.role.panel, 3]
        ]) { const r = Theme.contrast(a, b); add("contraste " + name, r >= min, r.toFixed(2) + " ≥ " + min) }
        add("zones cliquables ≥ " + Theme.control.minHit, Math.min(Theme.control.entryHeight, Theme.control.actionHeight, Theme.control.searchHeight) >= Theme.control.minHit, "")
        // Règles chiffrées de la charte (DESIGN_SYSTEM.md) : une retouche qui en sort doit être un choix, pas un oubli.
        const grid = { "control.entryHeight": 0, "control.entryIcon": 0, "control.iconTextGap": 0, "control.entryGap": 0, "control.actionHeight": 0, "control.searchHeight": 0,
                       "layout.satelliteGap": 0, "layout.satelliteWidth": 0, "layout.launcherWidth": 0, "layout.panelInset": 0, "layout.slotInset": 0 }
        for (const key in grid) { const [g, k] = key.split("."); grid[key] = Theme[g][k] }
        const off = Object.keys(grid).filter(k => grid[k] % 4 !== 0)
        add("grille de 4 DIP", off.length === 0, off.map(k => k + " = " + grid[k]).join(", "))
        add("4 DIP au plus entre résultats", Theme.control.entryGap <= 4, Theme.control.entryGap)
        add("icône de résultat de 28 à 32 DIP", Theme.control.entryIcon >= 28 && Theme.control.entryIcon <= 32, Theme.control.entryIcon)
        if (gallery || openSpring.value < 1) return out

        const e = launcher.list.itemAtIndex(launcher.current)
        if (e) {
            const axis = px(e.iconItem, e.iconItem.width / 2), text = px(e.titleItem, 0)
            const loupe = px(launcher.search.loupe, launcher.search.loupe.width / 2), input = px(launcher.searchInput, 0)
            add("loupe et icônes sur le même axe", near(axis, loupe), axis + " / " + loupe)
            add("recherche et noms sur le même bord", near(text, input), text + " / " + input)
            add("titre et icônes sur le même bord", near(px(launcher.heading, 0), px(e.iconItem, 0)), px(launcher.heading, 0) + " / " + px(e.iconItem, 0))
            const last = px(e.dots, (e.dots.width + e.dots.drawnWidth) / 2)
            add("trois points alignés sur le bord droit", near(last, frame.panelWidth - Theme.edge), last)
        }
        add("panneau dans l'écran", frame.panelTop >= frame.t + Theme.space(4), frame.panelTop)
        add("pas de bande vide ni de coupe", near(frame.h, launcher.wantedHeight), frame.h + " / " + launcher.wantedHeight)
        add("le panneau garde ses coins", launcher.wantedHeight >= (Theme.radius.fillet + Theme.radius.panel) * frame.ext, "")
        add("congé et coin du panneau dans l'écran", frame.panelLeft - frame.f >= frame.t + frame.c, frame.panelLeft - frame.f)
        if (satIndex >= 0 && satSpring.value === 1) {
            const s = satellite
            add("satellite dans l'écran", s.panelX + s.panelWidth <= win.width - frame.t - Theme.space(2) && s.panelY >= frame.t && s.panelY + s.panelHeight <= win.height - frame.t - Theme.layout.satelliteMargin + 0.5, [s.panelX, s.panelY, s.panelWidth, s.panelHeight])
            add("satellite séparé du launcher", s.panelX - frame.panelRight >= Theme.space(3), s.panelX - frame.panelRight)
            add("contenu du satellite dans sa surface", near(s.content.height, s.panelHeight) && s.content.x === 0 && s.content.y === 0, "")
            for (let i = 0; i < s.count; ++i) {
                const a = s.actionAt(i)
                add("libellé entier : " + a.text, !a.labelItem.truncated, "")
            }
            // Le congé du launcher ne doit pas passer sous le satellite.
            const clearAt = win.height - frame.t - frame.f
            add("satellite au-dessus du congé ou à côté", s.panelY + s.panelHeight <= clearAt || s.panelX >= frame.panelRight + frame.f * 0.35, s.panelY + s.panelHeight + " / " + clearAt)
        }
        return out
    }
}
