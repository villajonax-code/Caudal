//! El suelo cambia: cavar, levantar, cráteres, piedras y erosión del agua.

use crate::fall::is_steep;
use crate::sim::{Params, Sim, TILE};

#[derive(Clone, Copy, Debug)]
pub struct Rock {
    pub x: f32,
    pub z: f32,
    pub r: f32,
    pub squash: f32,
    pub id: i32,
}

/// Lo más hondo que excava la erosión respecto del suelo original.
const ERODE_MAX: f32 = 3.5;
/// Tope de lo que se puede cavar o levantar.
const DIG_MAX: f32 = 14.0;

impl Sim {
    fn cells(&self, x: f32, z: f32, r: f32) -> (usize, usize, usize, usize) {
        let n = self.n as i32;
        let lo = |c: f32| (((c - r) / self.dx - 0.5).floor() as i32).clamp(1, n - 2) as usize;
        let hi = |c: f32| (((c + r) / self.dx - 0.5).ceil() as i32).clamp(1, n - 2) as usize;
        (lo(x), hi(x), lo(z), hi(z))
    }

    /// Altura bilineal del suelo visible.
    pub fn ground_at(&self, x: f32, z: f32) -> f32 {
        self.bilinear(&self.ground, x, z)
    }

    pub(crate) fn bilinear(&self, g: &[f32], x: f32, z: f32) -> f32 {
        let n = self.n;
        let f = |v: f32| (v / self.dx - 0.5).clamp(0.0, n as f32 - 1.001);
        let (fx, fz) = (f(x), f(z));
        let (i, j) = (fx as usize, fz as usize);
        let (tx, tz) = (fx - i as f32, fz - j as f32);
        let k = j * n + i;
        (g[k] * (1.0 - tx) + g[k + 1] * tx) * (1.0 - tz) + (g[k + n] * (1.0 - tx) + g[k + n + 1] * tx) * tz
    }

    /// Cambia el suelo alrededor de un punto. `f(distancia/radio, suelo, original)` da la altura nueva.
    fn reshape(&mut self, x: f32, z: f32, r: f32, soft: bool, f: impl Fn(f32, f32, f32) -> f32) {
        let n = self.n;
        let (i0, i1, j0, j1) = self.cells(x, z, r);
        for j in j0..=j1 {
            for i in i0..=i1 {
                let d = (((i as f32 + 0.5) * self.dx - x).powi(2) + ((j as f32 + 0.5) * self.dx - z).powi(2)).sqrt() / r;
                if d >= 1.0 {
                    continue;
                }
                let k = j * n + i;
                let g0 = self.ground0[k];
                let g = f(d, self.ground[k], g0).clamp(g0 - DIG_MAX, g0 + DIG_MAX);
                let dz = g - self.ground[k];
                self.ground[k] = g;
                if soft && dz.abs() > 0.05 {
                    self.hard[k] = self.hard[k].min(0.35);
                }
                let t = j / TILE * self.tn + i / TILE;
                self.touched[t] = self.touched[t].max(dz.abs().max(0.021 * (dz != 0.0) as u8 as f32));
            }
        }
        self.settle(x, z, r);
    }

    /// Rehace el lecho (suelo + piedras) de una zona y despierta el agua.
    fn settle(&mut self, x: f32, z: f32, r: f32) {
        let n = self.n;
        let m = r + 3.2;
        let (i0, i1, j0, j1) = self.cells(x, z, m);
        for j in j0..=j1 {
            for i in i0..=i1 {
                let k = j * n + i;
                self.z[k] = self.ground[k] + if self.cap0.is_empty() { 0.0 } else { self.cap0[k] };
            }
        }
        for q in 0..self.rocks.len() {
            let o = self.rocks[q];
            if (o.x - x).abs() > m + o.r || (o.z - z).abs() > m + o.r {
                continue;
            }
            self.stamp_rock(&o, Some((i0, i1, j0, j1)));
        }
        for j in j0..=j1 {
            for i in i0..=i1 {
                let k = j * n + i;
                self.eta[k] = self.z[k] + self.h[k];
            }
        }
        let tn = self.tn;
        for tj in j0 / TILE..=j1 / TILE {
            for ti in i0 / TILE..=i1 / TILE {
                let t = tj * tn + ti;
                self.fall.steep[t] = is_steep(&self.ground, n, tn, t);
                self.restamp(t);
            }
        }
        self.sea.bed_rev = self.sea.bed_rev.wrapping_add(1);
        self.wake_area(x, z, r + 2.0);
    }

    fn stamp_rock(&mut self, o: &Rock, clip: Option<(usize, usize, usize, usize)>) {
        let n = self.n;
        let (a0, a1, b0, b1) = self.cells(o.x, o.z, o.r);
        let (i0, i1, j0, j1) = clip.unwrap_or((0, n - 1, 0, n - 1));
        let c = self.ground_at(o.x, o.z) - o.r * o.squash * 0.25;
        for j in b0.max(j0)..=b1.min(j1) {
            for i in a0.max(i0)..=a1.min(i1) {
                let (dx, dz) = ((i as f32 + 0.5) * self.dx - o.x, (j as f32 + 0.5) * self.dx - o.z);
                let q = 1.0 - (dx * dx + dz * dz) / (o.r * o.r * 0.68);
                if q > 0.0 {
                    let k = j * n + i;
                    self.z[k] = self.z[k].max(c + o.r * o.squash * 0.9 * q.sqrt());
                    self.eta[k] = self.z[k] + self.h[k];
                    self.hard[k] = 1.0;
                }
            }
        }
    }

