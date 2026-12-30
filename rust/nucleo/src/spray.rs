//! Gotas que se desprenden del agua: vuelan con peso y roce del aire y, al caer,
//! dejan un anillo. Un fondo fijo de gotas: nunca se pide memoria en pleno juego.

use crate::bodies::What;
use crate::ripple::Ripples;
use crate::sim::{Sim, G};

pub const MAX: usize = 640;
pub const FLOATS: usize = 12;

#[derive(Clone, Copy, Default)]
struct Drop {
    p: [f32; 3],
    v: [f32; 3],
    r: f32,
    /// 0 = gota, 1 = bruma.
    fog: bool,
    t: f32,
    life: f32,
    seed: f32,
}

/// Lámina que todavía no se rompió: va soltando gotas por el borde.
#[derive(Clone, Copy)]
struct Crown {
    p: [f32; 3],
    r: f32,
    up: f32,
    t: f32,
    size: f32,
}

pub struct Spray {
    d: Vec<Drop>,
    crowns: Vec<Crown>,
    seed: std::cell::Cell<u32>,
    seen: usize,
    debt: [f32; 3],
    /// Filas de 12 para un MultiMesh: velocidad, (radio, tipo, vida) y (semilla, 0, 0) en las columnas.
    pub rows: Vec<f32>,
}

impl Default for Spray {
    fn default() -> Self { Self::new() }
}

impl Spray {
    pub fn new() -> Self {
        Spray { d: Vec::with_capacity(MAX), crowns: Vec::with_capacity(16), seed: std::cell::Cell::new(99), seen: 0, debt: [0.0; 3], rows: Vec::with_capacity(MAX * FLOATS) }
    }

    pub fn len(&self) -> usize { self.d.len() }
    pub fn is_empty(&self) -> bool { self.d.is_empty() }

    fn rnd(&self) -> f32 {
        let mut q = self.seed.get();
        q ^= q << 13;
        q ^= q >> 17;
        q ^= q << 5;
        self.seed.set(q);
        (q >> 8) as f32 / 16_777_216.0
    }

    fn put(&mut self, p: [f32; 3], v: [f32; 3], r: f32, fog: bool, life: f32) {
        if self.d.len() < MAX {
            let seed = self.rnd();
            self.d.push(Drop { p, v, r, fog, t: 0.0, life, seed });
        }
    }

    /// Tamaño de gota: muchas chicas y pocas grandes.
    fn size(&self, max: f32) -> f32 {
        let q = self.rnd();
        max * (0.34 + 0.66 * q * q * q)
    }

    fn ring(&mut self, p: [f32; 3], n: usize, r: f32, out: f32, up: f32, size: f32) {
        for _ in 0..n {
            let a = self.rnd() * std::f32::consts::TAU;
            let q = 0.55 + 0.45 * self.rnd();
            let (c, s) = (a.cos(), a.sin());
            let sp = 0.55 + 0.75 * self.rnd();
            let z = self.size(size);
            self.put([p[0] + c * r * q, p[1] + 0.05, p[2] + s * r * q], [c * out * sp, up * (0.45 + 0.75 * self.rnd()), s * out * sp], z, false, 4.0);
        }
    }

    /// El que junta los avisos los vacía: hay que volver a contar desde cero.
    pub fn events_taken(&mut self) { self.seen = 0; }

