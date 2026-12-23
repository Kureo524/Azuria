import QtQuick
import Azuria

// Autotest du pont : critères E1 à E5 de S1-c (prototypes/v3-s1c-hybride/CRITERES.md), rejoués sur le code de
// production, dans un vrai moteur QML. Chaque étape reçoit `next` et l'appelle une fois finie ; les contrôles partent
// vers Rust par `probe.finish`. Fenêtre d'un pixel dans le coin de l'écran le plus à droite : rien ne se montre à
// l'utilisateur, mais Qt dessine vraiment (l'animation et la frappe en ont besoin).
Window {
    id: win
    width: 320; height: 120
    flags: Qt.FramelessWindowHint | Qt.Tool | Qt.WindowDoesNotAcceptFocus | Qt.WindowTransparentForInput
    title: "Azuria, autotest du pont"
    color: "transparent"

    property var checks: []
    property int failures: 0
    property var lots_: []
    function check(id, name, ok, detail) {
        checks.push({ id: id, name: name, ok: !!ok, detail: detail === undefined ? null : detail })
        if (!ok) ++failures
    }
    function state() { return JSON.parse(probe.state()) }
    function after(ms, f) { const t = timer.createObject(win, { interval: ms }); t.triggered.connect(() => { t.destroy(); f() }); t.start() }
    function waitFor(cond, timeoutMs, done) {
        const start = Date.now()
        const poll = () => cond() ? done(true) : Date.now() - start > timeoutMs ? done(false) : after(5, poll)
        poll()
    }

    Component { id: timer; Timer {} }
    Component { id: modelMaker; LauncherModel {} }
    BridgeProbe { id: probe }

    LauncherModel {
        id: model
        onPublished: (generation) => { win.published.push(generation); if (generation !== win.lastAsked) ++win.stale; if (model.busy || model.query !== win.lastAskedQuery) ++win.early }
        onQueryChanged: { ++win.queryNotifications; if (win.lastQuery !== null && model.query !== win.lastQuery) ++win.staleApplied }
        onRowsInserted: ++win.inserts
        onRowsRemoved: ++win.removes
        onModelReset: ++win.resets
        onDataChanged: ++win.dataChanges
    }
    property var published: []
    property int lastAsked: 0
    property string lastAskedQuery: ""
    property int stale: 0
    property int early: 0              // publications annoncées avant que l'état soit complet
    property var lastQuery: null       // pendant les essais asynchrones : seule requête qui a le droit de s'afficher
    property int staleApplied: 0
    property int queryNotifications: 0
    property int inserts: 0
    property int removes: 0
    property int resets: 0
    property int dataChanges: 0
    function ask(query, ms) {
        if (lastQuery !== null) lastQuery = query
        probe.setTaskDelay(ms)
        lastAskedQuery = query
        lastAsked = model.search(query)
        probe.setTaskDelay(0)
    }

    // Ce que l'utilisateur verrait : tout passe par des liaisons.
    Text { id: countLabel; text: model.count + " résultats" }
    Text { id: errorLabel; y: 20; text: model.errorText }
    TextInput { id: field; y: 40; width: 200 }
    TextInput { id: typing; y: 60; width: 200 }   // un autre champ : la frappe n'annule pas la recherche en cours
    Text { id: echo; x: 210; y: 60; text: typing.text }
    Binding { target: model; property: "query"; value: field.text; when: field.activeFocus || field.text.length > 0 }
    Repeater {
        id: rows; model: model
        Item { required property string name; required property string description; required property string icon; required property string kind; required property bool favorite }
    }
    Rectangle {
        id: mover; y: 80; width: 10; height: 10; color: "steelblue"
        NumberAnimation on x { id: motion; running: false; from: 0; to: 300; duration: 900 }
    }
    FrameAnimation {
        id: frames
        property real worst: 0
        property int count: 0
        running: false
        onTriggered: { if (count++ > 2) worst = Math.max(worst, frameTime * 1000) }
    }

    // Filtre de référence, réécrit en JavaScript : il ne partage aucun code avec le cœur Rust.
    property var entries: []
    property var favorites: []
    function fold(s) { return s.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase() }
    function expected(query) {
        const q = fold(query.trim())
        if (!q) return favorites.slice()
        const at = entries.map(e => ({ name: e.name, i: fold(e.name).indexOf(q) }))
        return at.filter(e => e.i === 0).concat(at.filter(e => e.i > 0)).map(e => e.name)
    }
    // Toutes les valeurs de toutes les lignes, comparées au fichier d'origine.
    function rolesWrong(query) {
        let wrong = 0
        expected(query).forEach((name, i) => {
            const e = entries.find(x => x.name === name), r = rows.itemAt(i)
            if (!r || r.description !== (e.description || "") || r.icon !== (e.icon || "") || r.kind !== (e.kind || "") || r.favorite !== favorites.includes(name)) ++wrong
        })
        return wrong
    }
    function shown() { const r = []; for (let i = 0; i < rows.count; ++i) r.push(rows.itemAt(i).name); return r }
    function same(a, b) { return JSON.stringify(a) === JSON.stringify(b) }

    readonly property var steps: [
        function e1(next) {
            check("E1", "état initial lu depuis Rust", countLabel.text === favorites.length + " résultats" && same(shown(), expected("")), countLabel.text)
            check("E1", "aucune erreur au démarrage", model.errorText === "", model.errorText)
            const n = queryNotifications
            field.text = "ne"   // QML → Rust par une liaison
            check("E1", "QML → Rust → QML : la liaison suit", countLabel.text === expected("ne").length + " résultats" && same(shown(), expected("ne")), countLabel.text)
            check("E1", "une seule notification par changement", queryNotifications === n + 1, queryNotifications - n)
            check("E1", "pas de boucle : réécrire la même valeur ne notifie pas", (model.query = "ne", queryNotifications === n + 1))
            field.text = ""
            model.query = ""
            const before = published.length
            ask("rea", 30)      // Rust → QML : le changement naît dans un fil Rust
            waitFor(() => published.length > before, 2000, (ok) => {
                check("E1", "Rust → QML sans interrogation", ok && model.query === "rea" && same(shown(), expected("rea")), model.query)
                next()
            })
        },
        function e2(next) {
            probe.watch(model)
            const queries = ["", "n", "ne", "net", "netw", "r", "RE", "ré", "rea", "zzz", "a", "é", "E", ".cs", "o", "manager", "  ", "network", "zzz", "x", ""]
            let wrong = 0, lostSelection = 0
            const resetsBefore = resets, insertsBefore = inserts, removesBefore = removes
            for (const a of queries) for (const b of queries) {
                model.query = a
                const from = expected(a), want_ = expected(b)
                // Une ligne différente à chaque transition ; si l'élément est encore là, la sélection doit le suivre.
                const row = from.length ? (queries.indexOf(b) * 3) % from.length : -1
                model.select(row)
                model.query = b
                if (!same(shown(), want_) || model.count !== want_.length || rolesWrong(b)) ++wrong
                // Sinon, elle reste à la même hauteur.
                const at = row < 0 ? (want_.length ? 0 : -1) : want_.includes(from[row]) ? want_.indexOf(from[row]) : Math.min(row, want_.length - 1)
                if (a !== b && model.selectedRow !== at) ++lostSelection
                const g = model.get(0), want = expected(b)
                if (want.length ? g.name !== want[0] : g.name !== undefined) ++wrong
            }
            check("E2", "441 transitions : contenu, ordre et rôles exacts", wrong === 0, wrong + " écart(s)")
            check("E2", "441 transitions : la sélection suit l'élément, ou garde sa hauteur s'il disparaît", lostSelection === 0, lostSelection + " perte(s)")
            model.query = ""; model.select(2); model.query = "r"
            check("E2", "élément déplacé : il reste sélectionné", model.get(model.selectedRow).name === favorites[2], model.get(model.selectedRow).name)
            check("E2", "modifications ciblées, aucune remise à zéro", resets === resetsBefore && inserts > insertsBefore && removes > removesBefore, { inserts: inserts - insertsBefore, removes: removes - removesBefore, resets: resets - resetsBefore })
            model.query = "ne"
            model.select(2)
            const kept = model.get(2).name
            model.query = "net"
            check("E2", "la sélection suit l'élément", model.get(model.selectedRow).name === kept, kept)
            model.query = "zzz"
            check("E2", "résultat vide : aucune sélection", model.selectedRow === -1 && model.count === 0)
            model.query = ""
            model.select(3)
            model.toggleFavorite(3)   // l'élément sélectionné sort de la liste
            check("E2", "suppression de la ligne sélectionnée", model.count === 3 && model.selectedRow === 2 && same(shown(), favorites.slice(0, 3)), model.selectedRow)
            model.query = fold(favorites[3])
            const changes = dataChanges
            model.toggleFavorite(0)
            check("E2", "modification ciblée d'un rôle (dataChanged)", dataChanges === changes + 1 && rows.itemAt(0).favorite === true)
            model.query = ""
            check("E2", "élément remis en fin de favoris", same(shown(), favorites))
            next()
        },
        function e3order(next) {
            const before = state(), first = published.length
            lastQuery = ""
            const words = ["n", "ne", "r", "re", "a", "o", "zzz", "net"]
            for (let i = 0; i < 100; ++i) ask(words[i % 8], (100 - i) % 13)   // les dernières sont les plus courtes
            const final_ = words[99 % 8]
            waitFor(() => !model.busy, 5000, () => after(100, () => {
                const s = state()
                check("E3", "100 demandes d'un coup : une seule publication, la dernière", published.length === first + 1 && same(shown(), expected(final_)), published.length - first)
                check("E3", "annulation effective", s.cancelled - before.cancelled >= 99, s.cancelled - before.cancelled)
                check("E3", "concurrence bornée, mesurée à son maximum", s.peak <= s.workersPerModel, { peak: s.peak, workers: s.workers })
                let i = 0
                const step = () => {   // demandes étalées : certaines aboutissent, aucune périmée ne passe
                    if (i++ < 100) { ask(words[i % 8], i % 7); after(2, step); return }
                    waitFor(() => !model.busy, 5000, () => {
                        check("E3", "100 demandes étalées : aucun résultat périmé appliqué", stale === 0 && published.length > first + 2, { published: published.length - first - 1, stale: stale })
                        const n = published.length
                        const idle = probe.waitIdle(), sent = state().delivered
                        ask("a", 0)
                        const queued = idle && probe.waitIdle() && state().delivered === sent + 1      // le résultat attend dans la file de Qt…
                        ask("o", 0)                                                                      // …quand une demande plus récente part
                        waitFor(() => !model.busy, 2000, () => {
                            check("E3", "périmé dans la file : jeté avant d'être appliqué", queued && published.length === n + 1 && stale === 0 && same(shown(), expected("o")), published.length - n)
                            // Tâches qui ignorent l'annulation : elles finissent vraiment dans le désordre.
                            const order = state().disordered, m = published.length
                            let k = 0
                            probe.fault("stubborn", true)
                            const pair = () => {
                                // Marges larges : une minuterie de Windows peut prendre 16 ms au lieu de 4.
                                if (k++ < 50) { ask("a", 60); after(4, () => { ask("re", 1); after(80, pair) }); return }
                                waitFor(() => !model.busy && state().running === 0, 3000, () => {
                                    probe.fault("stubborn", false)
                                    const d = state().disordered - order
                                    check("E3", "fins réellement dans le désordre : seules les plus récentes publiées", d >= 40 && published.length === m + 50 && stale === 0 && same(shown(), expected("re")), { disordered: d, published: published.length - m })
                                    check("E3", "aucune requête périmée affichée, même un instant", staleApplied === 0, staleApplied)
                                    check("E3", "tâches coupées en plein travail", state().interrupted > before.interrupted, state().interrupted - before.interrupted)
                                    lastQuery = null
                                    next()
                                })
                            }
                            pair()
                        })
                    })
                }
                step()
            }))
        },
        function e3smooth(next) {
            probe.startHeartbeat()
            after(20, () => { probe.block(100); after(20, () => {
                const control = probe.stopHeartbeat()
                check("E3", "témoin : la sonde voit un blocage volontaire de 100 ms", control > 80, control)
                after(20, () => {
                    frames.worst = 0; frames.count = 0; frames.running = true
                    motion.restart()
                    probe.startHeartbeat()
                    ask("ne", 500)
                    const type = () => { if (typing.length < 6) { typing.insert(typing.length, "x"); after(60, type) } }
                    type()
                    waitFor(() => !model.busy, 3000, (ok) => {
                        const worst = probe.stopHeartbeat()
                        frames.running = false
                        check("E3", "tâche de 500 ms : résultat arrivé", ok && same(shown(), expected("ne")))
                        check("E3", "saisie suivie pendant la tâche", typing.text === "xxxxxx" && echo.text === "xxxxxx", echo.text)
                        check("E3", "fil UI jamais bloqué plus de 50 ms", worst < 50, worst)
                        check("E3", "animation : aucun trou de plus de 50 ms", frames.count > 10 && frames.worst < 50, { frames: frames.count, worstMs: frames.worst })
                        next()
                    })
                })
            }) })
        },
        function e3races(next) {
            // Favori retiré pendant une recherche des favoris : il ne revient pas.
            model.query = ""
            ask("", 60)
            model.toggleFavorite(3)
            waitFor(() => !model.busy, 2000, () => {
                check("E3", "favori retiré pendant la recherche : il ne réapparaît pas", same(shown(), favorites.slice(0, 3)), shown())
                model.query = fold(favorites[3]); model.toggleFavorite(0); model.query = "ne"
                // Réaffecter la requête déjà affichée annule aussi la recherche en cours.
                const n = published.length
                ask("a", 80)
                model.query = "ne"
                check("E3", "requête réaffectée : la recherche est annulée, plus occupé", !model.busy)
                after(150, () => {
                    check("E3", "… et son résultat n'arrive jamais", published.length === n && same(shown(), expected("ne")))
                    // QML réentrant : une nouvelle recherche part pendant la publication de la précédente.
                    let again = true
                    const handler = () => { if (again) { again = false; ask("o", 30) } }
                    model.queryChanged.connect(handler)
                    ask("re", 5)
                    waitFor(() => !again, 2000, () => {
                        const stillBusy = model.busy
                        waitFor(() => !model.busy, 2000, () => {
                            model.queryChanged.disconnect(handler)
                            check("E3", "recherche relancée pendant une publication : occupé jusqu'à la bonne fin", stillBusy && stale === 0 && same(shown(), expected("o")))
                            // Et pendant que les lignes changent : la commande attend la fin de la transition.
                            let once = true
                            const rowsHandler = () => { if (once) { once = false; model.query = "net" } }
                            model.rowsInserted.connect(rowsHandler)
                            model.query = "a"
                            after(30, () => {
                                model.rowsInserted.disconnect(rowsHandler)
                                check("E3", "commande reçue pendant un changement de lignes : différée, sans corruption", !once && same(shown(), expected("net")) && model.count === expected("net").length, shown().length)
                                // Une erreur affichée, puis effacée par un succès : le gestionnaire relance une recherche longue.
                                model.toggleFavorite(99999)
                                let relaunch = true
                                const errorHandler = () => { if (relaunch && errorLabel.text === "") { relaunch = false; ask("o", 60) } }
                                model.errorTextChanged.connect(errorHandler)
                                ask("re", 1)
                                waitFor(() => !relaunch, 2000, () => {
                                    const busyStill = model.busy
                                    waitFor(() => !model.busy, 2000, () => {
                                        model.errorTextChanged.disconnect(errorHandler)
                                        check("E3", "recherche relancée par l'effacement d'une erreur : occupé jusqu'au bout", busyStill && same(shown(), expected("o")))
                                        // Même réentrance pendant le retrait d'un favori : requête et lignes restent d'accord.
                                        model.query = ""
                                        model.toggleFavorite(99999)
                                        const count0 = model.count
                                        let once2 = true
                                        const toggleHandler = () => { if (once2 && errorLabel.text === "") { once2 = false; model.query = "ne" } }
                                        model.errorTextChanged.connect(toggleHandler)
                                        model.toggleFavorite(0)
                                        model.errorTextChanged.disconnect(toggleHandler)
                                        check("E3", "requête changée pendant le retrait d'un favori : requête et lignes d'accord", !once2 && model.query === "ne" && same(shown(), expected("ne")), model.query)
                                        model.query = fold(favorites[0]); model.toggleFavorite(0); model.query = ""
                                        check("E3", "… et le favori est bien modifié", model.count === count0, model.count)
                                        // « busy » redevient faux pendant une affectation : la requête lancée alors est la plus récente.
                                        ask("a", 300)
                                        let newer = true
                                        const busyHandler = () => { if (newer && !model.busy) { newer = false; model.query = "rea" } }
                                        model.busyChanged.connect(busyHandler)
                                        model.query = "net"
                                        model.busyChanged.disconnect(busyHandler)
                                        check("E3", "commande plus récente pendant une affectation : elle l'emporte", !newer && model.query === "rea" && same(shown(), expected("rea")), model.query)
                                        // Différée par un changement de lignes, une commande garde son rang : la plus récente gagne.
                                        model.query = ""
                                        let older = true, latest = true
                                        const olderHandler = () => { if (older) { older = false; model.query = "net" } }
                                        const latestHandler = () => { if (!older && latest) { latest = false; model.query = "re" } }
                                        model.rowsInserted.connect(olderHandler)
                                        model.countChanged.connect(latestHandler)
                                        model.query = "a"
                                        after(30, () => {
                                            model.rowsInserted.disconnect(olderHandler)
                                            model.countChanged.disconnect(latestHandler)
                                            check("E3", "commande différée, puis une plus récente : la plus récente l'emporte", !older && !latest && model.query === "re" && same(shown(), expected("re")), model.query)
                                            // Un favori changé pendant un changement de lignes : c'est l'élément visé qui change, pas celui qui a pris sa ligne.
                                            model.query = ""
                                            let target = ""
                                            const targetHandler = () => { if (!target) { target = model.get(0).name; model.toggleFavorite(0) } }
                                            model.rowsRemoved.connect(targetHandler)
                                            model.query = "a"
                                            after(30, () => {
                                                model.rowsRemoved.disconnect(targetHandler)
                                                const moved = target !== "" && model.get(0).name !== target
                                                model.query = ""
                                                check("E3", "favori différé : l'élément visé change, même si sa ligne a bougé", moved && same(shown().sort(), favorites.filter(f => f !== target).sort()), { target: target, shown: shown() })
                                                model.query = fold(target); model.toggleFavorite(0); model.query = ""
                                                next()
                                            })
                                        })
                                    })
                                })
                            })
                        })
                    })
                })
            })
        },
        function e3lines(next) {
            // Des commandes arrivent pendant que les lignes changent, avec des recherches en cours.
            const flip = (name) => { model.query = fold(name); model.toggleFavorite(shown().indexOf(name)) }
            const during = (signal, f) => { let once = true; const h = () => { if (once) { once = false; f() } }; signal.connect(h); return () => { signal.disconnect(h); return !once } }
            model.query = ""
            const first = shown()[0], seen = [], watch = () => seen.push(model.query)
            ask("o", 0)
            const queued = probe.waitIdle()     // le résultat « o » attend dans la file de Qt, devant la commande différée
            model.queryChanged.connect(watch)
            const end1 = during(model.rowsRemoved, () => { model.query = "net" })
            model.toggleFavorite(0)
            const busyNow = model.busy
            after(60, () => {
                model.queryChanged.disconnect(watch)
                check("E3", "requête différée : le résultat qui attendait devant elle ne s'affiche jamais", end1() && queued && !busyNow && same(seen, ["net"]) && same(shown(), expected("net")), seen)
                flip(first)
                model.query = ""
                let busyIn = false
                const end2 = during(model.rowsInserted, () => { ask("o", 30); busyIn = model.busy })
                model.query = "a"
                const midway = model.query
                waitFor(() => !model.busy, 2000, () => {
                    check("E3", "recherche lancée pendant un changement de lignes : il finit, puis elle s'affiche", end2() && busyIn && midway === "a" && model.query === "o" && same(shown(), expected("o")), [midway, model.query])
                    const end3 = during(model.rowsInserted, () => { model.query = "net"; ask("re", 5) })
                    model.query = "a"
                    after(80, () => {
                        check("E3", "requête différée, puis recherche : la recherche gagne", end3() && !model.busy && model.query === "re" && same(shown(), expected("re")), model.query)
                        const end4 = during(model.rowsInserted, () => { ask("re", 5); model.query = "net" })
                        model.query = "a"
                        after(80, () => {
                            check("E3", "recherche, puis requête différée : la requête gagne", end4() && !model.busy && model.query === "net" && same(shown(), expected("net")), model.query)
                            // Retour aux favoris : changer un favori changerait les lignes au milieu de la transition.
                            model.query = "a"
                            let target = ""
                            const end5 = during(model.rowsRemoved, () => { target = model.get(0).name; model.toggleFavorite(0) })
                            model.query = ""
                            after(40, () => {
                                const want = favorites.includes(target) ? favorites.filter(f => f !== target) : favorites.concat([target])
                                check("E3", "favori changé pendant le retour aux favoris : différé, sans corruption", end5() && model.count === want.length && same(shown().sort(), want.sort()), { target: target, shown: shown() })
                                flip(target)
                                model.query = ""
                                check("E3", "chaque publication part une fois l'état complet", early === 0, early)
                                next()
                            })
                        })
                    })
                })
            })
        },
        function e5(next) {
            const caught0 = state().caught
            check("E5", "erreur métier rendue au QML", model.toggleFavorite(99999) === false && errorLabel.text === "aucun élément à la ligne 99999", errorLabel.text)
            ask("r", 0)
            waitFor(() => !model.busy, 2000, () => {
            const before = shown()
            check("E5", "l'erreur précédente est effacée", errorLabel.text === "", errorLabel.text)
            ask("a", 400)      // une recherche longue est en cours quand la panique arrive
            probe.fault("command", true)
            model.query = "ne"
            check("E5", "panique dans un appel QML : signalée, état d'avant conservé", errorLabel.text === "LauncherModel.query : panique provoquée par l'autotest" && model.query === "r" && same(shown(), before), errorLabel.text)
            check("E5", "… et le modèle n'est pas resté occupé", !model.busy)
            probe.fault("task", true)
            ask("ne", 0)
            waitFor(() => !model.busy, 2000, (ok) => {
                check("E5", "panique dans une tâche : signalée, état d'avant conservé", ok && errorLabel.text === "recherche : panique provoquée par l'autotest" && same(shown(), before), errorLabel.text)
                model.query = "r"
                probe.fault("receive", true)
                ask("ne", 1)
                waitFor(() => !model.busy, 2000, (finished) => {
                check("E5", "panique à la réception du résultat : signalée, plus occupé, état d'avant conservé", finished && errorLabel.text === "LauncherModel (résultat) : panique provoquée par l'autotest à la réception" && model.query === "r" && same(shown(), before), errorLabel.text)
                check("E5", "chaque panique rattrapée et comptée par guard", state().caught === caught0 + 2, state().caught - caught0)
                ask("ne", 5)
                waitFor(() => !model.busy, 2000, () => {
                    check("E5", "un « ! » tapé par l'utilisateur est cherché tel quel", (model.query = "!ne", model.count === 0))
                    model.query = "ne"
                    check("E5", "le modèle marche toujours après les paniques", same(shown(), expected("ne")) && errorLabel.text === "", errorLabel.text)
                    const unguarded = probe.unguardedEntries()
                    check("E5", "une panique à chaque entrée du modèle : rattrapée, comptée, valeur de repli rendue", unguarded === "", unguarded)
                    // Une frappe qui aboutit suffit à effacer l'erreur, mais pas celle qu'elle provoque elle-même.
                    model.toggleFavorite(99999)
                    const shownError = errorLabel.text
                    model.query = "net"
                    check("E5", "une requête qui aboutit efface l'erreur", shownError !== "" && errorLabel.text === "", errorLabel.text)
                    let nested = true
                    const nestedHandler = () => { if (nested) { nested = false; model.toggleFavorite(99999) } }
                    model.queryChanged.connect(nestedHandler)
                    model.query = "re"
                    model.queryChanged.disconnect(nestedHandler)
                    check("E5", "une erreur née pendant la commande reste affichée", !nested && errorLabel.text === "aucun élément à la ligne 99999", errorLabel.text)
                    // Panique dans une commande différée : elle passe par la file de Qt, hors de tout appel du QML.
                    let deferred = true
                    const deferredHandler = () => { if (deferred) { deferred = false; probe.strikeEntry("LauncherModel (commande différée)"); model.query = "net" } }
                    model.rowsInserted.connect(deferredHandler)
                    model.query = "a"
                    after(30, () => {
                        model.rowsInserted.disconnect(deferredHandler)
                        check("E5", "panique dans une commande différée : signalée, état d'avant conservé", !deferred && errorLabel.text === "LauncherModel (commande différée) : panique provoquée par l'autotest à l'entrée" && model.query === "a" && same(shown(), expected("a")), errorLabel.text)
                        model.query = "ne"
                        next()
                    })
                })
                })
            })
            })
        },
        function e4(next) {
            const lots = []
            let lot = 0, lateLots = 0
            const run = () => {
                if (!probe.cycles(90)) ++lateLots
                for (let i = 0; i < 10; ++i) {   // et dix modèles créés et détruits par le moteur QML
                    const m = modelMaker.createObject(win)
                    if (i % 2) { probe.setTaskDelay(20); m.search("ne"); probe.setTaskDelay(0) }
                    m.destroy()
                }
                after(30, () => {
                    gc()
                    const s = state()
                    lots.push(s)
                    if (++lot <= 30) return run()
                    const warm = lots[0], end = lots[30]
                    win.lots_ = lots
                    check("E4", "3 000 objets après 100 de chauffe, aucun survivant", end.created - end.destroyed === warm.created - warm.destroyed && end.created - warm.created >= 3000, { created: end.created, destroyed: end.destroyed })
                    check("E4", "destructions avant, pendant et après la mise en file : chacune atteinte et comptée, objet par objet", lateLots === 0, lateLots)
                    check("E4", "modifications et destructions toujours dans le fil de Qt", end.wrongThread === 0, end.wrongThread)
                    check("E4", "aucune tâche ni aucun fil orphelin", end.running === 0 && end.submitted === end.finished && end.workers <= end.workersPerModel + 1, { running: end.running, workers: end.workers })
                    check("E4", "nombre de destructions : avant la mise en file, pendant, après", end.orphans - warm.orphans >= 540 && end.crossed - warm.crossed >= 540 && end.delivered - warm.delivered >= 540, { avant: end.orphans - warm.orphans, pendant: end.crossed - warm.crossed, apres: end.delivered - warm.delivered })
                    const during = end.crossed - warm.crossed, overlapped = end.overlaps - warm.overlaps
                    check("E4", "un appel de mise en file était en cours pendant la destruction (heures comparées)", overlapped >= during * 0.5, overlapped + " sur " + during)
                    check("E4", "relevé des ressources lisible à chaque lot (sinon, des zéros paraîtraient stables)", lots.every(l => l.measured && l.handles > 0 && l.gdi > 0 && l.user > 0 && l.threads > 0 && l.privateMib > 0 && l.heapKib > 0), warm)
                    check("E4", "handles stables", Math.abs(end.handles - warm.handles) <= 5, lots.map(l => l.handles))
                    check("E4", "objets GDI et USER stables", Math.abs(end.gdi - warm.gdi) <= 2 && Math.abs(end.user - warm.user) <= 2, lots.map(l => [l.gdi, l.user]))
                    // Trois tiers de 1 000 objets, en moyenne : une fuite les ferait monter tous, un palier non.
                    const third = (k, a) => lots.slice(a, a + 10).reduce((t, l) => t + l[k], 0) / 10
                    const worst = (k, a) => Math.max(...lots.slice(a, a + 10).map(l => l[k]))
                    const rise = (k) => worst(k, 21) - worst(k, 11)
                    const thirds = (k) => [1, 11, 21].map(a => Math.round(third(k, a) * 10) / 10)
                    // Le tas est la vraie jauge : octets vivants de Rust et du C++, sans le bruit du pilote ni du moteur JS.
                    check("E4", "tas : dernier tiers ≤ deuxième + 32 Kio (33 octets par objet)", third("heapKib", 21) - third("heapKib", 11) <= 32, { thirds: thirds("heapKib"), lots: lots.map(l => Math.round(l.heapKib)) })
                    const heap = state().heapKib
                    probe.leak(300)
                    const seen = state().heapKib - heap
                    check("E4", "témoin : la jauge du tas voit une perte volontaire de 300 Kio", seen >= 290 && seen < 500, seen)
                    // La mémoire privée compte tout le reste, avec plusieurs Mio de bruit : seule une grosse dérive y paraît.
                    check("E4", "mémoire privée : dernier tiers ≤ premier + 15 Mio", third("privateMib", 21) - third("privateMib", 1) <= 15, { thirds: thirds("privateMib"), lots: lots.map(l => Math.round(l.privateMib * 10) / 10) })
                    check("E4", "handles et objets graphiques sans tendance", rise("handles") <= 3 && rise("gdi") <= 2 && rise("user") <= 2, { handles: rise("handles"), gdi: rise("gdi"), user: rise("user") })
                    next()
                })
            }
            run()
        }
    ]

    function runStep(i) {
        if (i === steps.length) {
            // Une recherche longue est en cours au moment de quitter : Rust vérifie ensuite que rien ne reste.
            ask("ne", 10000)
            probe.finish(JSON.stringify({ checks: checks, failures: failures, publications: published.length, lots: lots_ }))
            Qt.quit()
            return
        }
        steps[i](() => after(10, () => runStep(i + 1)))
    }

    Timer { interval: 120000; running: true; onTriggered: { win.check("autotest", "terminé en moins de 2 min", false); win.runStep(win.steps.length) } }

    Component.onCompleted: {
        probe.started()
        const catalog = JSON.parse(probe.catalogJson())
        entries = catalog.entries
        favorites = catalog.favorites
        const screens = Qt.application.screens
        let corner = screens[0]
        for (const sc of screens)
            if (sc.virtualX + sc.width > corner.virtualX + corner.width) corner = sc
        x = corner.virtualX + corner.width - 1
        y = corner.virtualY + corner.height - 1
        show()
        after(200, () => runStep(0))
    }
}
