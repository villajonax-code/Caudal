//! Entrega a GDScript el valle de prueba: mallas del terreno por bloques,
//! piedras y árboles. No hace falta para usar el agua en otro proyecto.

use caudal_nucleo::demo::{generate, outside, World, DX, N, SEA, SUN};
use godot::classes::mesh::ArrayType;
use godot::prelude::*;

#[derive(GodotClass)]
#[class(init, base=RefCounted)]
struct CaudalValley {
    base: Base<RefCounted>,
    w: Option<World>,
}

#[godot_api]
impl CaudalValley {
    /// Se puede llamar desde otro hilo.
    #[func]
    fn generate(&mut self) {
        self.w = Some(generate());
    }
    #[func]
    fn size(&self) -> i64 {
        N as i64
    }
    #[func]
    fn cell(&self) -> f32 {
        DX
    }
    #[func]
    fn bed(&self) -> PackedFloat32Array {
        PackedFloat32Array::from(self.w.as_ref().unwrap().bed.as_slice())
    }
    #[func]
    fn ground(&self) -> PackedFloat32Array {
        PackedFloat32Array::from(self.w.as_ref().unwrap().ground.as_slice())
    }
    #[func]
    fn light(&self) -> PackedFloat32Array {
        PackedFloat32Array::from(self.w.as_ref().unwrap().light.as_slice())
    }

    /// RGBA8 por celda: roca, pasto, arena y luz.
    #[func]
    fn colors(&self) -> PackedByteArray {
        PackedByteArray::from(self.w.as_ref().unwrap().splat.concat())
    }
    #[func]
    fn hardness(&self) -> PackedFloat32Array {
        PackedFloat32Array::from(self.w.as_ref().unwrap().hard.as_slice())
    }
    #[func]
    fn sun(&self) -> Vector3 {
        Vector3::new(SUN[0], SUN[1], SUN[2])
    }
    #[func]
    fn sea_level(&self) -> f32 {
        SEA
    }

