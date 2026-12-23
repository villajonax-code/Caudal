//! Mar abierto en el borde del mapa. Una franja lleva la simulación hacia el tren
//! de olas que viene de afuera y absorbe lo que vuelve; de ahí para adentro las
//! olas son de la simulación: se levantan en la playa, rompen y resbalan.

use crate::sim::{Sim, G, TILE};

pub const BAND: usize = 11;
/// Período (s), parte de la altura, dirección de avance.
pub const TRAINS: [(f32, f32, [f32; 2]); 3] = [
    (7.4, 0.50, [-0.80, -0.60]),
    (5.3, 0.30, [-0.52, -0.854]),
    (9.6, 0.34, [-0.92, -0.39]),
];

#[derive(Clone, Copy)]
struct Cell {
    k: u32,
    a: f32,
    /// seno y coseno de la fase propia de cada tren
    ph: [[f32; 2]; 3],
}

pub struct Sea {
    pub on: bool,
    /// Nivel al que tiende y nivel de ahora (sube y baja como marea).
    pub target: f32,
    pub level: f32,
    pub height: f32,
    pub time: f32,
    cells: Vec<Cell>,
    tiles: Vec<u32>,
    key: (f32, u32),
    pub bed_rev: u32,
}
impl Default for Sea {
    fn default() -> Self {
        Sea { on: false, target: 0.0, level: f32::MIN, height: 0.5, time: 0.0, cells: Vec::new(), tiles: Vec::new(), key: (f32::MIN, 0), bed_rev: 0 }
    }
}

/// Número de onda de cada tren para una profundidad de referencia de 4 m.
pub fn wave_k(period: f32) -> f32 {
    std::f32::consts::TAU / period / (G * 4.0f32).sqrt()
}

