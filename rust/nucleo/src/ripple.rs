//! Ondas finas alrededor de la cámara: una ecuación de onda en una ventana chica
//! que viaja con la vista, sobre el agua de la simulación. Ahí nacen los anillos
//! de las gotas, los bigotes de un barco y el temblor contra las piedras, que en
//! la grilla grande (medio metro) no entran.

use crate::sim::{Sim, TILE};
use crate::simd::F4;

pub const W: usize = 192;
pub const CELL: f32 = 0.125;
/// Velocidad de la onda, m/s.
const C: f32 = 1.35;

pub struct Ripples {
    a: Vec<f32>,
    b: Vec<f32>,
    mask: Vec<f32>,
    /// Esquina de la ventana, en celdas finas.
    ox: i32,
    oz: i32,
    pub on: bool,
    tick: u32,
    energy: f32,
    seed: u32,
    /// Pendiente en x y z, 8 bits por canal.
    pub bytes: Vec<u8>,
}

impl Default for Ripples {
    fn default() -> Self { Self::new() }
}

impl Ripples {
    pub fn new() -> Self {
        Ripples {
            a: vec![0.0; W * W], b: vec![0.0; W * W], mask: vec![0.0; W * W], ox: i32::MIN, oz: 0,
            on: false, tick: 0, energy: 0.0, seed: 7, bytes: vec![128; W * W * 2],
        }
    }

    /// x, z de la esquina y lado de la ventana, en metros.
    pub fn area(&self) -> [f32; 3] {
        [self.ox as f32 * CELL, self.oz as f32 * CELL, W as f32 * CELL]
    }

    fn rnd(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / 16_777_216.0
    }

    /// Golpe redondo: hunde el centro y levanta el borde, sin sumar agua.
    pub fn add(&mut self, x: f32, z: f32, r: f32, h: f32) {
        if !self.on {
            return;
        }
        let r = r.max(CELL * 1.5) / CELL;
        let (cx, cz) = (x / CELL - self.ox as f32 - 0.5, z / CELL - self.oz as f32 - 0.5);
        let m = (r * 1.6).ceil();
        if cx < m + 2.0 || cz < m + 2.0 || cx > W as f32 - m - 3.0 || cz > W as f32 - m - 3.0 {
            return;
        }
        for j in (cz - m) as usize..=(cz + m) as usize {
            for i in (cx - m) as usize..=(cx + m) as usize {
                let d = ((i as f32 - cx).powi(2) + (j as f32 - cz).powi(2)).sqrt() / r;
                if d < 1.6 {
                    let q = (std::f32::consts::PI * d / 1.6).cos() * (1.0 - d / 1.6);
                    let k = j * W + i;
                    self.a[k] = (self.a[k] - h * q).clamp(-0.12, 0.12);
                }
            }
        }
        self.energy = self.energy.max(h.abs());
    }

    /// Lleva la ventana a donde mira la cámara. Lejos del agua no se calcula nada.
    pub fn follow(&mut self, s: &Sim, eye: [f32; 3], fwd: [f32; 3]) {
        let l = (fwd[0] * fwd[0] + fwd[2] * fwd[2]).sqrt().max(1.0e-3);
        let (lev, _) = s.level_at(eye[0].clamp(3.0, s.n as f32 * s.dx - 3.0), eye[2].clamp(3.0, s.n as f32 * s.dx - 3.0));
        let up = (eye[1] - lev).max(0.0);
        // Donde el rayo del medio toca el agua, sin pasarse de media ventana.
        let reach = if fwd[1] < -0.05 { (up * l / -fwd[1]).min(60.0) } else { 60.0 };
        let d = reach.min(W as f32 * CELL * 0.42);
        let on = up < 26.0;
        if !on {
            self.on = false;
            return;
        }
        let half = W as i32 / 2;
        let (tx, tz) = (((eye[0] + fwd[0] / l * d) / CELL) as i32 - half, ((eye[2] + fwd[2] / l * d) / CELL) as i32 - half);
        let far = self.ox == i32::MIN || (tx - self.ox).abs() >= W as i32 || (tz - self.oz).abs() >= W as i32;
        if far || !self.on {
            self.a.fill(0.0);
            self.b.fill(0.0);
            self.ox = tx;
            self.oz = tz;
            self.on = true;
            self.wet(s);
        } else if (tx - self.ox).abs() > 20 || (tz - self.oz).abs() > 20 {
            let (dx, dz) = (tx - self.ox, tz - self.oz);
            for f in [&mut self.a, &mut self.b] {
                let src = std::mem::replace(f, vec![0.0; W * W]);
                for j in 0..W as i32 {
                    let q = j + dz;
                    if q < 0 || q >= W as i32 {
                        continue;
                    }
                    let (i0, i1) = ((-dx).max(0), (W as i32 - dx).min(W as i32));
                    if i1 > i0 {
                        let (o, p) = ((j * W as i32 + i0) as usize, (q * W as i32 + i0 + dx) as usize);
                        let len = (i1 - i0) as usize;
                        f[o..o + len].copy_from_slice(&src[p..p + len]);
                    }
                }
            }
            self.ox = tx;
            self.oz = tz;
            self.wet(s);
        }
    }

