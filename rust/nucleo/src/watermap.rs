//! Mapa chico del agua para que el suelo y los objetos sepan qué tienen encima:
//! nivel del agua y humedad, un punto cada dos celdas. Va a la placa como media
//! precisión (RG16F), que sí se puede leer suavizada en cualquier celular con GLES3.

use crate::sim::{Sim, TILE};

/// Lo que cuenta como mojado.
const WET: f32 = 0.02;
/// Segundos que tarda en secarse la arena.
const DRY: f32 = 22.0;
const H: usize = TILE / 2;

pub struct WaterMap {
    pub m: usize,
    base: Vec<f32>,
    lev: Vec<f32>,
    damp: Vec<f32>,
    stamp: Vec<u32>,
    drying: Vec<bool>,
    /// Pares de media precisión: nivel y humedad.
    pub bytes: Vec<u8>,
    started: bool,
    /// Por bloque de la simulación: hay agua, o arena que todavía no se secó.
    pub damp_tile: Vec<bool>,
}

/// f32 a media precisión, con redondeo. Alcanza para niveles entre -65000 y 65000.
#[inline(always)]
pub fn half(v: f32) -> u16 {
    let b = v.to_bits();
    let s = ((b >> 16) & 0x8000) as u16;
    let a = b & 0x7FFF_FFFF;
    if a < 0x3880_0000 {
        return s;
    }
    if a >= 0x4780_0000 {
        return s | 0x7BFF;
    }
    s | ((a - 0x3800_0000 + 0x1000) >> 13).min(0x7BFF) as u16
}

pub fn unhalf(h: u16) -> f32 {
    let (s, e, m) = ((h as u32 & 0x8000) << 16, (h as u32 >> 10) & 31, h as u32 & 1023);
    if e == 0 { return 0.0 }
    f32::from_bits(s | ((e + 112) << 23) | (m << 13))
}

impl WaterMap {
    pub fn new(s: &Sim) -> Self {
        let m = s.n / 2;
        let t2 = s.tn * s.tn;
        WaterMap {
            m, base: vec![f32::MIN; m * m], lev: vec![0.0; m * m], damp: vec![0.0; m * m],
            stamp: vec![u32::MAX; t2], drying: vec![false; t2], bytes: vec![0; m * m * 4], started: false, damp_tile: vec![false; t2],
        }
    }

