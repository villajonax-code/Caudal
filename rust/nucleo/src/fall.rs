//! Caídas. El agua de una cascada es la misma de la simulación: acá solo se
//! calcula cuánto se despega de la pared. Cada celda recuerda, llevado por la
//! corriente, con qué velocidad saltó el agua en el borde, cuánto bajó y cuánto
//! avanzó la pared; con eso sale el arco de tiro libre y la malla se corre esa
//! distancia. Donde cae, bate la poza: olas y espuma de verdad, no un adorno.

use crate::sim::{Sim, G, TILE};

/// Lo más que se despega de la pared, m.
const REACH: f32 = 3.2;
const HITS: usize = 96;

#[derive(Default)]
pub struct Falls {
    /// Corrimiento horizontal de la superficie.
    pub ox: Vec<f32>,
    pub oz: Vec<f32>,
    /// Bajada y avance desde el borde, y velocidad con la que saltó.
    drop: Vec<f32>,
    run: Vec<f32>,
    sx: Vec<f32>,
    sz: Vec<f32>,
    /// Bloque con suelo empinado.
    pub steep: Vec<bool>,
    /// Bloque con algo de caída dibujada.
    pub on: Vec<bool>,
    /// Potencia de la caída por bloque (m3/s por metro de salto) y su centro.
    pub power: Vec<[f32; 4]>,
    /// Puntos donde el agua que cae pega en la poza: x, y, z y fuerza. Se renuevan solos.
    pub hits: Vec<[f32; 4]>,
    hits_n: Vec<[f32; 4]>,
}

impl Falls {
    pub fn new(n: usize, tn: usize, z: &[f32]) -> Self {
        let f = || vec![0.0f32; n * n];
        let mut s = Falls {
            ox: f(), oz: f(), drop: f(), run: f(), sx: f(), sz: f(),
            steep: vec![false; tn * tn], on: vec![false; tn * tn], power: vec![[0.0; 4]; tn * tn],
            hits: Vec::with_capacity(HITS), hits_n: Vec::with_capacity(HITS),
        };
        for t in 0..tn * tn {
            s.steep[t] = is_steep(z, n, tn, t);
        }
        s
    }

    pub fn clear(&mut self) {
        for f in [&mut self.ox, &mut self.oz, &mut self.drop, &mut self.run, &mut self.sx, &mut self.sz] {
            f.fill(0.0);
        }
        self.on.fill(false);
        self.power.fill([0.0; 4]);
        self.hits.clear();
    }
}

pub(crate) fn is_steep(z: &[f32], n: usize, tn: usize, t: usize) -> bool {
    let (ti, tj) = (t % tn, t / tn);
    for j in tj * TILE..(tj * TILE + TILE).min(n - 1) {
        for i in ti * TILE..(ti * TILE + TILE).min(n - 1) {
            let k = j * n + i;
            if (z[k + 1] - z[k]).abs() > 0.42 || (z[k + n] - z[k]).abs() > 0.42 {
                return true;
            }
        }
    }
    false
}