    /// Dónde hay agua, y cuánto dura una onda: en la corriente fuerte se borra antes.
    fn wet(&mut self, s: &Sim) {
        let q = CELL / s.dx;
        let n = s.n as i32;
        for j in 0..W {
            let z = (((self.oz + j as i32) as f32 + 0.5) * q) as i32;
            // Los bordes de la ventana absorben.
            let ej = j.min(W - 1 - j) as f32;
            for i in 0..W {
                let x = (((self.ox + i as i32) as f32 + 0.5) * q) as i32;
                let e = (ej.min(i.min(W - 1 - i) as f32) / 14.0).min(1.0);
                let m = if x < 5 || z < 5 || x >= n - 5 || z >= n - 5 { 0.0 } else {
                    let k = z as usize * s.n + x as usize;
                    let v = s.u[k].abs() + s.v[k].abs();
                    if s.h[k] > 0.05 { (0.990 - (v * 0.014).min(0.09)) * (0.9 + 0.1 * e) } else { 0.0 }
                };
                self.mask[j * W + i] = m;
            }
        }
    }

    /// Las piedras y los barcos inquietan el agua que los toca.
    fn sources(&mut self, s: &Sim) {
        let area = self.area();
        let inside = |x: f32, z: f32, r: f32| x > area[0] + r && z > area[1] + r && x < area[0] + area[2] - r && z < area[1] + area[2] - r;
        for q in 0..s.rocks.len() {
            let r = s.rocks[q];
            if !inside(r.x, r.z, r.r) {
                continue;
            }
            let t = self.rnd() * std::f32::consts::TAU;
            let (px, pz) = (r.x + t.cos() * r.r * 0.95, r.z + t.sin() * r.r * 0.95);
            let k = (pz / s.dx) as usize * s.n + (px / s.dx) as usize;
            if s.h[k] < 0.05 || s.h[k] > r.r * 1.6 {
                continue;
            }
            // Solo del lado que recibe la corriente o donde el nivel sube y baja.
            let hit = (-(s.u[k] * t.cos() + s.v[k] * t.sin())).max(0.0);
            let h = (hit * 0.010 + s.dhdt[k].abs() * 0.035).min(0.022);
            if h > 0.0015 {
                let g = 0.6 + 0.7 * self.rnd();
                self.add(px, pz, 0.24 + 0.1 * g, h * g);
            }
        }
        for q in 0..s.bodies.boats.len() {
            let b = s.bodies.boats[q];
            if !inside(b.p[0], b.p[2], b.len) || b.afloat < 0.05 {
                continue;
            }
            let v = (b.v[0] * b.v[0] + b.v[2] * b.v[2]).sqrt();
            let e = (v * 0.007 + b.v[1].abs() * 0.03).min(0.035);
            if e < 0.0012 {
                continue;
            }
            let (sy, cy) = b.yaw.sin_cos();
            for side in [-1.0f32, 1.0] {
                let f = self.rnd() - 0.35;
                let (lz, lx) = (f * b.len * 0.75, side * b.beam * 0.55 * (1.0 - (f * 1.3).max(0.0).powi(2)));
                self.add(b.p[0] + sy * lz + cy * lx, b.p[2] + cy * lz - sy * lx, 0.26, -e);
            }
        }
    }