    pub fn step(&mut self, s: &Sim, rip: &mut Ripples, eye: [f32; 3], amount: f32, dt: f32) {
        for q in self.seen.min(s.bodies.events.len())..s.bodies.events.len() {
            let e = s.bodies.events[q];
            match e.what {
                What::WaterBlast => {
                    let k = (e.b * 0.5).clamp(0.35, 1.25).sqrt();
                    let z = e.a.sqrt();
                    self.ring(e.p, (150.0 * amount * z) as usize, 1.2 * e.a, 3.4 * z, 11.0 * z * k, 0.13 * z);
                    // Lo que arranca la columna: sale angosto y alto.
                    self.ring(e.p, (70.0 * amount * z) as usize, 0.7 * e.a, 1.7 * z, 15.0 * z * k, 0.16 * z);
                    if self.crowns.len() < 16 {
                        self.crowns.push(Crown { p: e.p, r: 1.7 * e.a, up: 8.6 * z * k, t: 0.0, size: e.a });
                    }
                }
                What::Splash => {
                    let k = e.a.clamp(0.1, 3.0);
                    self.ring(e.p, ((22.0 + 46.0 * k) * amount) as usize, 0.25 + 0.3 * k, 1.2 + 1.1 * k, 2.4 + 2.1 * k, 0.035 + 0.035 * k);
                    if k > 0.35 && self.crowns.len() < 16 {
                        self.crowns.push(Crown { p: e.p, r: 0.4 + 0.45 * k, up: 2.0 + 1.9 * k, t: 0.0, size: 0.25 * k });
                    }
                }
                _ => {}
            }
        }
        self.seen = s.bodies.events.len();
        // El borde de la corona se corta en gotas mientras sube.
        let mut c = std::mem::take(&mut self.crowns);
        c.retain_mut(|c| {
            c.t += dt;
            let n = (c.size.sqrt() * 340.0 * amount * dt + self.rnd()) as usize;
            for _ in 0..n {
                let a = self.rnd() * std::f32::consts::TAU;
                let (x, z) = (a.cos(), a.sin());
                let r = c.r * (1.0 + 1.5 * c.t);
                let y = c.up * c.t * 0.8 - 0.5 * G * c.t * c.t;
                let up = c.up * 0.7 - G * c.t;
                let q = 0.5 + 0.8 * self.rnd();
                let sz = self.size(0.11 * c.size.sqrt());
                self.put([c.p[0] + x * r, c.p[1] + y.max(0.05), c.p[2] + z * r], [x * c.r * 1.4 * q, up * (0.7 + 0.5 * self.rnd()), z * c.r * 1.4 * q], sz, false, 4.0);
            }
            c.t < 0.10 + 0.075 * c.up
        });
        self.crowns = c;
        self.falls(s, eye, amount, dt);
        self.boats(s, amount, dt);
        self.waves(s, eye, amount, dt);
        // Vuelo.
        let size = s.n as f32 * s.dx;
        let mut k = 0;
        while k < self.d.len() {
            let mut d = self.d[k];
            d.t += dt;
            let mut keep = d.t < d.life;
            if d.fog {
                let q = (-1.6 * dt).exp();
                d.v = [d.v[0] * q, d.v[1] * q + 0.12 * dt, d.v[2] * q];
                d.r += 0.55 * dt;
            } else {
                let sp = (d.v[0] * d.v[0] + d.v[1] * d.v[1] + d.v[2] * d.v[2]).sqrt();
                let q = 1.0 / (1.0 + 0.0016 * sp / d.r.max(0.012) * dt);
                d.v = [d.v[0] * q, d.v[1] * q - G * dt, d.v[2] * q];
            }
            for q in 0..3 {
                d.p[q] += d.v[q] * dt;
            }
            if !d.fog && keep {
                if d.p[0] > 3.0 && d.p[2] > 3.0 && d.p[0] < size - 3.0 && d.p[2] < size - 3.0 {
                    let (e, h) = s.level_at(d.p[0], d.p[2]);
                    if d.p[1] < e && d.v[1] < 0.0 {
                        keep = false;
                        if h > 0.05 {
                            rip.add(d.p[0], d.p[2], 0.10 + d.r * 1.6, (d.r * 0.32 * (0.4 - d.v[1] * 0.16)).min(0.05));
                        }
                    }
                } else if d.p[1] < s.sea.level {
                    keep = false;
                }
            }
            if keep {
                self.d[k] = d;
                k += 1;
            } else {
                self.d.swap_remove(k);
            }
        }
    }

    /// Cuánto se nota algo a esta distancia: lejos no se gasta.
    fn near(eye: [f32; 3], p: [f32; 3], r: f32) -> f32 {
        let d = ((p[0] - eye[0]).powi(2) + (p[1] - eye[1]).powi(2) + (p[2] - eye[2]).powi(2)).sqrt();
        (1.0 - (d - r * 0.4) / (r * 0.6)).clamp(0.0, 1.0)
    }