impl Sim {
    pub(crate) fn sea_step(&mut self, dt: f32) {
        let n = self.n;
        if self.sea.on {
            if self.sea.level == f32::MIN {
                // Arranca en el punto más bajo del borde.
                let mut lo = f32::MAX;
                for k in 0..n {
                    for i in [4 * n + k, (n - 5) * n + k, k * n + 4, k * n + n - 5] {
                        lo = lo.min(self.z[i]);
                    }
                }
                self.sea.level = lo.min(self.sea.target);
            }
            self.sea.level = (self.sea.level + 0.55 * dt).min(self.sea.target.max(self.sea.level - dt));
        } else if self.sea.level > f32::MIN {
            self.sea.level -= 0.7 * dt;
            if self.sea.level < self.sea.target - 12.0 {
                self.sea.level = f32::MIN;
                return;
            }
        } else {
            return;
        }
        let mut s = std::mem::take(&mut self.sea);
        s.time += dt;
        if s.key != (s.target, s.bed_rev) {
            s.key = (s.target, s.bed_rev);
            s.cells.clear();
            s.tiles.clear();
            let mut seen = vec![false; self.tn * self.tn];
            for j in 4..n - 4 {
                for i in 4..n - 4 {
                    let e = (i - 4).min(j - 4).min(n - 5 - i).min(n - 5 - j);
                    let k = j * n + i;
                    if e >= BAND || self.z[k] > s.target + 0.5 {
                        continue;
                    }
                    let q = 1.0 - e as f32 / BAND as f32;
                    let mut ph = [[0.0; 2]; 3];
                    for (o, tr) in ph.iter_mut().zip(TRAINS) {
                        let f = wave_k(tr.0) * ((i as f32 + 0.5) * self.dx * tr.2[0] + (j as f32 + 0.5) * self.dx * tr.2[1]);
                        *o = [f.sin(), f.cos()];
                    }
                    s.cells.push(Cell { k: k as u32, a: (q * q * 1.15).min(1.0), ph });
                    let t = j / TILE * self.tn + i / TILE;
                    if !seen[t] {
                        seen[t] = true;
                        s.tiles.push(t as u32);
                    }
                }
            }
        }
        // Las olas crecen cuando la marea ya subió.
        let amp = s.height * (1.0 - (s.target - s.level) * 0.7).clamp(0.0, 1.0);
        let mut wt = [[0.0f32; 2]; 3];
        for (o, tr) in wt.iter_mut().zip(TRAINS) {
            let f = std::f32::consts::TAU / tr.0 * s.time;
            // Grupos de olas: unas vienen más altas que otras.
            let g = 0.8 + 0.35 * (s.time * 0.11 + tr.0).sin();
            *o = [f.sin() * amp * tr.1 * g, f.cos() * amp * tr.1 * g];
        }
        let mut dv = 0.0f64;
        for c in &s.cells {
            let k = c.k as usize;
            let z = self.z[k];
            let deep = s.level - z;
            if deep <= 0.0 && self.h[k] <= 0.0 {
                continue;
            }
            let (mut e, mut ux, mut uz) = (0.0, 0.0, 0.0);
            for q in 0..3 {
                // sen(kx - wt)
                let w = c.ph[q][0] * wt[q][1] - c.ph[q][1] * wt[q][0];
                e += w;
                ux += w * TRAINS[q].2[0];
                uz += w * TRAINS[q].2[1];
            }
            let sh = (deep * 0.7).clamp(0.0, 1.0);
            let ht = (deep + e * sh).max(0.0);
            let d = (ht - self.h[k]) * c.a;
            self.h[k] += d;
            dv += d as f64;
            self.eta[k] = z + self.h[k];
            // El marco del mapa copia el nivel: el mar no se vuelca por el borde.
            let (i, j) = (k % n, k / n);
            if i == 4 { self.eta[k - 1] = self.eta[k] }
            if j == 4 { self.eta[k - n] = self.eta[k] }
            if i == n - 5 { self.eta[k + 1] = self.eta[k] }
            if j == n - 5 { self.eta[k + n] = self.eta[k] }
            self.foam[k] *= 1.0 - 0.25 * c.a;
            self.foam_n[k] *= 1.0 - 0.25 * c.a;
            if deep > 0.3 {
                let c0 = (G / deep.max(0.6)).sqrt() * sh;
                self.u[k] += (ux * c0 - self.u[k]) * c.a;
                self.v[k] += (uz * c0 - self.v[k]) * c.a;
            }
        }
        dv *= (self.dx * self.dx) as f64;
        if dv > 0.0 { self.volume_in += dv } else { self.volume_out -= dv }
        for &t in &s.tiles {
            let t = t as usize;
            self.awake[t] = true;
            self.wet[t] = true;
            self.calm[t] = 0;
        }
        self.sea = s;
    }
}

#[cfg(test)]
mod tests {
    use crate::sim::*;

    #[test]
    fn el_mar_entra_hace_olas_y_se_va() {
        // Playa: baja hacia +x y +z.
        let n = 192;
        let z = (0..n * n).map(|k| { let d = ((k % n).max(k / n)) as f32 * 0.5; 6.0 - d * 0.08 }).collect();
        let mut s = Sim::new(n, 0.5, z);
        s.sea.target = 3.0;
        s.sea.height = 0.6;
        s.sea.on = true;
        let p = Params::default();
        for _ in 0..1800 { s.step(&p); }
        let k = 150 * n + 150;
        assert!((s.eta[k] - 3.0).abs() < 0.7, "nivel {}", s.eta[k]);
        // En la orilla el agua sube y baja.
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for _ in 0..1200 { s.step(&p); let e = s.eta[60 * n + 84]; lo = lo.min(e); hi = hi.max(e); }
        assert!(hi - lo > 0.15 && hi < 4.5, "vaivén {lo}..{hi}");
        assert!(s.u.iter().all(|v| v.is_finite()));
        let v = s.volume();
        s.sea.on = false;
        for _ in 0..2400 { s.step(&p); }
        assert!(s.volume() < v * 0.05, "quedó {} de {v}", s.volume());
    }
}
