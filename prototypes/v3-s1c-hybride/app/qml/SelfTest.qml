import QtQuick
import Scene

// Autotest des critères E1 à E5 (CRITERES.md), dans un vrai moteur QML et avec le profil de livraison.
// Chaque étape reçoit `next` et l'appelle une fois finie. Le rapport est écrit par la sonde Rust.
Window {
    id: win
    width: 320; height: 120
    visible: true
    flags: Qt.FramelessWindowHint | Qt.Tool | Qt.WindowDoesNotAcceptFocus
    title: "Azuria S1-c selftest"

    property var checks: []
    property int failures: 0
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
    Component { id: modelMaker; CatalogModel {} }
    Probe { id: probe }

    CatalogModel {
        id: model
        onPublished: (generation) => { win.published.push(generation); if (generation !== win.lastAsked) ++win.stale }
        onQueryChanged: ++win.queryNotifications
        onRowsInserted: ++win.inserts
        onRowsRemoved: ++win.removes
        onModelReset: ++win.resets
        onDataChanged: ++win.dataChanges
    }
    property var published: []
    property int lastAsked: 0
    property int stale: 0
    property int queryNotifications: 0
    property int inserts: 0
    property int removes: 0
    property int resets: 0
    property int dataChanges: 0
    function ask(query, ms) { lastAsked = model.searchAsync(query, ms) }

    // Ce que l'utilisateur verrait : tout passe par des liaisons.
    Text { id: countLabel; text: model.count + " résultats" }
    Text { id: errorLabel; y: 20; text: model.errorText }
    TextInput { id: field; y: 40; width: 200 }
    TextInput { id: typing; y: 60; width: 200 }   // un autre champ : la frappe n'annule pas la recherche en cours
    Text { id: echo; x: 210; y: 60; text: typing.text }
    Binding { target: model; property: "query"; value: field.text; when: field.activeFocus || field.text.length > 0 }
    Repeater { id: rows; model: model; Item { required property string name; required property bool favorite } }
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
    function fold(s) { return s.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase() }
    function expected(query) {
        const q = fold(query.trim())
        if (!q) return ["Rider", "Firefox", "Azuria", "PowerShell"]
        const at = entries.map(e => ({ name: e.name, i: fold(e.name).indexOf(q) }))
        return at.filter(e => e.i === 0).concat(at.filter(e => e.i > 0)).map(e => e.name)
    }
    function shown() { const r = []; for (let i = 0; i < rows.count; ++i) r.push(rows.itemAt(i).name); return r }
    function same(a, b) { return JSON.stringify(a) === JSON.stringify(b) }

    readonly property var steps: [
        function e1(next) {
            check("E1", "état initial lu depuis Rust", countLabel.text === "4 résultats" && same(shown(), expected("")), countLabel.text)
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
            let wrong = 0
            const resetsBefore = resets, insertsBefore = inserts, removesBefore = removes
            for (const a of queries) for (const b of queries) {
                model.query = a; model.query = b
                if (!same(shown(), expected(b)) || model.count !== expected(b).length) ++wrong
                const g = model.get(0), want = expected(b)
                if (want.length ? g.name !== want[0] : g.name !== undefined) ++wrong
            }
            check("E2", "441 transitions : contenu, ordre et rôles exacts", wrong === 0, wrong + " écart(s)")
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
            check("E2", "suppression de la ligne sélectionnée", model.count === 3 && model.selectedRow === 2 && same(shown(), ["Rider", "Firefox", "Azuria"]), model.selectedRow)
            model.query = "powershell"
            const changes = dataChanges
            model.toggleFavorite(0)
            check("E2", "modification ciblée d'un rôle (dataChanged)", dataChanges === changes + 1 && rows.itemAt(0).favorite === true)
            model.query = ""
            check("E2", "élément ajouté en fin de favoris", same(shown(), ["Rider", "Firefox", "Azuria", "PowerShell"]))
            next()
        },
        function e3order(next) {
            const before = state(), first = published.length
            const words = ["n", "ne", "r", "re", "a", "o", "zzz", "net"]
            for (let i = 0; i < 100; ++i) ask(words[i % 8], (100 - i) % 13)   // les dernières sont les plus courtes
            const final_ = words[99 % 8]
            waitFor(() => !model.busy, 5000, () => after(100, () => {
                const s = state()
                check("E3", "100 demandes d'un coup : une seule publication, la dernière", published.length === first + 1 && same(shown(), expected(final_)), published.length - first)
                check("E3", "annulation effective", s.cancelled - before.cancelled >= 99, s.cancelled - before.cancelled)
                check("E3", "concurrence bornée", s.workers === s.workersPerModel, s.workers)
                let i = 0
                const step = () => {   // demandes étalées : certaines aboutissent, aucune périmée ne passe
                    if (i++ < 100) { ask(words[i % 8], i % 7); after(2, step); return }
                    waitFor(() => !model.busy, 5000, () => {
                        check("E3", "100 demandes étalées : aucun résultat périmé appliqué", stale === 0 && published.length > first + 2, { published: published.length - first - 1, stale: stale })
                        const n = published.length
                        ask("a", 0); probe.block(30)     // le résultat attend déjà dans la file de Qt…
                        ask("o", 0)                       // …quand une demande plus récente part
                        waitFor(() => !model.busy, 2000, () => {
                            check("E3", "périmé dans la file : jeté avant d'être appliqué", published.length === n + 1 && stale === 0 && same(shown(), expected("o")), published.length - n)
                            next()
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
        function e5(next) {
            check("E5", "erreur métier rendue au QML", model.toggleFavorite(99999) === false && errorLabel.text === "aucun élément à la ligne 99999", errorLabel.text)
            model.query = "r"
            const before = shown()
            model.query = "!panic"
            check("E5", "panique dans un appel QML : signalée, état d'avant conservé", errorLabel.text.length > 0 && model.query === "r" && same(shown(), before), errorLabel.text)
            ask("!panic", 0)
            waitFor(() => !model.busy, 2000, (ok) => {
                check("E5", "panique dans une tâche : signalée, état d'avant conservé", ok && errorLabel.text.includes("recherche") && same(shown(), before), errorLabel.text)
                ask("ne", 5)
                waitFor(() => !model.busy, 2000, () => {
                    check("E5", "le modèle marche toujours après les paniques", same(shown(), expected("ne")) && errorLabel.text === "", errorLabel.text)
                    next()
                })
            })
        },
        function e4(next) {
            const lots = []
            let lot = 0
            const run = () => {
                probe.cycles(90)
                for (let i = 0; i < 10; ++i) {   // et dix modèles créés et détruits par le moteur QML
                    const m = modelMaker.createObject(win)
                    if (i % 2) m.searchAsync("ne", 20)
                    m.destroy()
                }
                after(30, () => {
                    gc()
                    const s = state()
                    lots.push(s)
                    if (++lot <= 30) return run()
                    const warm = lots[0], end = lots[30]
                    check("E4", "3 000 objets après 100 de chauffe, aucun survivant", end.created - end.destroyed === warm.created - warm.destroyed && end.created - warm.created === 3000, { created: end.created, destroyed: end.destroyed })
                    check("E4", "destruction toujours dans le fil de Qt", end.wrongThread === 0, end.wrongThread)
                    check("E4", "aucune tâche ni aucun fil orphelin", end.running === 0 && end.submitted === end.finished && end.workers === end.workersPerModel, { running: end.running, workers: end.workers })
                    check("E4", "handles stables", Math.abs(end.handles - warm.handles) <= 5, lots.map(l => l.handles))
                    check("E4", "objets GDI et USER stables", Math.abs(end.gdi - warm.gdi) <= 2 && Math.abs(end.user - warm.user) <= 2, lots.map(l => [l.gdi, l.user]))
                    check("E4", "mémoire privée stable (± 5 Mio)", Math.abs(end.privateMib - warm.privateMib) <= 5, lots.map(l => Math.round(l.privateMib * 10) / 10))
                    next()
                })
            }
            run()
        }
    ]

    function runStep(i) {
        if (i === steps.length)
            return probe.finish(JSON.stringify({ ok: failures === 0, failures: failures, checks: checks }, null, 1), failures === 0)
        steps[i](() => after(10, () => runStep(i + 1)))
    }
    Component.onCompleted: {
        entries = JSON.parse(probe.catalogJson()).entries
        after(200, () => runStep(0))
    }
}