    fn falls(&mut self, s: &Sim, eye: [f32; 3], amount: f32, dt: f32) {
        // El pie de la caída sale de la simulación: donde el agua que bajó encuentra la poza.
        let m = s.fall.hits.len();
        if m == 0 {
            return;
        }
        let mut sum = 0.0f32;
        for h in &s.fall.hits { sum += h[3] * Self::near(eye, [h[0], h[1], h[2]], 75.0); }
        let rate = (sum / m as f32 * 260.0).min(480.0) * amount;
        self.debt[0] = (self.debt[0] + rate * dt).min(24.0);
        while self.debt[0] >= 1.0 {
            self.debt[0] -= 1.0;
            let h = s.fall.hits[(self.rnd() * m as f32) as usize % m];
            let a = self.rnd() * std::f32::consts::TAU;
            let q = h[3].sqrt().min(2.6);
            let p = [h[0] + (self.rnd() - 0.5) * 0.7, h[1] + 0.05, h[2] + (self.rnd() - 0.5) * 0.7];
            if self.rnd() < 0.09 {
                let r = 0.45 + 0.55 * self.rnd();
                self.put(p, [a.cos() * 0.9, 0.5 + 0.5 * q * self.rnd(), a.sin() * 0.9], r, true, 1.3 + 0.6 * self.rnd());
            } else {
                let sp = 0.6 + 0.9 * self.rnd();
                let z = self.size(0.085);
                self.put(p, [a.cos() * sp * q, (1.3 + 1.7 * self.rnd()) * q, a.sin() * sp * q], z, false, 3.0);
            }
        }
    }

    fn boats(&mut self, s: &Sim, amount: f32, dt: f32) {
        for q in 0..s.bodies.boats.len() {
            let b = s.bodies.boats[q];
            let (sy, cy) = b.yaw.sin_cos();
            let along = b.v[0] * sy + b.v[2] * cy;
            let v = along.max(0.0) - (b.v[1] * 1.4).min(0.0);
            if b.afloat < 0.1 || v < 2.2 {
                continue;
            }
            self.debt[1] = (self.debt[1] + (v - 2.0) * 26.0 * amount * dt).min(8.0);
            while self.debt[1] >= 1.0 {
                self.debt[1] -= 1.0;
                let side = if self.rnd() < 0.5 { -1.0 } else { 1.0 };
                let f = 0.12 + 0.30 * self.rnd();
                let (lz, lx) = (f * b.len, side * b.beam * (0.52 - (f - 0.1) * 0.8));
                let p = [b.p[0] + sy * lz + cy * lx, b.p[1] + 0.05, b.p[2] + cy * lz - sy * lx];
                let out = side * (0.7 + 0.35 * v) * (0.6 + 0.6 * self.rnd());
                let z = self.size(0.075);
                let up = (0.8 + 0.42 * v) * (0.5 + 0.7 * self.rnd());
                self.put(p, [b.v[0] * 0.7 + cy * out, up, b.v[2] * 0.7 - sy * out], z, false, 3.0);
            }
        }
    }

    /// Rompiente y rápidos: donde la simulación tiene espuma fresca y agua veloz.
    fn waves(&mut self, s: &Sim, eye: [f32; 3], amount: f32, dt: f32) {
        self.debt[2] = (self.debt[2] + 2600.0 * amount * dt).min(90.0);
        while self.debt[2] >= 1.0 {
            self.debt[2] -= 1.0;
            let (a, d) = (self.rnd() * std::f32::consts::TAU, 2.0 + 32.0 * self.rnd());
            let (x, z) = (eye[0] + a.cos() * d, eye[2] + a.sin() * d);
            let (i, j) = ((x / s.dx) as i32, (z / s.dx) as i32);
            if i < 5 || j < 5 || i >= s.n as i32 - 5 || j >= s.n as i32 - 5 {
                continue;
            }
            let k = j as usize * s.n + i as usize;
            let (u, v) = (s.u[k], s.v[k]);
            let e = s.foam[k] * (u * u + v * v).sqrt() + s.dhdt[k].max(0.0) * 1.2;
            if s.h[k] < 0.08 || s.foam[k] < 0.35 || e < 1.5 || self.rnd() > (e - 1.4) * 0.16 {
                continue;
            }
            let q = 0.6 + 0.7 * self.rnd();
            let r = self.size(0.055);
            self.put([x, s.eta[k] + 0.05, z], [u * 0.8 * q, (0.7 + e * 0.35) * q, v * 0.8 * q], r, false, 3.0);
        }
    }

    pub fn draw(&mut self) {
        self.rows.clear();
        for d in &self.d {
            let k = if d.fog { 1.0 } else { 0.0 };
            let q = d.t / d.life;
            self.rows.extend_from_slice(&[
                d.v[0], d.r, d.seed, d.p[0],
                d.v[1], k, 0.0, d.p[1],
                d.v[2], q, 0.0, d.p[2],
            ]);
        }
    }

    pub fn clear(&mut self) {
        self.d.clear();
        self.crowns.clear();
    }
}
