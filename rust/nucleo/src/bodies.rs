//! Lo que toca el agua y lo que el agua toca: barcos, bombas y piedras.
//! Corren en el mismo hilo y al mismo paso que la simulación, así que el barco
//! empuja el agua de verdad y la estela, las olas y el remolino salen solos.

use crate::ground::Rock;
use crate::sim::{Params, Sim, G, TILE};

pub const BOMB: u8 = 0;
pub const STONE: u8 = 1;
pub const MAX_BOATS: usize = 6;

/// Algo cayendo: bomba o piedra.
#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub id: i32,
    pub kind: u8,
    pub p: [f32; 3],
    pub v: [f32; 3],
    /// Radio de la piedra o tamaño de la bomba.
    pub r: f32,
    pub fuse: f32,
    pub wet: bool,
    pub squash: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Boat {
    pub id: i32,
    pub p: [f32; 3],
    pub v: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    wy: f32,
    wp: f32,
    wr: f32,
    pub len: f32,
    pub beam: f32,
    /// Calado en reposo.
    pub draft: f32,
    /// -1..1
    pub throttle: f32,
    pub rudder: f32,
    /// Cuánto del casco está en el agua, 0..1.
    pub afloat: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    /// Explosión en el aire o en tierra seca.
    Blast,
    /// Explosión en el agua; `b` = profundidad.
    WaterBlast,
    Splash,
    /// Una piedra se asentó.
    Landed,
    /// Piedra volada por una bomba (id).
    RockGone,
    /// Se cayó al fondo, se perdió o salió del mapa.
    Lost,
}

#[derive(Clone, Copy, Debug)]
pub struct Event {
    pub what: What,
    pub id: i32,
    pub p: [f32; 3],
    /// Tamaño.
    pub a: f32,
    pub b: f32,
}

#[derive(Default)]
pub struct Bodies {
    pub shots: Vec<Shot>,
    pub boats: Vec<Boat>,
    pub events: Vec<Event>,
}

impl Sim {
    fn cell_of(&self, x: f32, z: f32) -> Option<usize> {
        let (i, j) = ((x / self.dx) as i32, (z / self.dx) as i32);
        let m = self.n as i32;
        if x < 0.0 || z < 0.0 || i < 5 || j < 5 || i >= m - 5 || j >= m - 5 {
            return None;
        }
        Some(j as usize * self.n + i as usize)
    }

    /// Nivel (agua o suelo) y profundidad en un punto.
    pub fn level_at(&self, x: f32, z: f32) -> (f32, f32) {
        let e = self.bilinear(&self.eta, x, z);
        let h = self.bilinear(&self.h, x, z);
        (e, h)
    }