    /// Recalcula solo los bloques que cambiaron. `dt` es el tiempo desde la última vez.
    pub fn update(&mut self, s: &Sim, dt: f32) -> bool {
        let (m, tn, n) = (self.m, s.tn, s.n);
        let all = !self.started;
        self.started = true;
        let mut redo = vec![false; tn * tn];
        let mut any = false;
        for t in 0..tn * tn {
            if !all && self.stamp[t] == s.stamp[t] {
                if self.drying[t] { redo[t] = true; any = true; }
                continue;
            }
            self.stamp[t] = s.stamp[t];
            any = true;
            let (ti, tj) = (t % tn, t / tn);
            for j in tj.saturating_sub(1)..=(tj + 1).min(tn - 1) {
                for i in ti.saturating_sub(1)..=(ti + 1).min(tn - 1) {
                    redo[j * tn + i] = true;
                }
            }
            if !s.wet[t] {
                for j in 0..H {
                    let a = (tj * H + j) * m + ti * H;
                    self.base[a..a + H].fill(f32::MIN);
                }
                continue;
            }
            for j in 0..H {
                for i in 0..H {
                    let (a, b) = (ti * H + i, tj * H + j);
                    let q = b * 2 * n + a * 2;
                    let (mut e, mut c) = (0.0f32, 0.0f32);
                    for k in [q, q + 1, q + n, q + n + 1] {
                        if s.h[k] > WET {
                            e += s.eta[k];
                            c += 1.0;
                        }
                    }
                    self.base[b * m + a] = if c > 0.0 { e / c } else { f32::MIN };
                }
            }
        }
        if !any {
            return false;
        }
        for t in 0..tn * tn {
            if !redo[t] {
                continue;
            }
            let (ti, tj) = (t % tn, t / tn);
            let mut drying = false;
            // Qué puntos mojados hay en el bloque y dos más allá: lo que no tiene agua cerca
            // no paga el promedio.
            let mut wet = [0u32; H + 4];
            for (r, w) in wet.iter_mut().enumerate() {
                let y = tj * H + r;
                if y < 2 || y - 2 >= m { continue; }
                let row = &self.base[(y - 2) * m..(y - 1) * m];
                for x in 0..H + 4 {
                    let c = ti * H + x;
                    if c >= 2 && c - 2 < m && row[c - 2] > f32::MIN { *w |= 1 << x; }
                }
            }
            for j in tj * H..tj * H + H {
                let jj = j - tj * H;
                let near = wet[jj] | wet[jj + 1] | wet[jj + 2] | wet[jj + 3] | wet[jj + 4];
                for i in ti * H..ti * H + H {
                    let k = j * m + i;
                    let b = self.base[k];
                    let d;
                    if b > f32::MIN {
                        self.lev[k] = b;
                        d = 1.0;
                    } else {
                        // Seco: el nivel de al lado sigue por debajo del suelo, para que la
                        // orilla caiga donde el agua corta al terreno y no en un escalón.
                        let q = j * 2 * n + i * 2;
                        let g = 0.25 * (s.ground[q] + s.ground[q + 1] + s.ground[q + n] + s.ground[q + n + 1]);
                        let (mut e, mut c) = (0.0f32, 0.0f32);
                        if near >> (i - ti * H) & 31 != 0 && j >= 2 && i >= 2 && j < m - 2 && i < m - 2 {
                            for (y, wy) in [(0usize, 1.0f32), (1, 4.0), (2, 6.0), (3, 4.0), (4, 1.0)] {
                                let r = (j + y - 2) * m + i - 2;
                                for (x, wx) in [1.0f32, 4.0, 6.0, 4.0, 1.0].iter().enumerate() {
                                    let v = self.base[r + x];
                                    if v > f32::MIN {
                                        e += v * wx * wy;
                                        c += wx * wy;
                                    }
                                }
                            }
                        }
                        self.lev[k] = if c > 0.0 { (e / c).min(g - 0.03) } else { g - 0.8 };
                        d = (self.damp[k] - dt / DRY).max(0.0);
                        drying |= d > 0.0;
                    }
                    self.damp[k] = d;
                    let (a, b) = (half(self.lev[k]).to_le_bytes(), half(d).to_le_bytes());
                    self.bytes[k * 4..k * 4 + 4].copy_from_slice(&[a[0], a[1], b[0], b[1]]);
                }
            }
            self.drying[t] = drying;
            self.damp_tile[t] = drying || s.wet[t];
        }
        true
    }
}

/// Nivel del espejo: el plano de agua que más se ve desde la cámara.
/// Un río en pendiente o una cascada no cuentan: ahí no hay espejo que valga.
#[derive(Default)]
pub struct Mirror {
    /// Nivel elegido y cuánto pesa en la vista. Peso 0 = no hay agua que refleje.
    pub level: f32,
    pub weight: f32,
}

