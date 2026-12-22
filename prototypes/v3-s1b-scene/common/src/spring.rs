/// Ressort critique (ζ = 1), identique dans les trois implémentations (raideur 700 par défaut). Changer la cible en
/// cours de mouvement repart de la position et de la vitesse courantes.
#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub value: f32,
    pub velocity: f32,
    pub target: f32,
    pub stiffness: f32,
    pub epsilon: f32,
}

impl Spring {
    pub fn new(value: f32, epsilon: f32) -> Self {
        Self { value, velocity: 0.0, target: value, stiffness: 700.0, epsilon }
    }
    pub fn moving(&self) -> bool {
        (self.value - self.target).abs() > self.epsilon || self.velocity.abs() > self.epsilon
    }
    pub fn step(&mut self, dt: f32) {
        if !self.moving() {
            return;
        }
        let dt = dt.min(0.05);
        let steps = (dt / 0.002).ceil().max(1.0) as u32;
        let h = dt / steps as f32;
        let c = 2.0 * self.stiffness.sqrt();
        for _ in 0..steps {
            let a = -self.stiffness * (self.value - self.target) - c * self.velocity;
            self.velocity += a * h;
            self.value += self.velocity * h;
        }
        if !self.moving() {
            self.value = self.target;
            self.velocity = 0.0;
        }
    }
}
