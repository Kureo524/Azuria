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
    property int acceptedCount: 0       // résultats lancés : contrôlé par la planche
    readonly property alias hints: hintLayer
    // Le satellite n'existe qu'avec le launcher, et pour le résultat sélectionné.
    // Une infobulle se place à son ouverture : elle se ferme avec le launcher au lieu de rester hors du panneau replié.
    onIsOpenChanged: if (!isOpen) { satIndex = -1; hintLayer.owner = null }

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

    function toggle() {
        satIndex = -1
        isOpen = !isOpen
        if (isOpen) {
            launcher.current = 0        // Entrée lance le premier résultat, pas celui de la dernière fois
            launcher.keyboardMoved = false
            launcher.searchInput.forceActiveFocus()
        }
    }
    function goBack() { if (satIndex >= 0) satIndex = -1; else isOpen = false }
    function openActions(index, from, keyboard) {
        satItem = launcher.items[index]
        satFrom = from
        satellite.current = keyboard ? 0 : -1   // au clavier, la première action est sélectionnée et visible
        satellite.keyboard = keyboard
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
        // Une autre sélection dans le launcher ferme le satellite : il ne montre jamais un autre résultat que le sélectionné.
        onCurrentChanged: if (win.satIndex >= 0 && current !== win.satIndex) win.satIndex = -1
        actionsIndex: win.satIndex >= 0 ? shownIndex : -1
        menu: win.satIndex >= 0 ? satellite : null
        property int shownIndex: -1
        onActionsRequested: (index, from, keyboard) => {
            shownIndex = index
            win.openActions(index, reveal.mapToItem(win.contentItem, from.x, from.y), keyboard)
        }
        onAccepted: { win.acceptedCount++; if (!win.rendering) win.isOpen = false }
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
    HintLayer { id: hintLayer; anchors.fill: parent; inset: win.gallery ? 0 : frame.t; allowed: win.isOpen || win.gallery }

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
        DesignSystem.loaded()
        if (rendering) {
            // Un seul pixel visible, dans le coin bas droit de l'écran le plus à droite : Qt ne dessine pas toutes les
            // formes d'une fenêtre jamais exposée, et aucun autre écran ne se trouve à droite pour montrer la planche.
            const screens = Qt.application.screens
            let corner = screens[0]
            for (const sc of screens)
                if (sc.virtualX + sc.width > corner.virtualX + corner.width) corner = sc
            x = corner.virtualX + corner.width - 1
            y = corner.virtualY + corner.height - 1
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
        { name: "4b-satellite-clavier", sat: 2, keyboard: true },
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
        openSpring.value = p.open !== undefined ? p.open : 1
        if (p.sat !== undefined) {
            launcher.current = p.sat
            launcher.list.forceLayout()
            launcher.askActions(p.sat, !!p.keyboard)
        }
        satSpring.value = p.progress !== undefined ? p.progress : (p.sat !== undefined ? 1 : 0)
    }

    property var results: ({})
    Timer { id: boot; interval: 600; onTriggered: { win.results["0-comportement"] = win.behaviour(); win.next(0) } }     // laisse la fenêtre apparaître et se poser
    function next(i) { settle.index = i; pose(poses[i]); settle.restart() }
    Timer { id: settle; property int index: 0; interval: 120; onTriggered: win.shoot(index) }   // mise en page des vues
    Timer { interval: 90000; running: win.rendering; onTriggered: { console.error("planche : délai dépassé"); Qt.quit() } }

    function shoot(i) {
        const p = poses[i], file = DesignSystem.outDir + "/" + p.name + ".png", s = Theme.dpr
        const started = contentItem.grabToImage(function (grab) {
            let checks
            try {
                const saved = grab.saveToFile(file)
                // Zones en pixels de l'image.
                const zones = probes().map(z => ({ name: z.name, x: z.x * s, y: z.y * s, w: Math.max(1, z.w * s), h: Math.max(1, z.h * s), color: String(z.color), min: z.min }))
                checks = [{ name: "image écrite", ok: saved, detail: p.name + ".png" }]
                    .concat(reached(p), check(), saved ? JSON.parse(DesignSystem.probe(file, JSON.stringify({ width: Math.round(width * s), height: Math.round(height * s), zones: zones }))) : [])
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
        if (!started) {     // pas de capture possible : échec immédiat, pas d'attente du minuteur de garde
            results[p.name] = [{ name: "capture lancée", ok: false, detail: "grabToImage a refusé" }]
            if (i + 1 < poses.length) next(i + 1)
            else { DesignSystem.finish(JSON.stringify(results)); Qt.quit() }
        }
    }


    // Comportement au clavier et à la souris, joué sur la scène elle-même avant les poses (revue design du 22 décembre
    // 2026 : satellite inutilisable au clavier, satellite resté seul, clic sur ••• qui lançait aussi le résultat).
    function behaviour() {
        const out = []
        const add = (name, ok, detail) => out.push({ name: name, ok: !!ok, detail: String(detail) })
        pose({})
        launcher.current = 2
        launcher.askActions(2, true)
        add("menu au clavier : première action sélectionnée", satIndex === 2 && satellite.current === 0, satIndex + " / " + satellite.current)
        launcher.search.moved(1)
        add("↓ parcourt le menu, pas le launcher", satellite.current === 1 && launcher.current === 2, satellite.current + " / " + launcher.current)
        const before = acceptedCount
        launcher.search.accepted()
        add("Entrée exécute l'action et ferme le menu", satIndex === -1 && acceptedCount === before && isOpen, satIndex + " / " + (acceptedCount - before))
        launcher.askActions(2, true)
        launcher.current = 3
        add("une autre sélection ferme le menu", satIndex === -1, satIndex)
        launcher.askActions(1, false)
        add("menu à la souris : aucune action imposée", satIndex === 1 && satellite.current === -1, satellite.current)
        satellite.actionAt(2).entered()
        add("survol souris du menu : surface légère, sans filet", satellite.current === 2 && !satellite.actionAt(2).chosen, satellite.current)
        launcher.search.moved(1)
        add("puis ↓ : sélection clavier avec filet", satellite.current === 3 && satellite.actionAt(3).chosen, satellite.current)
        isOpen = false
        add("le menu ne survit pas au launcher", satIndex === -1, satIndex)
        isOpen = true
        launcher.list.forceLayout()
        const e = launcher.list.itemAtIndex(0), clicks = acceptedCount
        e.click(e.dots.mapToItem(e, e.dots.width / 2, e.dots.height / 2))
        add("clic sur ••• : le menu, sans lancer le résultat", satIndex === 0 && acceptedCount === clicks, satIndex + " / " + (acceptedCount - clicks))
        satIndex = -1
        e.click(Qt.point(Theme.space(4), e.height / 2))
        add("clic sur la ligne : le résultat seul", satIndex === -1 && acceptedCount === clicks + 1, acceptedCount - clicks)
        launcher.current = 3
        isOpen = false
        toggle()
        add("réouverture sur le premier résultat", isOpen && launcher.current === 0, launcher.current)

        // Infobulles : jamais sur des points partis former le satellite, jamais après la fermeture du launcher, et sur la
        // sélection seulement après un geste au clavier.
        launcher.list.forceLayout()
        const f = launcher.list.itemAtIndex(0)
        add("pas d'infobulle de sélection sans geste", !launcher.keyboardMoved && !f.hintOnSelection, launcher.keyboardMoved)
        f.dots.forcedHover = true
        add("infobulle « Actions » au survol des points", hintLayer.shown && hintLayer.text === "Actions", hintLayer.text)
        launcher.askActions(0, false)
        add("pas d'infobulle sur des points partis", !hintLayer.shown, hintLayer.text)
        satIndex = -1
        add("infobulle revenue quand le menu se ferme", hintLayer.shown, hintLayer.text)
        isOpen = false
        add("aucune infobulle après la fermeture du launcher", !hintLayer.shown, hintLayer.text)
        f.dots.forcedHover = false
        toggle()
        launcher.search.moved(1)
        add("un geste au clavier autorise l'infobulle de sélection", launcher.keyboardMoved && launcher.list.itemAtIndex(1).hintOnSelection, launcher.keyboardMoved)
        return out
    }


    // La pose a-t-elle atteint l'état demandé ? Sans condition : une pose ratée (satellite qui ne s'ouvre pas, requête
    // ignorée) échoue ici, au lieu de rendre une image fausse dont les contrôles conditionnels se taisent.
    function reached(p) {
        const out = []
        const add = (name, ok, detail) => out.push({ name: "état atteint : " + name, ok: !!ok, detail: String(detail) })
        add("recherche", launcher.query === (p.query || ""), "« " + launcher.query + " »")
        add("planche des états", gallery === !!p.gallery, gallery)
        add("ouverture du launcher", openSpring.value === (p.open !== undefined ? p.open : 1), openSpring.value)
        if (p.sat !== undefined) {
            add("satellite du résultat " + p.sat, satIndex === p.sat, satIndex)
            add("ouverture du satellite", satSpring.value === (p.progress !== undefined ? p.progress : 1), satSpring.value)
        } else {
            add("aucun satellite", satIndex === -1 && satSpring.value === 0, satIndex + " / " + satSpring.value)
        }
        add("fond " + (p.light ? "clair" : "sombre"), wall.light === !!p.light, wall.light)
        return out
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
            // Le filet de sélection tel qu'il est dessiné, pas seulement le jeton : bord gauche de la ligne sélectionnée.
            const e = launcher.list.itemAtIndex(launcher.current)
            if (e && e.chosen) {
                const at = e.mapToItem(win.contentItem, 0, e.height / 2)
                p.push({ name: "filet de sélection", x: at.x, y: at.y - 8, w: 1 / Theme.dpr, h: 16, color: Theme.color.state.focusRing, min: 0.5 })
            }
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
        if (gallery) {
            const b = hintLayer.bubble
            add("infobulle : nom long en entier", hintLayer.shown && hintLayer.text.startsWith("NetworkManager.SynchronizationContext.Tests.Integration.cs"), hintLayer.text)
            add("infobulle dans l'écran", b.x >= 0 && b.y >= 0 && b.x + b.width <= win.width && b.y + b.height <= win.height, [b.x, b.y, b.width, b.height])
        }
        if (gallery || openSpring.value < 1) return out

        const e = launcher.list.itemAtIndex(launcher.current)
        if (launcher.items.length > 0) add("résultat courant affiché", !!e, launcher.current)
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
        for (let i = 0; i < launcher.rows; ++i) {        // les lignes visibles existent toutes
            const r = launcher.list.itemAtIndex(i)
            if (launcher.items.length > 0) add("ligne " + (i + 1) + " affichée", !!r, i)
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
            if (satIndex === 2) add("action sélectionnée au clavier et visible", s.current === 0 && s.actionAt(0).chosen, s.current)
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