impl Mirror {
    pub fn pick(&mut self, s: &Sim, vis: &[u32], eye: [f32; 3]) {
        const B: usize = 512;
        let mut w = [0.0f32; B];
        let mut e = [0.0f32; B];
        let bin = |y: f32| ((y * 2.0) as isize + 128).clamp(0, B as isize - 1) as usize;
        let ts = TILE as f32 * s.dx;
        for &t in vis {
            let t = t as usize;
            if !s.wet[t] || s.fall.power[t][0] > 0.3 {
                continue;
            }
            let (ti, tj) = (t % s.tn, t / s.tn);
            let (mut lo, mut hi, mut sum, mut c) = (f32::MAX, f32::MIN, 0.0f32, 0.0f32);
            for (a, b) in [(4, 4), (12, 4), (4, 12), (12, 12), (8, 8), (1, 8), (14, 8), (8, 1), (8, 14)] {
                let k = (tj * TILE + b) * s.n + ti * TILE + a;
                if s.h[k] > 0.05 {
                    let y = s.eta[k];
                    lo = lo.min(y);
                    hi = hi.max(y);
                    sum += y;
                    c += 1.0;
                }
            }
            if c == 0.0 || hi - lo > 1.6 {
                continue;
            }
            let y = sum / c;
            if y > eye[1] {
                continue;
            }
            let (dx, dz) = ((ti as f32 + 0.5) * ts - eye[0], (tj as f32 + 0.5) * ts - eye[2]);
            let d2 = dx * dx + dz * dz + (eye[1] - y).powi(2) + 30.0;
            let q = c / (1.0 + (hi - lo) * 3.0) * (eye[1] - y + 1.0) / (d2 * d2.sqrt());
            let b = bin(y);
            w[b] += q;
            e[b] += q * y;
        }
        // Gana la franja de un metro con más agua a la vista.
        let near = |b: usize| (w[b] + w[b + 1] + w[b - 1], e[b] + e[b + 1] + e[b - 1]);
        let (mut best, mut at) = (0.0f32, 1usize);
        let keep = if self.weight > 0.0 { near(bin(self.level).clamp(1, B - 2)).0 } else { 0.0 };
        for b in 1..B - 1 {
            let q = near(b).0;
            if q > best {
                best = q;
                at = b;
            }
        }
        if best <= 0.0 {
            self.weight = 0.0;
            return;
        }
        let (q, y) = if keep > best * 0.6 { near(bin(self.level).clamp(1, B - 2)) } else { near(at) };
        let y = y / q;
        // El vaivén de las olas no mueve el espejo.
        self.level = if self.weight > 0.0 && (y - self.level).abs() < 0.7 { self.level + (y - self.level) * 0.08 } else { y };
        self.weight = q;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Params;

    #[test]
    fn media_precision_va_y_vuelve() {
        for v in [0.0f32, 0.25, 1.0, 5.6, 27.83, 44.1, -3.25, 120.0] {
            assert!((unhalf(half(v)) - v).abs() <= v.abs() * 0.0006 + 1.0e-4, "{v}");
        }
    }

    #[test]
    fn el_mapa_da_el_nivel_y_la_orilla_queda_bajo_el_suelo() {
        let n = 64;
        let z: Vec<f32> = (0..n * n).map(|k| (((k % n) as f32 - 31.5).abs() * 0.2) + 10.0).collect();
        let mut s = Sim::new(n, 0.5, z.clone());
        for k in 0..n * n {
            s.h[k] = (12.0 - z[k]).max(0.0);
            s.eta[k] = z[k] + s.h[k];
        }
        for t in 0..s.tn * s.tn { s.wet[t] = true; }
        let mut w = WaterMap::new(&s);
        assert!(w.update(&s, 0.0));
        let c = 16 * 32 + 16;
        assert!((w.lev[c] - 12.0).abs() < 1.0e-3 && w.damp[c] == 1.0);
        for i in 3..29 {
            let k = 16 * 32 + i;
            let g = z[32 * n + i * 2];
            if g > 12.2 { assert!(w.lev[k] < g, "{i}: {} {g}", w.lev[k]); }
        }
        // Se va el agua: la arena queda húmeda un rato y después se seca.
        for k in 0..n * n { s.h[k] = 0.0; }
        s.restamp_all();
        w.update(&s, 1.0);
        assert!(w.damp[c] > 0.9);
        for _ in 0..30 { w.update(&s, 1.0); }
        assert_eq!(w.damp[c], 0.0);
        assert!(!w.update(&s, 1.0), "seco y quieto no tiene que costar nada");
        let _ = Params::default();
    }
}
