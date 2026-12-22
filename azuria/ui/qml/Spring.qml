import QtQuick

// Ressort sans rebond. Changer `target` en route repart de la position et de la vitesse courantes : pas de saut, pas de
// file d'attente. Aucune image au repos.
Item {
    id: s
    property real target: 0
    property real value: 0
    property real velocity: 0
    property real stiffness: 700
    property real epsilon: 0.0005
    property bool instant: false
    readonly property bool moving: anim.running

    function settle() { value = target; velocity = 0 }
    onTargetChanged: if (instant || Theme.instant) settle()
    onInstantChanged: if (instant) settle()

    FrameAnimation {
        id: anim
        running: !s.instant && (Math.abs(s.value - s.target) > s.epsilon || Math.abs(s.velocity) > s.epsilon)
        onTriggered: {
            const dt = Math.min(frameTime, 0.05), n = Math.max(1, Math.ceil(dt / 0.002)), h = dt / n
            const c = 2 * Math.sqrt(s.stiffness)
            let x = s.value, v = s.velocity
            for (let i = 0; i < n; ++i) {
                v += (-s.stiffness * (x - s.target) - c * v) * h
                x += v * h
            }
            const done = Math.abs(x - s.target) < s.epsilon && Math.abs(v) < s.epsilon
            s.velocity = done ? 0 : v
            s.value = done ? s.target : x
        }
    }
}