    pub fn step(&mut self, s: &Sim, dt: f32) {
        if !self.on {
            return;
        }
        self.tick += 1;
        if self.tick % 12 == 0 {
            self.wet(s);
        }
        if self.tick % 3 == 0 {
            self.sources(s);
        }
        if self.energy < 2.0e-4 {
            return;
        }
        let c2 = (C * dt / CELL).powi(2).min(0.45);
        let (c4, c1) = (F4::of(c2 * 2.0 / 3.0), F4::of(c2 / 6.0));
        let m4 = F4::of(-c2 * 10.0 / 3.0);
        let two = F4::of(2.0);
        let mut top = F4::of(0.0);
        for j in 1..W - 1 {
            let mut k = j * W + 4;
            while k + 4 < j * W + W {
                unsafe {
                    let at = |o: usize| F4::load(self.a.as_ptr().add(o));
                    let c = at(k);
                    let lap = c4 * (at(k - 1) + at(k + 1) + at(k - W) + at(k + W))
                        + c1 * (at(k - W - 1) + at(k - W + 1) + at(k + W - 1) + at(k + W + 1)) + m4 * c;
                    let v = (two * c - F4::load(self.b.as_ptr().add(k)) + lap) * F4::load(self.mask.as_ptr().add(k));
                    top = top.max(v.abs());
                    v.store(self.b.as_mut_ptr().add(k));
                }
                k += 4;
            }
        }
        std::mem::swap(&mut self.a, &mut self.b);
        self.energy = top.top();
    }

    /// Escribe la textura de pendientes. Falso si no hay nada que mostrar.
    pub fn draw(&mut self) -> bool {
        if !self.on {
            return false;
        }
        let k2 = 0.5 / CELL * 1.6 * 127.0;
        for j in 1..W - 1 {
            for i in 1..W - 1 {
                let k = j * W + i;
                let (gx, gz) = (self.a[k + 1] - self.a[k - 1], self.a[k + W] - self.a[k - W]);
                self.bytes[k * 2] = (gx * k2 + 128.0).clamp(0.0, 255.0) as u8;
                self.bytes[k * 2 + 1] = (gz * k2 + 128.0).clamp(0.0, 255.0) as u8;
            }
        }
        true
    }

    pub fn calm(&self) -> bool {
        self.energy < 2.0e-4
    }
}

/// Lado de un bloque de la simulación, para quien arme la ventana desde afuera.
pub const BLOCK: usize = TILE;

#[cfg(test)]
mod tests {
    use super::*;

    fn pool() -> Sim {
        let n = 128;
        let mut s = Sim::new(n, 0.5, vec![0.0; n * n]);
        for k in 0..n * n { s.h[k] = 2.0; s.eta[k] = 2.0; }
        s
    }

    #[test]
    fn un_golpe_hace_un_anillo_redondo_que_se_apaga() {
        let s = pool();
        let mut r = Ripples::new();
        r.follow(&s, [32.0, 6.0, 32.0], [0.0, -1.0, 0.01]);
        r.wet(&s);
        let c = (32.0, 32.0);
        r.add(c.0, c.1, 0.3, 0.05);
        for _ in 0..120 { r.step(&s, 1.0 / 60.0); }
        let at = |x: f32, z: f32| r.a[((z / CELL) as i32 - r.oz) as usize * W + ((x / CELL) as i32 - r.ox) as usize].abs();
        let ring = |ux: f32, uz: f32| {
            let (mut best, mut d) = (0.0f32, 0.0f32);
            for q in 4..80 { let l = q as f32 * 0.1; let v = at(c.0 + ux * l, c.1 + uz * l); if v > best { best = v; d = l; } }
            d
        };
        let d = std::f32::consts::FRAC_1_SQRT_2;
        let (a, b) = (ring(1.0, 0.0), ring(d, d));
        assert!((a - b).abs() < 0.35 && a > 1.5 && a < 3.6, "eje {a} diagonal {b}");
        for _ in 0..1500 { r.step(&s, 1.0 / 60.0); }
        assert!(r.calm(), "sigue vivo: {}", r.energy);
    }
}