    pub fn add_rock(&mut self, o: Rock) {
        self.rocks.push(o);
        self.settle(o.x, o.z, o.r);
    }

    /// Alta de muchas de una vez, al armar la escena.
    pub fn add_rocks(&mut self, list: &[Rock]) {
        for o in list {
            self.rocks.push(*o);
            self.stamp_rock(o, None);
        }
        for t in 0..self.tn * self.tn {
            self.fall.steep[t] = is_steep(&self.ground, self.n, self.tn, t);
        }
        self.restamp_all();
    }

    /// Pincel: positivo levanta, negativo cava. Metros en el centro.
    pub fn sculpt(&mut self, x: f32, z: f32, r: f32, amount: f32) {
        self.reshape(x, z, r, true, |d, g, _| {
            let w = (1.0 - d * d) * (1.0 - d * d);
            g + amount * w
        });
    }

    /// Cráter de bomba con su labio. Devuelve las piedras que voló.
    pub fn crater(&mut self, x: f32, z: f32, r: f32, depth: f32) -> Vec<i32> {
        let mut gone = Vec::new();
        self.rocks.retain(|o| {
            let hit = ((o.x - x).powi(2) + (o.z - z).powi(2)).sqrt() < r * 0.85 + o.r * 0.2;
            if hit {
                gone.push(o.id);
            }
            !hit
        });
        if !self.cap0.is_empty() {
            let (i0, i1, j0, j1) = self.cells(x, z, r);
            for j in j0..=j1 {
                for i in i0..=i1 {
                    self.cap0[j * self.n + i] = 0.0;
                }
            }
        }
        let c = self.ground_at(x, z);
        self.reshape(x, z, r * 1.75, true, |d, g, _| {
            let q = d * 1.75;
            if q < 1.0 {
                // El fondo tiende a la misma cota: también parte una pared o un dique.
                let bowl = c - depth * (1.0 - q * q);
                let cut = (g - bowl).max(0.0);
                g - cut.min(depth * 1.6) * (1.0 - q.powi(6))
            } else {
                g + depth * 0.22 * ((q - 1.0) * 5.0).min(1.0) * (1.0 - (q - 1.0) / 0.75).powi(2)
            }
        });
        gone
    }

    /// Bloques cuyo suelo cambió lo bastante para redibujarlo.
    pub fn take_touched(&mut self, max: usize, min: f32, out: &mut Vec<u32>) {
        out.clear();
        for _ in 0..max {
            let (mut b, mut v) = (0, min);
            for (t, q) in self.touched.iter().enumerate() {
                if *q > v {
                    v = *q;
                    b = t + 1;
                }
            }
            if b == 0 {
                break;
            }
            self.touched[b - 1] = 0.0;
            out.push(b as u32 - 1);
        }
    }

    /// El agua rápida levanta suelo, lo lleva y lo deja donde se frena. Las barrancas
    /// socavadas se desmoronan. La roca apenas se gasta.
    pub(crate) fn erode(&mut self, p: &Params, dt: f32) {
        let n = self.n;
        let c = dt / self.dx;
        for q in 0..self.list.len() {
            let t = self.list[q] as usize;
            if !self.wet[t] {
                continue;
            }
            let (ti, tj) = (t % self.tn, t / self.tn);
            let mut moved = 0.0f32;
            for j in (tj * TILE).max(5)..(tj * TILE + TILE).min(n - 5) {
                for i in (ti * TILE).max(5)..(ti * TILE + TILE).min(n - 5) {
                    let k = j * n + i;
                    let h = self.h[k];
                    if h < 0.03 {
                        // Lo que traía queda en el suelo.
                        let s = self.sed[k];
                        self.sed_n[k] = 0.0;
                        if s > 1.0e-6 {
                            self.move_ground(k, s, &mut moved);
                        }
                        continue;
                    }
                    let (u, v) = (0.5 * (self.u[k] + self.u[k - 1]), 0.5 * (self.v[k] + self.v[k - n]));
                    let sp2 = u * u + v * v;
                    let (a, b) = ((u * c).clamp(-0.45, 0.45), (v * c).clamp(-0.45, 0.45));
                    let s = &self.sed;
                    let mut sed = s[k] * (1.0 - a.abs() - b.abs())
                        + s[k - 1] * a.max(0.0) - s[k + 1] * a.min(0.0)
                        + s[k - n] * b.max(0.0) - s[k + n] * b.min(0.0);
                    // Capacidad: crece con la velocidad por encima de la que mueve arena.
                    let cap = 0.012 * (sp2 - 1.3).clamp(0.0, 14.0) * h.min(1.0);
                    if sed < cap {
                        let deep = (self.ground0[k] - self.ground[k]) / ERODE_MAX;
                        let soft = (1.0 - self.hard[k]) * (1.0 - deep.max(0.0)).max(0.0);
                        let e = (cap - sed) * (0.9 * p.erosion * dt).min(1.0) * soft;
                        if e > 0.0 {
                            sed += e;
                            self.move_ground(k, -e, &mut moved);
                        }
                    } else if sed > 1.0e-6 {
                        let e = (sed - cap) * (0.35 * dt).min(1.0);
                        sed -= e;
                        self.move_ground(k, e, &mut moved);
                    }
                    self.sed_n[k] = if sed > 1.0e-7 { sed } else { 0.0 };
                    // Barranca socavada: lo que queda en el aire cae adentro.
                    for q in [k - 1, k + 1, k - n, k + n] {
                        let d = self.ground[q] - self.ground[k];
                        if d > self.dx * 1.35 && self.ground0[k] - self.ground[k] > 0.04 && self.hard[q] < 0.6 {
                            let m = (d - self.dx * 1.35) * 0.18;
                            self.move_ground(q, -m, &mut moved);
                            self.move_ground(k, m, &mut moved);
                        }
                    }
                }
            }
            if moved > 0.0 {
                self.touched[t] += moved * 0.5;
                self.restamp(t);
            }
        }
        std::mem::swap(&mut self.sed, &mut self.sed_n);
    }

