import QtQuick
import QtQuick.Window
import Azuria

// Scène du design system : fond, cadre, launcher, satellite, planche des états. Elle n'est pas le produit : elle sert à
// juger et à retoucher la charte avec les vrais composants (lot 1.3).
//
// Ctrl+Espace ouvre ou ferme ; Menu ou Maj+F10 : actions ; Échap : retour ; F2 fond clair ou sombre ; F3 planche des
// états ; F4 repères d'alignement ; Ctrl+Q quitte.
//
// En mode « render », la scène passe par chaque pose, enregistre une image, mesure ce qui est dessiné et rend ses
// contrôles à DesignSystem.finish, puis quitte.
Window {
    id: win
    readonly property bool rendering: DesignSystem.mode === "render"
    width: rendering ? DesignSystem.renderWidth : 1536
    height: rendering ? DesignSystem.renderHeight : 864
    color: "black"
    title: "Azuria — design system"
    flags: rendering ? (Qt.FramelessWindowHint | Qt.Tool | Qt.WindowDoesNotAcceptFocus) : Qt.Window
    Binding { target: Theme; property: "still"; value: win.rendering }
    Binding { target: Theme; property: "dpr"; value: win.Screen.devicePixelRatio }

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

    Spring { id: openSpring; target: win.isOpen ? 1 : 0; value: win.rendering ? 1 : 0; stiffness: Theme.motion.panelStiffness; instant: win.rendering }
    Spring { id: heightSpring; target: launcher.wantedHeight; value: launcher.wantedHeight; epsilon: 0.05; stiffness: Theme.motion.panelStiffness; instant: win.rendering }
    Spring { id: satSpring; target: win.satIndex >= 0 ? 1 : 0; stiffness: Theme.motion.satelliteStiffness; instant: win.rendering }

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
        onAccepted: if (!win.rendering) win.isOpen = false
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
    // Retouche : un fichier de jetons invalide garde les valeurs précédentes et s'explique ici.
    Label {
        visible: DesignSystem.error.length > 0
        x: Theme.space(6); y: Theme.space(6); width: parent.width - 2 * x
        color: Theme.color.semantic.danger
        text: DesignSystem.error
    }

    Shortcut { sequence: "Ctrl+Space"; enabled: !win.rendering; onActivated: win.toggle() }
    Shortcut { sequence: "F2"; enabled: !win.rendering; onActivated: wall.light = !wall.light }
    Shortcut { sequence: "F3"; enabled: !win.rendering; onActivated: win.gallery = !win.gallery }
    Shortcut { sequence: "F4"; enabled: !win.rendering; onActivated: win.guides = !win.guides }
    Shortcut { sequence: "Ctrl+Q"; onActivated: Qt.quit() }

    Component.onCompleted: {
        if (rendering) {
            // Un seul pixel sur l'écran, dans le coin : Qt ne dessine pas toutes les formes d'une fenêtre jamais exposée.
            x = Screen.virtualX + Screen.width - 1
            y = Screen.virtualY + Screen.height - 1
            show()
            boot.start()
        } else {
            DesignSystem.mode === "window" ? showNormal() : showFullScreen()
            launcher.searchInput.forceActiveFocus()
        }
    }

    // --- Planche : poses, images et contrôles -----------------------------------------------------------------------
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

    property var results: ({})
    Timer { id: boot; interval: 600; onTriggered: win.next(0) }     // laisse la fenêtre apparaître et se poser
    function next(i) { settle.index = i; pose(poses[i]); settle.restart() }
    Timer { id: settle; property int index: 0; interval: 120; onTriggered: win.shoot(index) }   // mise en page des vues
    Timer { interval: 90000; running: win.rendering; onTriggered: { console.error("planche : délai dépassé"); Qt.quit() } }

    function shoot(i) {
        const p = poses[i], file = DesignSystem.outDir + "/" + p.name + ".png", s = Theme.dpr
        contentItem.grabToImage(function (grab) {
            let checks
            try {
                const saved = grab.saveToFile(file)
                // Zones en pixels de l'image.
                const zones = probes().map(z => ({ name: z.name, x: z.x * s, y: z.y * s, w: Math.max(1, z.w * s), h: Math.max(1, z.h * s), color: String(z.color), min: z.min }))
                checks = [{ name: "image écrite", ok: saved, detail: p.name + ".png" }]
                    .concat(check(), saved ? JSON.parse(DesignSystem.probe(file, JSON.stringify({ width: Math.round(width * s), height: Math.round(height * s), zones: zones }))) : [])
            } catch (e) {
                checks = [{ name: "pose jouée", ok: false, detail: String(e) }]
            }
            results[p.name] = checks
            if (i + 1 < poses.length) {
                next(i + 1)
            } else {
                DesignSystem.finish(JSON.stringify(results))
                Qt.quit()
            }
        })     // taille logique : Qt applique lui-même l'échelle de l'écran, l'image est en pixels physiques
    }

    // Points à retrouver dans l'image, en DIP : `min` est la part de pixels proches de la couleur attendue.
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
        if (satIndex >= 0 && satSpring.value === 1)
            p.push({ name: "satellite", x: satellite.panelX + 4, y: satellite.panelY + 60, w: 3, h: 30, color: Theme.role.floating, min: 0.95 })
        return p
    }

    // Ce qu'une retouche ne doit jamais casser dans la mise en page. Chaque contrôle porte sur l'état affiché.
    function check() {
        const out = []
        const add = (name, ok, detail) => out.push({ name: name, ok: !!ok, detail: String(detail) })
        const near = (a, b) => Math.abs(a - b) <= 0.5
        const px = (item, x) => item.mapToItem(reveal, x, 0).x
        add("police Inter chargée", Theme.fontsReady, Theme.regular.status + " / " + Theme.medium.status)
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
        // Les noms du catalogue tiennent dans le launcher : seul un nom hors norme (planche des états) peut être coupé.
        for (let i = 0; i < launcher.list.count; ++i) {
            const r = launcher.list.itemAtIndex(i)
            if (r) add("texte entier : " + r.item.name, !r.titleItem.truncated && !r.descriptionItem.truncated, r.item.description)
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
