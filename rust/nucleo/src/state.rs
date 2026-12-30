//! Guardar y cargar el agua: nivel, corriente y espuma en media precisión, solo de
//! los bloques mojados. El suelo cavado no va acá: es del juego.

use crate::sim::{Sim, TILE};
use crate::watermap::{half, unhalf};

const MAGIC: &[u8; 4] = b"CAU1";

impl Sim {
    pub fn save(&self) -> Vec<u8> {
        let mut o = Vec::new();
        o.extend_from_slice(MAGIC);
        o.extend_from_slice(&(self.n as u32).to_le_bytes());
        o.extend_from_slice(&self.sea.level.to_le_bytes());
        o.extend_from_slice(&self.sea.time.to_le_bytes());
        for t in 0..self.tn * self.tn {
            if !self.wet[t] {
                continue;
            }
            o.extend_from_slice(&(t as u32).to_le_bytes());
            for j in 0..TILE {
                let a = (t / self.tn * TILE + j) * self.n + t % self.tn * TILE;
                for f in [&self.h, &self.u, &self.v] {
                    for v in &f[a..a + TILE] {
                        o.extend_from_slice(&half(*v).to_le_bytes());
                    }
                }
                o.extend(self.foam[a..a + TILE].iter().map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8));
            }
        }
        o
    }

    /// Falso si los datos no son de un mapa de este tamaño; en ese caso no toca nada.
    pub fn load(&mut self, b: &[u8]) -> bool {
        const ROW: usize = TILE * 7;
        let tile = 4 + ROW * TILE;
        let u32at = |k: usize| u32::from_le_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]]);
        if b.len() < 16 || &b[..4] != MAGIC || u32at(4) as usize != self.n || (b.len() - 16) % tile != 0 {
            return false;
        }
        if b[16..].chunks_exact(tile).any(|q| u32::from_le_bytes([q[0], q[1], q[2], q[3]]) as usize >= self.tn * self.tn) {
            return false;
        }
        let springs = std::mem::take(&mut self.springs);
        self.clear();
        self.springs = springs;
        self.sea.level = f32::from_bits(u32at(8));
        self.sea.time = f32::from_bits(u32at(12));
        for q in b[16..].chunks_exact(tile) {
            let t = u32::from_le_bytes([q[0], q[1], q[2], q[3]]) as usize;
            for (j, r) in q[4..].chunks_exact(ROW).enumerate() {
                let a = (t / self.tn * TILE + j) * self.n + t % self.tn * TILE;
                let at = |k: usize| unhalf(u16::from_le_bytes([r[k * 2], r[k * 2 + 1]]));
                for i in 0..TILE {
                    let k = a + i;
                    self.h[k] = at(i).max(0.0);
                    self.eta[k] = self.z[k] + self.h[k];
                    self.u[k] = at(TILE + i);
                    self.v[k] = at(TILE * 2 + i);
                    self.foam[k] = r[TILE * 6 + i] as f32 / 255.0;
                }
            }
            self.wet[t] = true;
            self.awake[t] = true;
        }
        self.restamp_all();
        true
    }
}

#[cfg(test)]
mod tests {
    use crate::sim::*;

    #[test]
    fn guardar_y_cargar_deja_la_misma_agua() {
        let n = 64;
        let z: Vec<f32> = (0..n * n).map(|k| (((k % n) as f32 - 31.5).powi(2) + ((k / n) as f32 - 31.5).powi(2)) * 0.004).collect();
        let mut a = Sim::new(n, 0.5, z.clone());
        a.add_spring(16.0, 16.0, 2.0);
        for _ in 0..400 { a.step(&Params::default()); }
        let b = a.save();
        let mut c = Sim::new(n, 0.5, z);
        assert!(c.load(&b));
        assert!((a.volume() - c.volume()).abs() / a.volume() < 0.001);
        for _ in 0..60 { c.step(&Params::default()); }
        assert!(c.h.iter().all(|v| v.is_finite()));
        assert!(!c.load(&b[..40]) && !c.load(b"nada de nada sirve"));
    }
}