#[inline]
fn sst(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Sim {
    pub(crate) fn falls_pass(&mut self, dt: f32) {
        let (n, tn, dx) = (self.n, self.tn, self.dx);
        let mut f = std::mem::take(&mut self.fall);
        f.hits_n.clear();
        let time = self.step_count as f32 / 60.0;
        for q in 0..self.list.len() {
            let t = self.list[q] as usize;
            let (ti, tj) = (t % tn, t / tn);
            let mut near = false;
            for j in tj.saturating_sub(1)..=(tj + 1).min(tn - 1) {
                for i in ti.saturating_sub(1)..=(ti + 1).min(tn - 1) {
                    near |= f.steep[j * tn + i];
                }
            }
            if !near && !f.on[t] {
                continue;
            }
            let mut pw = [0.0f32; 4];
            let mut any = false;
            for j in (tj * TILE).max(5)..(tj * TILE + TILE).min(n - 5) {
                for i in (ti * TILE).max(5)..(ti * TILE + TILE).min(n - 5) {
                    let k = j * n + i;
                    let h = self.h[k];
                    if h < 0.012 {
                        f.ox[k] *= 0.8;
                        f.oz[k] *= 0.8;
                        f.drop[k] = 0.0;
                        f.run[k] = 0.0;
                        f.sx[k] = 0.0;
                        f.sz[k] = 0.0;
                        any |= f.ox[k].abs() + f.oz[k].abs() > 0.01;
                        continue;
                    }
                    let (u, v) = (0.5 * (self.u[k] + self.u[k - 1]), 0.5 * (self.v[k] + self.v[k - n]));
                    // Agua que no cae ni viene de caer: casi todas las celdas salen por acá.
                    let e = &self.eta;
                    let still = |g: &[f32]| g[k] == 0.0 && g[k - 1] + g[k + 1] + g[k - n] + g[k + n] == 0.0;
                    if (e[k + 1] - e[k - 1]).abs().max((e[k + n] - e[k - n]).abs()) < 0.55 * dx
                        && f.ox[k].abs() + f.oz[k].abs() < 0.004 && still(&f.drop)
                        && f.ox[k - 1].abs() + f.ox[k + 1].abs() + f.oz[k - n].abs() + f.oz[k + n].abs() < 0.01 {
                        f.ox[k] = 0.0;
                        f.oz[k] = 0.0;
                        f.run[k] = 0.0;
                        f.sx[k] = u;
                        f.sz[k] = v;
                        continue;
                    }
                    let sp = (u * u + v * v).sqrt();
                    if sp < 0.15 {
                        f.ox[k] *= 0.9;
                        f.oz[k] *= 0.9;
                        f.drop[k] = 0.0;
                        f.run[k] = 0.0;
                        any |= f.ox[k].abs() + f.oz[k].abs() > 0.01;
                        continue;
                    }
                    let (dx1, dz1) = (u / sp, v / sp);
                    // Una celda aguas arriba, con interpolación.
                    let (px, pz) = (i as f32 - dx1, j as f32 - dz1);
                    let (a, b) = (px.floor(), pz.floor());
                    let (fx, fz) = (px - a, pz - b);
                    let q = b as usize * n + a as usize;
                    let w = [(1.0 - fx) * (1.0 - fz), fx * (1.0 - fz), (1.0 - fx) * fz, fx * fz];
                    let up = |g: &[f32]| g[q] * w[0] + g[q + 1] * w[1] + g[q + n] * w[2] + g[q + n + 1] * w[3];
                    let bed_drop = up(&self.eta) - self.eta[k];
                    let (l0, r0) = (up(&f.drop), up(&f.run));
                    // Una repisa chica a mitad de camino no corta la caída: el agua viene
                    // en el aire y sigue de largo.
                    let (qx, qz) = ((i as f32 + dx1 * 1.6).round() as usize, (j as f32 + dz1 * 1.6).round() as usize);
                    let ahead = (self.eta[k] - self.eta[qz * n + qx]) / (1.6 * dx);
                    let fallw = sst(0.62, 1.05, (bed_drop / dx).max(if r0 > 0.0 { ahead.min(l0 * 1.2) } else { 0.0 }));
                    let (mut tx, mut tz);
                    if fallw > 0.0 {
                        // Velocidad de despegue: la del borde, recordada.
                        let keep = if f.run[k] + r0 > 0.0 { sst(0.0, 0.25, l0) } else { 0.0 };
                        let (sx, sz) = (up(&f.sx), up(&f.sz));
                        f.sx[k] = u + (sx - u) * keep;
                        f.sz[k] = v + (sz - v) * keep;
                        // Sin avance en el aire, lo que trae es el eco de una caída anterior.
                        let l0 = if r0 > 0.0 { l0 } else { 0.0 };
                        f.drop[k] = (l0 + bed_drop.max(0.0)) * fallw;
                        f.run[k] = (r0 + dx) * fallw;
                        let s = (f.sx[k] * f.sx[k] + f.sz[k] * f.sz[k]).sqrt().max(1.0e-3);
                        let o = (s * (2.0 * f.drop[k] / G).sqrt() - f.run[k]).clamp(0.0, REACH);
                        tx = f.sx[k] / s * o;
                        tz = f.sz[k] / s * o;
                        let p = h * sp * bed_drop;
                        pw[0] += p;
                        pw[1] += p * i as f32;
                        pw[2] += p * j as f32;
                        pw[3] += p * self.eta[k];
                    } else {
                        f.sx[k] = u;
                        f.sz[k] = v;
                        // El golpe sigue batiendo un par de metros antes de apagarse.
                        f.drop[k] = if l0 > 0.5 { l0 * 0.74 } else { 0.0 };
                        f.run[k] = 0.0;
                        // Al pie la malla vuelve a su lugar de a poco: se aprieta, nunca se pliega.
                        tx = up(&f.ox);
                        tz = up(&f.oz);
                        let o = (tx * tx + tz * tz).sqrt();
                        let c = if o > 1.0e-3 { (1.0 - 0.45 * dx / o).max(0.0) } else { 0.0 };
                        tx *= c;
                        tz *= c;
                    }
                    f.ox[k] += 0.38 * (tx - f.ox[k]);
                    f.oz[k] += 0.38 * (tz - f.oz[k]);
                    any |= f.ox[k].abs() + f.oz[k].abs() > 0.01;
                    // El golpe: donde venía cayendo y encuentra agua honda.
                    let hit = l0 * (1.0 - fallw);
                    if hit > 0.6 && h > 0.3 {
                        let a = hit.sqrt().min(3.5);
                        // Si hay más golpes que lugar, se saltean parejo.
                        if f.hits_n.len() < HITS && (k + self.step_count as usize) % 3 == 0 {
                            // La lámina está corrida: las gotas nacen donde se la ve pegar.
                            let (hx, hz) = (up(&f.ox) + dx1 * 0.4, up(&f.oz) + dz1 * 0.4);
                            f.hits_n.push([(i as f32 + 0.5) * dx + hx, self.eta[k], (j as f32 + 0.5) * dx + hz, a]);
                        }
                        let ph = (i * 7 + j * 13) as f32;
                        let s1 = (time * 6.1 + ph * 1.7).sin() + (time * 9.7 + ph * 0.61).sin();
                        let s2 = (time * 7.3 + ph * 2.3).sin() + (time * 8.9 + ph * 0.37).sin();
                        self.u[k] += a * 0.16 * s1;
                        self.v[k] += a * 0.16 * s2;
                        let g = (self.foam[k] + a * 5.0 * dt).min(1.0);
                        self.foam[k] = g;
                        self.foam_n[k] = g;
                    } else if f.drop[k] > 1.0 {
                        let g = (self.foam[k] + (f.drop[k] - 1.0).min(8.0) * 0.10 * dt).min(0.55).max(self.foam[k]);
                        self.foam[k] = g;
                        self.foam_n[k] = g;
                    }
                }
            }
            f.on[t] = any;
            if pw[0] > 0.0 {
                let c = 1.0 / pw[0];
                f.power[t] = [pw[0] * dx, (pw[1] * c + 0.5) * dx, pw[3] * c, (pw[2] * c + 0.5) * dx];
            } else {
                f.power[t] = [0.0; 4];
            }
        }
        std::mem::swap(&mut f.hits, &mut f.hits_n);
        self.fall = f;
    }
}