    /// Mar de afuera del mapa, hasta el horizonte, a la altura 0. Usa el mismo shader
    /// que el agua simulada y las mismas olas que entran por el borde.
    #[func]
    fn ocean(&self, deep: bool) -> VarArray {
        let w = self.w.as_ref().unwrap();
        // Donde termina la malla del agua simulada.
        let s = (N as f32 - 0.5) * DX;
        let mut g: Vec<f32> = Vec::new();
        for k in 0..40 {
            g.push(96.0 + (s - 96.0) * k as f32 / 40.0);
        }
        let (mut d, mut st) = (0.0f32, 2.0f32);
        while d < 1150.0 {
            g.push(s + d);
            d += st;
            st *= 1.13;
        }
        let m = g.len();
        let (mut v, mut c, mut uv, mut uv2, mut ix) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::<i32>::new());
        for &z in &g {
            for &x in &g {
                let inside = x < s && z < s;
                let deep = if inside { 0.0 } else { SEA - outside(w, x, z).0 };
                v.push(Vector3::new(x, 0.0, z));
                c.push(Color::from_rgba(0.5, 0.5, 0.0, 0.92));
                uv.push(Vector2::ZERO);
                uv2.push(Vector2::new(deep.clamp(-1.0, 9.0), 0.0));
            }
        }
        for j in 0..m - 1 {
            for i in 0..m - 1 {
                if g[i] < s && g[j] < s {
                    continue;
                }
                let a = (j * m + i) as i32;
                let (b, d, e) = (a + 1, a + m as i32, a + m as i32 + 1);
                if [a, b, d, e].iter().all(|k| uv2[*k as usize].x < 0.0) {
                    continue;
                }
                // Donde no se ve el fondo va aparte, opaco.
                if [a, b, d, e].iter().all(|k| uv2[*k as usize].x > 4.2) != deep {
                    continue;
                }
                ix.extend_from_slice(&[a, b, d, b, e, d]);
            }
        }
        // Faldón contra el borde: si las olas de los dos lados difieren unos centímetros,
        // en la ranura se ve agua y no el fondo.
        let e = g.iter().position(|q| *q == s).unwrap();
        for side in 0..if deep { 0 } else { 2 } {
            for i in 0..e {
                let q = |i: usize| if side == 0 { e * m + i } else { i * m + e };
                let (a, b) = (q(i), q(i + 1));
                if uv2[a].x < 0.0 && uv2[b].x < 0.0 {
                    continue;
                }
                let o = v.len() as i32;
                for k in [a, b] {
                    // Entra por debajo de la malla simulada.
                    let w = if side == 0 { Vector3::new(0.0, -0.5, -5.0) } else { Vector3::new(-5.0, -0.5, 0.0) };
                    v.push(v[k] + w);
                    c.push(c[k]);
                    uv.push(uv[k]);
                    uv2.push(uv2[k]);
                }
                ix.extend_from_slice(&[a as i32, b as i32, o, b as i32, o + 1, o]);
            }
        }
        let mut a = VarArray::new();
        a.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
        a.set(ArrayType::VERTEX.ord() as usize, &PackedVector3Array::from(v).to_variant());
        a.set(ArrayType::COLOR.ord() as usize, &PackedColorArray::from(c).to_variant());
        a.set(ArrayType::TEX_UV.ord() as usize, &PackedVector2Array::from(uv).to_variant());
        a.set(ArrayType::TEX_UV2.ord() as usize, &PackedVector2Array::from(uv2).to_variant());
        a.set(ArrayType::INDEX.ord() as usize, &PackedInt32Array::from(ix).to_variant());
        a
    }

    /// Cerros de afuera del mapa, una sola malla gruesa.
    #[func]
    fn surroundings(&self) -> VarArray {
        let w = self.w.as_ref().unwrap();
        let s = N as f32 * DX;
        // Líneas de grilla: finas pegadas al borde, cada vez más anchas.
        let mut g: Vec<f32> = Vec::new();
        for d in [640.0f32, 520.0, 420.0, 340.0, 270.0, 210.0, 160.0, 120.0, 86.0, 58.0, 36.0, 20.0, 9.0] {
            g.push(-d);
        }
        for k in 0..=128 {
            // El anillo entra 2 m por debajo del mapa: no queda ranura en la unión.
            g.push((k as f32 * s / 128.0).clamp(2.0, s - 2.0));
        }
        for d in [9.0f32, 20.0, 36.0, 58.0, 86.0, 120.0, 160.0, 210.0, 270.0, 340.0, 420.0, 520.0, 640.0] {
            g.push(s + d);
        }
        let m = g.len();
        let (mut v, mut c, mut ix) = (Vec::new(), Vec::new(), Vec::<i32>::new());
        for &z in &g {
            for &x in &g {
                let (h, sp) = outside(w, x, z);
                let e = 6.0;
                let (gx, gz) = ((outside(w, x + e, z).0 - h) / e, (outside(w, x, z + e).0 - h) / e);
                let l = 1.0 / (gx * gx + gz * gz + 1.0).sqrt();
                let lam = ((-gx * SUN[0] + SUN[1] - gz * SUN[2]) * l).max(0.0);
                let inside = x > 0.0 && z > 0.0 && x < s && z < s;
                let edge = x >= 2.0 && z >= 2.0 && x <= s - 2.0 && z <= s - 2.0;
                let inside = inside && x > 2.0 && z > 2.0 && x < s - 2.0 && z < s - 2.0;
                v.push(Vector3::new(x, if inside { h - 30.0 } else if edge { h - 0.9 } else { h }, z));
                let away = ((x - x.clamp(0.0, s)).powi(2) + (z - z.clamp(0.0, s)).powi(2)).sqrt();
                let t = (away / 12.0).min(1.0);
                let l = self.lit(x.clamp(1.0, s - 1.0), z.clamp(1.0, s - 1.0));
                c.push(Color::from_rgba(sp[0], sp[1], sp[2], l + ((0.24 + 0.72 * lam).min(1.0) - l) * t));
            }
        }
        for j in 0..m - 1 {
            for i in 0..m - 1 {
                let hole = g[i] >= 2.0 && g[i + 1] <= s - 2.0 && g[j] >= 2.0 && g[j + 1] <= s - 2.0;
                if !hole {
                    let a = (j * m + i) as i32;
                    let (b, d, e) = (a + 1, a + m as i32, a + m as i32 + 1);
                    ix.extend_from_slice(&[a, b, d, b, e, d]);
                }
            }
        }
        let mut a = VarArray::new();
        a.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
        a.set(ArrayType::VERTEX.ord() as usize, &PackedVector3Array::from(v).to_variant());
        a.set(ArrayType::COLOR.ord() as usize, &PackedColorArray::from(c).to_variant());
        a.set(ArrayType::INDEX.ord() as usize, &PackedInt32Array::from(ix).to_variant());
        a
    }

    /// Filas de 8: x, y, z, radio, achatado, giro, tipo, luz.
    #[func]
    fn rocks(&self) -> PackedFloat32Array {
        let w = self.w.as_ref().unwrap();
        let mut o = Vec::new();
        for r in &w.rocks {
            o.extend_from_slice(&[r.x, r.y, r.z, r.r, r.squash, r.yaw, r.kind as f32, self.lit(r.x, r.z)]);
        }
        PackedFloat32Array::from(o)
    }

    /// Filas de 8: x, y, z, escala, giro, tipo (1 = pino), tono, luz.
    #[func]
    fn trees(&self) -> PackedFloat32Array {
        let w = self.w.as_ref().unwrap();
        let mut o = Vec::new();
        for t in &w.trees {
            o.extend_from_slice(&[t.x, t.y, t.z, t.s, t.yaw, t.kind as f32, t.tint, self.lit(t.x, t.z)]);
        }
        PackedFloat32Array::from(o)
    }

    /// Bosque ralo de afuera del mapa, para que no termine en un cuadrado. Mismas filas que `trees`.
    #[func]
    fn far_trees(&self) -> PackedFloat32Array {
        use caudal_nucleo::demo::{coast, fbm};
        let w = self.w.as_ref().unwrap();
        let s = N as f32 * DX;
        let mut seed = 77u32;
        let mut rnd = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / 16_777_216.0
        };
        let mut o = Vec::new();
        for _ in 0..5200 {
            let (x, z) = (-190.0 + rnd() * (s + 380.0), -190.0 + rnd() * (s + 380.0));
            let d = ((x - x.clamp(0.0, s)).powi(2) + (z - z.clamp(0.0, s)).powi(2)).sqrt();
            let (r, sc, yaw, tint) = (rnd(), rnd(), rnd() * 6.28, rnd());
            if d < 2.0 || coast(x, z) < 12.0 {
                continue;
            }
            let dens = (fbm(x * 0.03, z * 0.03, 3, 301) * 1.6 + 0.45).clamp(0.05, 1.0) * (1.0 - d / 190.0).max(0.0).powf(1.4);
            if r > dens * 0.42 {
                continue;
            }
            let h = outside(w, x, z).0;
            let slope = (outside(w, x + 2.0, z).0 - h).abs().max((outside(w, x, z + 2.0).0 - h).abs()) * 0.5;
            if slope > 0.6 {
                continue;
            }
            let pine = h > 34.0 || fbm(x * 0.02, z * 0.02, 2, 777) > 0.05;
            o.extend_from_slice(&[x, h - 0.4, z, 0.8 + 0.7 * sc, yaw, pine as u8 as f32, tint, 0.62]);
        }
        PackedFloat32Array::from(o)
    }

    fn lit(&self, x: f32, z: f32) -> f32 {
        caudal_nucleo::demo::sample(&self.w.as_ref().unwrap().light, x, z)
    }
}
