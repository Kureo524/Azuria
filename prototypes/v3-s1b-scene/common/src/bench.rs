//! Scénario et rapport du banc (SCENE_REFERENCE.md §2), identiques à ceux de la scène Qt (`qt/shell.cpp`).

use crate::metrics;
use serde_json::{Value, json};
use std::time::Instant;

/// (délai depuis l'étape précédente en ms, action).
pub fn scenario() -> Vec<(u64, String)> {
    let mut s: Vec<(u64, String)> = vec![(2000, "mark:start".into())];
    for c in 0..30 {
        s.push((300, "open".into()));
        if c % 2 == 0 {
            s.push((120, "close".into()));
            s.push((150, "open".into()));
        }
        for ch in ["r", "e", "a"] {
            s.push((if ch == "r" { 300 } else { 150 }, format!("type:{ch}")));
        }
        for _ in 0..3 {
            s.push((150, "down".into()));
        }
        s.push((200, "sat".into()));
        s.push((100, "satclose".into()));
        s.push((150, "sat".into()));
        s.push((400, "esc".into()));
        s.push((200, "clear".into()));
        s.push((200, "close".into()));
    }
    s.push((1000, "mark:idle-closed".into()));
    s.push((120_000, "mark:idle-closed-end".into()));
    s.push((0, "open".into()));
    s.push((1000, "mark:idle-open".into()));
    s.push((60_000, "mark:end".into()));
    s
}

/// Actions d'une pose figée pour les captures.
pub fn pose(name: &str) -> Vec<(u64, String)> {
    let mut v = vec![(400, "open".to_string())];
    match name {
        "search" => v.extend([(250, "type:n".into()), (250, "type:e".into())]),
        "commands" => v.push((250, "type:>".into())),
        "satellite" => v.extend([(250, "type:n".into()), (250, "type:e".into()), (250, "down".into()), (250, "sat".into())]),
        _ => {}
    }
    v
}

pub struct Recorder {
    clock: Instant,
    pub frames: Vec<f64>,
    actions: Vec<(String, f64)>,
    marks: Vec<(String, f64, f64, (f64, f64))>, // nom, t, cpu, mémoire
}

impl Default for Recorder {
    fn default() -> Self {
        Self::new()
    }
}

impl Recorder {
    pub fn new() -> Self {
        Self { clock: Instant::now(), frames: Vec::new(), actions: Vec::new(), marks: Vec::new() }
    }
    pub fn now(&self) -> f64 {
        self.clock.elapsed().as_secs_f64() * 1000.0
    }
    pub fn frame(&mut self) {
        let t = self.now();
        self.frames.push(t);
    }
    /// Enregistre l'action ; renvoie `true` si c'est un repère (rien à rejouer).
    pub fn action(&mut self, name: &str) -> windows::core::Result<bool> {
        let t = self.now();
        self.actions.push((name.to_string(), t));
        if let Some(m) = name.strip_prefix("mark:") {
            self.marks.push((m.to_string(), t, metrics::cpu_ms()?, metrics::memory_mib()?));
            return Ok(true);
        }
        Ok(false)
    }
    fn mark(&self, name: &str) -> (f64, f64, (f64, f64)) {
        let m = self.marks.iter().find(|m| m.0 == name).expect("repère manquant");
        (m.1, m.2, m.3)
    }

    pub fn report(&self, stack: &str, version: &str, refresh_hz: u32, translucent: bool) -> String {
        let (t_start, cpu_start, _) = self.mark("start");
        let (t_ic, cpu_ic, mem_ic) = self.mark("idle-closed");
        let (t_ice, cpu_ice, _) = self.mark("idle-closed-end");
        let (t_io, cpu_io, _) = self.mark("idle-open");
        let (t_end, cpu_end, mem_end) = self.mark("end");
        let f = &self.frames;
        // Intervalles d'animation : les deux images tombent dans les 400 ms qui suivent la même action (pendant les
        // cycles). Aucun seuil d'exclusion : un blocage de 80 ms dans une animation est compté.
        let acts: Vec<f64> = self.actions.iter().filter(|a| !a.0.starts_with("mark:")).map(|a| a.1).collect();
        let last_action = |t: f64| acts.iter().rev().find(|a| **a <= t).copied();
        let intervals: Vec<f64> = f
            .windows(2)
            .filter(|w| w[0] >= t_start && w[1] <= t_ic)
            .filter(|w| matches!(last_action(w[1]), Some(a) if w[0] >= a && w[1] - a <= 400.0))
            .map(|w| w[1] - w[0])
            .collect();
        // Latence : première image après l'action, sans filtre ; les actions sans image en 1 s sont comptées à part.
        let mut lat = Vec::new();
        let mut no_frame = 0;
        for a in &acts {
            match f.iter().find(|t| **t > *a) {
                Some(t) if t - a <= 1000.0 => lat.push(t - a),
                _ => no_frame += 1,
            }
        }
        let count_in = |a: f64, b: f64| f.iter().filter(|t| **t > a && **t <= b).count();
        let out = json!({
            "stack": stack,
            "version": version,
            "translucent": translucent,
            "refresh_hz": refresh_hz,
            "frames_total": f.len(),
            "frames_observable": !f.is_empty(),
            "cycles": {"wall_ms": t_ic - t_start, "cpu_ms": cpu_ic - cpu_start},
            "animation_intervals": stats(intervals, 1000.0 / refresh_hz as f64),
            "action_to_frame_latency": stats(lat, 1e9),
            "actions_without_frame_within_1s": no_frame,
            "raw": {"frames_ms": f, "actions": self.actions.iter().map(|a| json!([a.0, a.1])).collect::<Vec<_>>()},
            "idle_closed": {"wall_ms": t_ice - t_ic, "frames": count_in(t_ic, t_ice), "cpu_ms": cpu_ice - cpu_ic},
            "idle_open": {"wall_ms": t_end - t_io, "frames": count_in(t_io, t_end), "cpu_ms": cpu_end - cpu_io},
            "memory_idle_closed": {"private_mib": mem_ic.0, "working_set_mib": mem_ic.1},
            "memory_end": {"private_mib": mem_end.0, "working_set_mib": mem_end.1},
        });
        serde_json::to_string_pretty(&out).unwrap()
    }
}

fn stats(mut v: Vec<f64>, budget: f64) -> Value {
    if v.is_empty() {
        return json!({"count": 0});
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let q = |p: f64| v[((v.len() - 1) as f64 * p).round() as usize];
    json!({
        "count": v.len(), "p50_ms": q(0.5), "p95_ms": q(0.95), "p99_ms": q(0.99), "max_ms": v[v.len() - 1],
        "over_1_5x_budget": v.iter().filter(|x| **x > budget * 1.5).count(),
    })
}
