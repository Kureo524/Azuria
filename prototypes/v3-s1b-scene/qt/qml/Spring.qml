import QtQuick

// Ressort critique (ζ = 1, raideur 700), identique dans les trois implémentations. Changer `target` en cours de
// mouvement repart de la position et de la vitesse courantes : pas de saut, pas de file d'attente.
// Il ne produit aucune image au repos : la FrameAnimation s'arrête dès que la cible est atteinte.
Item {
    id: s
    property real target: 0
    property real value: 0
    property real velocity: 0
    property real stiffness: 700
    property real epsilon: 0.0005
    readonly property bool moving: anim.running

    FrameAnimation {
        id: anim
        running: Math.abs(s.value - s.target) > s.epsilon || Math.abs(s.velocity) > s.epsilon
        onTriggered: {
            const dt = Math.min(frameTime, 0.05)
            const steps = Math.max(1, Math.ceil(dt / 0.002))
            const h = dt / steps
            const c = 2 * Math.sqrt(s.stiffness)
            let x = s.value, v = s.velocity
            for (let i = 0; i < steps; ++i) {
                const a = -s.stiffness * (x - s.target) - c * v
                v += a * h
                x += v * h
            }
            if (Math.abs(x - s.target) < s.epsilon && Math.abs(v) < s.epsilon) {
                x = s.target
                v = 0
            }
            // La vitesse d'abord : un observateur de `value` doit voir l'état final complet.
            s.velocity = v
            s.value = x
        }
    }
}