    #[inline]
    fn move_ground(&mut self, k: usize, d: f32, moved: &mut f32) {
        self.ground[k] += d;
        self.z[k] += d;
        self.eta[k] = self.z[k] + self.h[k];
        *moved = moved.max(d.abs());
    }

    /// Vuelve el suelo al original y saca lo que se agregó.
    pub fn restore_ground(&mut self, rocks: &[Rock]) {
        let n = self.n;
        for k in 0..n * n {
            if self.ground[k] != self.ground0[k] {
                let t = k / n / TILE * self.tn + k % n / TILE;
                self.touched[t] = 1.0;
            }
        }
        self.ground.copy_from_slice(&self.ground0);
        for k in 0..n * n {
            self.z[k] = self.ground[k] + if self.cap0.is_empty() { 0.0 } else { self.cap0[k] };
        }
        self.rocks.clear();
        self.sea.bed_rev = self.sea.bed_rev.wrapping_add(1);
        self.add_rocks(rocks);
        for k in 0..n * n {
            self.eta[k] = self.z[k] + self.h[k];
        }
        self.awake.copy_from_slice(&self.wet);
        self.calm.fill(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Río en un canal recto por el medio de un campo con pendiente.
    fn river(erosion: f32) -> (Sim, Params) {
        let n = 192;
        let z = (0..n * n).map(|k| {
            let (i, j) = ((k % n) as f32, (k / n) as f32);
            (n as f32 - i) * 0.5 * 0.03 + ((j - 96.0).abs() * 0.5 - 4.0).clamp(0.0, 1.6)
        }).collect();
        let mut s = Sim::new(n, 0.5, z);
        s.add_spring(16.0, 48.0, 3.0);
        (s, Params { flow: 20.0, erosion, ..Default::default() })
    }

    #[test]
    fn el_agua_rapida_erosiona_y_la_roca_aguanta() {
        let (mut s, p) = river(1.0);
        for j in 0..192 { for i in 100..192 { s.hard[j * 192 + i] = 1.0; } }
        for _ in 0..3600 { s.step(&p); }
        let low = |a: usize, b: usize| (80..112).flat_map(|j| (a..b).map(move |i| j * 192 + i)).map(|k| s.ground[k] - s.ground0[k]).fold(0.0f32, f32::min);
        assert!(low(30, 90) < -0.1, "no erosionó: {}", low(30, 90));
        assert!(low(110, 180) > -0.02, "gastó la roca: {}", low(110, 180));
        assert!(s.ground.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn un_dique_desvia_el_rio() {
        let (mut s, p) = river(0.0);
        let q = |s: &Sim, j0: usize, j1: usize| (j0..j1).map(|j| s.qx[j * 192 + 150]).sum::<f32>() * 0.5;
        for _ in 0..1800 { s.step(&p); }
        assert!(q(&s, 84, 108) > 12.0 && q(&s, 108, 180).abs() < 0.5, "cauce {} costado {}", q(&s, 84, 108), q(&s, 108, 180));
        // Se tapa el cauce y se abre una salida al costado.
        for _ in 0..6 { for j in 0..7 { s.sculpt(50.0, 42.0 + j as f32 * 2.0, 3.0, 0.8); } }
        for i in 0..26 { s.sculpt(38.0 + i as f32 * 2.0, 53.0 + (i as f32 * 1.5).min(14.0), 3.0, -1.6); }
        for _ in 0..3600 { s.step(&p); }
        assert!(q(&s, 108, 180) > 12.0, "desviado {} cauce {}", q(&s, 108, 180), q(&s, 84, 108));
    }
}