    /// Dónde pega un rayo contra el agua o el suelo; devuelve también la profundidad.
    pub fn pick(&self, o: [f32; 3], d: [f32; 3]) -> Option<([f32; 3], f32)> {
        let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1.0e-6);
        let d = [d[0] / l, d[1] / l, d[2] / l];
        let size = self.n as f32 * self.dx;
        let (mut t, mut prev) = (0.0f32, 0.0f32);
        let at = |t: f32| [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t];
        while t < 1500.0 {
            let p = at(t);
            let inside = p[0] > 0.0 && p[2] > 0.0 && p[0] < size && p[2] < size;
            let gap = if inside { p[1] - self.level_at(p[0], p[2]).0 } else { 1.0 };
            if inside && gap <= 0.0 {
                let (mut a, mut b) = (prev, t);
                for _ in 0..12 {
                    let m = 0.5 * (a + b);
                    let q = at(m);
                    if q[1] > self.level_at(q[0], q[2]).0 { a = m } else { b = m }
                }
                let p = at(b);
                return Some((p, self.level_at(p[0], p[2]).1));
            }
            prev = t;
            t += if inside { (gap * 0.4).clamp(0.2, 6.0) } else { 2.0 };
        }
        None
    }

    /// Golpe en el agua: corre agua del centro a un anillo y la empuja hacia afuera.
    /// No crea ni pierde agua.
    pub fn splash(&mut self, x: f32, z: f32, r: f32, power: f32) {
        let n = self.n;
        let m = (r * 2.4 / self.dx).ceil() as i32;
        let (ci, cj) = ((x / self.dx - 0.5).round() as i32, (z / self.dx - 0.5).round() as i32);
        let lo = |c: i32| (c - m).clamp(5, n as i32 - 6) as usize;
        let hi = |c: i32| (c + m).clamp(5, n as i32 - 6) as usize;
        let q = |i: usize, j: usize, ox: f32, oz: f32| {
            let (dx, dz) = ((i as f32 + 0.5 + ox) * self.dx - x, (j as f32 + 0.5 + oz) * self.dx - z);
            let d = (dx * dx + dz * dz).sqrt();
            (dx / d.max(0.05), dz / d.max(0.05), d / r)
        };
        let (i0, i1, j0, j1) = (lo(ci), hi(ci), lo(cj), hi(cj));
        let (mut taken, mut ring) = (0.0f32, 0.0f32);
        let mut edits: Vec<(usize, f32, f32, f32, f32)> = Vec::new();
        for j in j0..=j1 {
            for i in i0..=i1 {
                let k = j * n + i;
                let (_, _, d) = q(i, j, 0.0, 0.0);
                let h = self.h[k];
                let take = if d < 1.0 { h * (power * 0.11).min(0.85) * (1.0 - d * d).powi(2) } else { 0.0 };
                let w = if d > 0.8 && d < 2.2 && h > 0.02 { let e = (d - 1.35) / 0.75; (1.0 - e * e).max(0.0) } else { 0.0 };
                taken += take;
                ring += w;
                let a = q(i, j, 0.5, 0.0);
                let b = q(i, j, 0.0, 0.5);
                let f = |d: f32| power * 1.5 * d * (-1.1 * d * d).exp();
                let wet = (h * 2.5).min(1.0);
                edits.push((k, take, w, a.0 * f(a.2) * wet, b.1 * f(b.2) * wet));
            }
        }
        let share = if ring > 0.0 { taken / ring } else { 0.0 };
        for (k, take, w, du, dv) in edits {
            if ring > 0.0 {
                self.h[k] += w * share - take;
            }
            self.eta[k] = self.z[k] + self.h[k];
            self.u[k] = (self.u[k] + du).clamp(-12.0, 12.0);
            self.v[k] = (self.v[k] + dv).clamp(-12.0, 12.0);
            if self.h[k] > 0.02 {
                let f = (self.foam[k] + (w * 0.9 + take * 2.0) * (power * 0.16).min(1.0)).min(1.0);
                self.foam[k] = f;
                self.foam_n[k] = f;
            }
        }
        self.wake_area(x, z, r * 2.4 + 1.0);
    }

    pub fn throw(&mut self, s: Shot) {
        if self.bodies.shots.len() < 48 {
            self.bodies.shots.push(s);
        }
    }

    pub fn add_boat(&mut self, id: i32, x: f32, z: f32, yaw: f32, len: f32) {
        if self.bodies.boats.len() >= MAX_BOATS {
            let b = self.bodies.boats.remove(0);
            self.bodies.events.push(Event { what: What::Lost, id: b.id, p: b.p, a: 0.0, b: 0.0 });
        }
        let (e, _) = self.level_at(x, z);
        self.bodies.boats.push(Boat {
            id, p: [x, e + 1.2, z], v: [0.0; 3], yaw, pitch: 0.0, roll: 0.0, wy: 0.0, wp: 0.0, wr: 0.0,
            len, beam: len * 0.40, draft: len * 0.085, throttle: 0.0, rudder: 0.0, afloat: 0.0,
        });
    }

    /// Explosión en un punto. `size` 1 = normal.
    pub fn explode(&mut self, p: [f32; 3], size: f32) {
        let (e, h) = self.level_at(p[0], p[2]);
        let g = self.ground_at(p[0], p[2]);
        let r = 3.4 * size;
        let under = (e - p[1]).max(0.0);
        if h > 0.25 {
            // Cuanto más agua tapa la bomba, más agua levanta y menos rompe el fondo.
            self.splash(p[0], p[2], r * (0.9 + (h * 0.16).min(0.5)), 7.5 * size.sqrt());
            self.bodies.events.push(Event { what: What::WaterBlast, id: 0, p: [p[0], e, p[2]], a: size, b: h });
        } else {
            self.bodies.events.push(Event { what: What::Blast, id: 0, p: [p[0], p[1].max(g), p[2]], a: size, b: 0.0 });
        }
        let air = (p[1] - g).max(0.0);
        let q = (1.0 - air / (r * 1.1)).clamp(0.0, 1.0) / (1.0 + under * 0.22);
        if q > 0.08 {
            let gone = self.crater(p[0], p[2], r * (0.55 + 0.45 * q), 1.75 * size * q);
            for id in gone {
                self.bodies.events.push(Event { what: What::RockGone, id, p, a: size, b: 0.0 });
            }
        }
        for b in &mut self.bodies.boats {
            let d = [b.p[0] - p[0], b.p[1] - p[1], b.p[2] - p[2]];
            let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(0.4);
            let f = 16.0 * size * (1.0 - l / (r * 3.6)).max(0.0);
            b.v[0] += d[0] / l * f;
            b.v[2] += d[2] / l * f;
            b.v[1] += f * 0.45;
            let (s, c) = b.yaw.sin_cos();
            b.wr += (d[0] * c - d[2] * s) / l * f * 0.22;
            b.wp -= (d[0] * s + d[2] * c) / l * f * 0.10;
        }
    }

    pub(crate) fn bodies_step(&mut self, p: &Params) {
        if !self.bodies.shots.is_empty() {
            self.shots_step(p.dt);
        }
        if !self.bodies.boats.is_empty() {
            self.boats_step(p.dt);
        }
    }

    fn shots_step(&mut self, dt: f32) {
        let mut shots = std::mem::take(&mut self.bodies.shots);
        let mut k = 0;
        while k < shots.len() {
            let mut s = shots[k];
            let mut keep = true;
            let inside = self.cell_of(s.p[0], s.p[2]).is_some();
            let (e, h) = if inside { self.level_at(s.p[0], s.p[2]) } else { (-1.0e6, 0.0) };
            let g = if inside { self.bilinear(&self.z, s.p[0], s.p[2]) } else { -1.0e6 };
            let in_water = h > 0.15 && s.p[1] < e;
            if in_water && !s.wet {
                s.wet = true;
                let sp = (s.v[0] * s.v[0] + s.v[1] * s.v[1] + s.v[2] * s.v[2]).sqrt();
                let r = if s.kind == STONE { s.r } else { 0.5 * s.r };
                self.splash(s.p[0], s.p[2], (r * 1.5).max(0.9), (sp * 0.24 * r.min(2.0)).min(5.0));
                self.bodies.events.push(Event { what: What::Splash, id: s.id, p: [s.p[0], e, s.p[2]], a: r * sp * 0.12, b: h });
            }
            if in_water {
                let c = self.cell_of(s.p[0], s.p[2]).unwrap();
                let drag = (-3.2 * dt).exp();
                s.v[0] = self.u[c] + (s.v[0] - self.u[c]) * drag;
                s.v[2] = self.v[c] + (s.v[2] - self.v[c]) * drag;
                s.v[1] = s.v[1] * drag - G * 0.62 * dt;
            } else {
                s.v[1] -= G * dt;
            }
            for q in 0..3 {
                s.p[q] += s.v[q] * dt;
            }
            s.fuse -= dt;
            if s.kind == BOMB {
                let floor = s.p[1] <= g + 0.15;
                if floor {
                    s.p[1] = g + 0.15;
                    // En seco explota al tocar; en el agua, al fondo o cuando se acaba la mecha.
                    if !in_water || s.wet {
                        s.fuse = s.fuse.min(if in_water { 0.12 } else { 0.0 });
                    }
                    s.v = [s.v[0] * 0.5, 0.0, s.v[2] * 0.5];
                } else if in_water {
                    s.fuse = s.fuse.min(0.75);
                }
                if s.fuse <= 0.0 && inside {
                    self.explode(s.p, s.r);
                    keep = false;
                }
            } else if inside && s.p[1] <= g + s.r * 0.2 {
                self.add_rock(Rock { x: s.p[0], z: s.p[2], r: s.r, squash: s.squash, id: s.id });
                let gy = self.ground_at(s.p[0], s.p[2]);
                self.bodies.events.push(Event { what: What::Landed, id: s.id, p: [s.p[0], gy, s.p[2]], a: s.r, b: h });
                keep = false;
            }
            if !inside && s.p[1] < -20.0 {
                self.bodies.events.push(Event { what: What::Lost, id: s.id, p: s.p, a: 0.0, b: 0.0 });
                keep = false;
            }
            if keep {
                shots[k] = s;
                k += 1;
            } else {
                shots.swap_remove(k);
            }
        }
        shots.append(&mut self.bodies.shots);
        self.bodies.shots = shots;
    }

    fn boats_step(&mut self, dt: f32) {
        let mut boats = std::mem::take(&mut self.bodies.boats);
        let mut lost = Vec::new();
        for (bi, b) in boats.iter_mut().enumerate() {
            let (sy, cy) = b.yaw.sin_cos();
            // Adelante = (sin yaw, cos yaw); derecha = (cos yaw, -sin yaw).
            let hull = |lx: f32, lz: f32| {
                let e = (lx / (0.5 * b.beam)).powi(2) + (lz / (0.5 * b.len)).powi(4);
                (1.0 - e).max(0.0)
            };
            let peak = b.draft * 1.35;
            let (mut up, mut tp, mut tr, mut wet) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            let (mut gx, mut gz, mut wu, mut wv, mut wn) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
            let mut stern = 0.0f32;
            let mut ground = 0.0f32;
            let mut area = 0.0;
            for a in -2i32..=2 {
                for c in -1i32..=1 {
                    let (lz, lx) = (a as f32 * 0.21 * b.len, c as f32 * 0.32 * b.beam);
                    let w = 0.35 + 0.65 * hull(lx, lz);
                    area += w;
                    let (px, pz) = (b.p[0] + sy * lz + cy * lx, b.p[2] + cy * lz - sy * lx);
                    if self.cell_of(px, pz).is_none() {
                        continue;
                    }
                    let py = b.p[1] - b.pitch * lz - b.roll * lx;
                    let (e, h) = self.level_at(px, pz);
                    let bed = self.bilinear(&self.z, px, pz);
                    let vy = b.v[1] - b.wp * lz - b.wr * lx;
                    if h > 0.06 {
                        // La presión del casco hunde la superficie: se suma lo que hundió.
                        let sub = (e + peak.min(h * 0.7) * hull(lx, lz) - (py - b.draft)).clamp(0.0, b.draft * 3.2);
                        if sub > 0.0 {
                            let f = w * (G * sub / b.draft - 2.6 * vy);
                            up += f;
                            tp -= f * lz;
                            tr -= f * lx;
                            wet += w;
                            let s = 1.2;
                            gx += (self.level_at(px + s, pz).0 - self.level_at(px - s, pz).0) / (2.0 * s) * w;
                            gz += (self.level_at(px, pz + s).0 - self.level_at(px, pz - s).0) / (2.0 * s) * w;
                            wu += self.bilinear(&self.u, px - 0.5 * self.dx, pz) * w;
                            wv += self.bilinear(&self.v, px, pz - 0.5 * self.dx) * w;
                            wn += w;
                            if a == -2 {
                                stern += 0.34;
                            }
                        }
                    }
                    // Quilla en el fondo.
                    let pen = bed - (py - b.draft * 1.05);
                    if pen > 0.0 {
                        let f = w * (G * 9.0 * pen.min(0.6) - 7.0 * vy.min(0.0) - 2.0 * vy);
                        up += f;
                        tp -= f * lz;
                        tr -= f * lx;
                        ground += w;
                    }
                }
            }
            let ia = 1.0 / area;
            b.afloat = wet * ia;
            b.v[1] += (up * ia - G) * dt;
            // Inercia de una caja del tamaño del casco.
            b.wp += tp * ia * 9.0 / (b.len * b.len) * dt;
            b.wr += tr * ia * 9.0 / (b.beam * b.beam) * dt;
            // El peso abajo lo endereza.
            b.wr -= b.roll * 2.0 * dt;
            b.wp -= b.pitch * 0.8 * dt;
            let damp = (-1.7 * dt).exp();
            b.wp *= damp;
            b.wr *= damp;
            let (fx, fz) = (sy, cy);
            if wn > 0.0 {
                let q = 1.0 / wn;
                let f = b.afloat;
                let (cu, cv) = (wu * q, wv * q);
                b.v[0] -= G * (gx * q).clamp(-0.35, 0.35) * 0.8 * f * dt;
                b.v[2] -= G * (gz * q).clamp(-0.35, 0.35) * 0.8 * f * dt;
                let (rx, rz) = (b.v[0] - cu, b.v[2] - cv);
                let along = rx * fx + rz * fz;
                let side = rx * cy - rz * sy;
                let a1 = along * (-(0.16 + 0.085 * along.abs()) * f * dt).exp() - along;
                let s1 = side * (-(1.6 + 0.8 * side.abs()) * f * dt).exp() - side;
                let push = b.throttle * if b.throttle > 0.0 { 4.6 } else { 2.2 } * stern.min(1.0) * dt;
                b.v[0] += fx * (a1 + push) + cy * s1;
                b.v[2] += fz * (a1 + push) - sy * s1;
                // Timón: hace falta chorro de hélice o andar.
                let turn = b.rudder * (along.abs().min(6.0) * 0.30 * along.signum() + b.throttle.max(0.0) * 0.55) * f;
                b.wy += (turn - b.wy) * (2.4 * dt).min(1.0);
                // Se inclina al doblar y levanta la proa al acelerar.
                b.wr += b.wy * along * 0.16 * dt;
                b.wp -= b.throttle * 0.22 * stern * dt;
                if b.afloat > 0.02 {
                    self.hull_on_water(b, along, stern, dt, peak);
                }
            } else {
                b.wy *= damp;
            }
            if ground > 0.0 {
                let k = (-(ground * ia) * 5.0 * dt).exp();
                b.v[0] *= k;
                b.v[2] *= k;
                b.wy *= k;
            }
            for q in 0..3 {
                b.p[q] += b.v[q].clamp(-14.0, 14.0) * dt;
            }
            b.yaw += b.wy * dt;
            b.pitch = (b.pitch + b.wp * dt).clamp(-0.6, 0.6);
            b.roll = (b.roll + b.wr * dt).clamp(-0.8, 0.8);
            // El borde del mapa lo frena.
            let s = self.n as f32 * self.dx;
            for q in [0, 2] {
                let c = b.p[q].clamp(6.0, s - 6.0);
                if c != b.p[q] {
                    b.p[q] = c;
                    b.v[q] = 0.0;
                }
            }
            if b.p[1] < -60.0 || !b.p.iter().all(|v| v.is_finite()) {
                lost.push(bi);
            }
        }
        // Entre barcos se empujan.
        for a in 0..boats.len() {
            for c in a + 1..boats.len() {
                let (dx, dz) = (boats[c].p[0] - boats[a].p[0], boats[c].p[2] - boats[a].p[2]);
                let d = (dx * dx + dz * dz).sqrt().max(0.05);
                let m = 0.36 * (boats[a].len + boats[c].len);
                if d < m {
                    let f = (m - d) * 6.0 * dt;
                    boats[a].v[0] -= dx / d * f;
                    boats[a].v[2] -= dz / d * f;
                    boats[c].v[0] += dx / d * f;
                    boats[c].v[2] += dz / d * f;
                }
            }
        }
        for i in lost.into_iter().rev() {
            let b = boats.remove(i);
            self.bodies.events.push(Event { what: What::Lost, id: b.id, p: [0.0; 3], a: 0.0, b: 0.0 });
        }
        self.bodies.boats = boats;
    }

    /// El casco aprieta la superficie; al moverse, abre la proa y deja estela.
    fn hull_on_water(&mut self, b: &Boat, along: f32, stern: f32, dt: f32, peak: f32) {
        let n = self.n;
        let (sy, cy) = b.yaw.sin_cos();
        let m = (b.len * 0.5 + 1.5) / self.dx;
        let (cx, cz) = (b.p[0] / self.dx - 0.5, b.p[2] / self.dx - 0.5);
        let c = |v: f32| (v as i32).clamp(6, n as i32 - 8) as usize;
        let (i0, i1, j0, j1) = (c(cx - m), c(cx + m), c(cz - m), c(cz + m));
        // Presión en metros de agua en el centro de una celda.
        let press = |i: usize, j: usize| {
            let (dx, dz) = ((i as f32 + 0.5) * self.dx - b.p[0], (j as f32 + 0.5) * self.dx - b.p[2]);
            let (lz, lx) = (dx * sy + dz * cy, dx * cy - dz * sy);
            let e = (lx / (0.5 * b.beam + 0.15)).powi(2) + (lz / (0.5 * b.len + 0.1)).powi(4);
            (1.0 - e).max(0.0) * peak.min(self.h[j * n + i] * 0.7) * b.afloat
        };
        let mut edits = Vec::with_capacity((i1 - i0 + 1) * (j1 - j0 + 1));
        let gdt = G * dt / self.dx;
        let speed = along.abs();
        for j in j0..=j1 {
            for i in i0..=i1 {
                let k = j * n + i;
                let p = press(i, j);
                let (du, dv) = (-gdt * (press(i + 1, j) - p), -gdt * (press(i, j + 1) - p));
                let (dx, dz) = ((i as f32 + 0.5) * self.dx - b.p[0], (j as f32 + 0.5) * self.dx - b.p[2]);
                let (lz, lx) = (dx * sy + dz * cy, dx * cy - dz * sy);
                // Hélice y bigotes de proa.
                let prop = (1.0 - ((lz + b.len * 0.62) / 0.9).powi(2) - (lx / 0.75).powi(2)).max(0.0);
                let bow = (1.0 - ((lz - b.len * 0.28) / (b.len * 0.24)).powi(2)).max(0.0)
                    * (1.0 - ((lx.abs() - b.beam * 0.55) / 0.55).powi(2)).max(0.0);
                let foam = prop * (b.throttle.abs() * 0.7 + speed * 0.09) * stern + bow * ((speed - 1.2) * 0.16).clamp(0.0, 0.7);
                edits.push((k, du, dv, prop * stern * b.throttle, foam));
            }
        }
        for (k, du, dv, jet, foam) in edits {
            let t = k / n / TILE * self.tn + k % n / TILE;
            if !self.run[t] {
                continue;
            }
            self.u[k] += du - sy * jet * 5.0 * dt;
            self.v[k] += dv - cy * jet * 5.0 * dt;
            if foam > 0.0 && self.h[k] > 0.05 {
                let f = (self.foam[k] + foam * 5.0 * dt).min(foam.min(0.9)).max(self.foam[k]);
                self.foam[k] = f;
                self.foam_n[k] = f;
            }
        }
        if speed > 0.08 || b.v[1].abs() > 0.05 || b.throttle != 0.0 {
            self.wake_area(b.p[0], b.p[2], b.len);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pool(depth: f32) -> Sim {
        let n = 128;
        let c = 63.5f32;
        let z = (0..n * n).map(|k| {
            let d = ((k % n) as f32 - c).hypot((k / n) as f32 - c) * 0.5;
            (d - 22.0).max(0.0) * 1.2
        }).collect();
        let mut s = Sim::new(n, 0.5, z);
        for k in 0..n * n {
            s.h[k] = (depth - s.z[k]).max(0.0);
            s.eta[k] = s.z[k] + s.h[k];
            if s.h[k] > 0.0 { s.wake_at(k); }
        }
        s
    }
    fn still() -> Params { Params { seep: 0.0, ..Default::default() } }

    #[test]
    fn el_barco_flota_quieto_en_su_calado() {
        let mut s = pool(3.0);
        s.add_boat(1, 32.0, 32.0, 0.4, 5.0);
        for _ in 0..900 { s.step(&still()); }
        let b = s.bodies.boats[0];
        assert!(b.afloat > 0.9 && b.v[1].abs() < 0.05, "{b:?}");
        assert!((b.p[1] - 3.0).abs() < b.draft && b.pitch.abs() < 0.03 && b.roll.abs() < 0.03, "{b:?}");
    }

    #[test]
    fn el_barco_avanza_y_deja_estela() {
        let mut s = pool(3.0);
        s.add_boat(1, 32.0, 18.0, 0.0, 5.0);
        for _ in 0..120 { s.step(&still()); }
        s.bodies.boats[0].throttle = 1.0;
        for _ in 0..200 { s.step(&still()); }
        let b = s.bodies.boats[0];
        assert!(b.p[2] > 24.0 && (b.p[0] - 32.0).abs() < 1.0, "{b:?}");
        let (mut hi, mut foam) = (0.0f32, 0.0f32);
        for k in 0..s.h.len() {
            if s.h[k] > 1.0 { hi = hi.max(s.eta[k] - 3.0); foam = foam.max(s.foam[k]); }
        }
        assert!(hi > 0.06 && foam > 0.3, "ola {hi} espuma {foam}");
    }

    #[test]
    fn la_bomba_en_el_agua_no_crea_agua_y_hace_olas() {
        let mut s = pool(3.0);
        let v = s.volume();
        s.throw(Shot { id: 1, kind: BOMB, p: [32.0, 12.0, 32.0], v: [0.0; 3], r: 1.0, fuse: 9.0, wet: false, squash: 1.0 });
        let mut hi = 0.0f32;
        for _ in 0..240 {
            s.step(&still());
            hi = hi.max(s.level_at(38.0, 32.0).0 - 3.0);
        }
        assert!(s.bodies.events.iter().any(|e| e.what == What::WaterBlast));
        assert!(hi > 0.2, "ola {hi}");
        assert!((s.volume() - v).abs() / v < 0.002, "{} {v}", s.volume());
        assert!(s.ground_at(32.0, 32.0) < -0.2, "sin cráter en el fondo");
    }

    #[test]
    fn la_bomba_en_seco_hace_crater_y_la_piedra_queda() {
        let mut s = Sim::new(128, 0.5, vec![5.0; 128 * 128]);
        s.throw(Shot { id: 1, kind: BOMB, p: [32.0, 12.0, 32.0], v: [0.0; 3], r: 1.0, fuse: 9.0, wet: false, squash: 1.0 });
        s.throw(Shot { id: 2, kind: STONE, p: [48.0, 12.0, 32.0], v: [0.0; 3], r: 1.5, fuse: 9.0, wet: false, squash: 0.8 });
        for _ in 0..200 { s.step(&still()); }
        assert!(s.ground_at(32.0, 32.0) < 3.8 && s.ground_at(36.6, 32.0) > 5.05);
        assert!(s.rocks.len() == 1 && s.z[64 * 128 + 96] > 5.7 && (s.ground_at(48.0, 32.0) - 5.0).abs() < 0.01);
    }
}
