//! Terreno por bloques que se puede cavar. Cada bloque se dibuja con el detalle que
//! pide la distancia y sus bordes usan los puntos del vecino más grueso: sin ranuras
//! ni faldones a la vista. Cuando el suelo cambia, sube solo los bloques tocados.

use caudal_nucleo::sim::TILE;
use godot::classes::mesh::{ArrayFormat, ArrayType, PrimitiveType};
use godot::classes::rendering_server::ShadowCastingSetting;
use godot::classes::{ArrayMesh, INode3D, Material, Node3D, RenderingServer};
use godot::prelude::*;

/// Celdas por lado de bloque.
const C: usize = 64;
/// Copia gruesa para el reflejo: celdas por lado y por paso.
const PC: usize = 128;
const PS: usize = 4;

struct Chunk {
    inst: Rid,
    mesh: Gd<ArrayMesh>,
    lod: u8,
    /// Detalle propio y de los cuatro vecinos con el que se armó.
    built: [u8; 5],
    dirty: bool,
    /// 0 = completo, 1 = seco, 2 = lejos.
    look: u8,
}

struct Proxy {
    inst: Rid,
    mesh: Gd<ArrayMesh>,
    dirty: bool,
}

#[derive(GodotClass)]
#[class(base=Node3D)]
pub struct CaudalTerrain {
    base: Base<Node3D>,
    /// Escala las distancias de detalle.
    #[export]
    detail: f32,
    /// Capas de visibilidad de una copia gruesa del suelo, solo para el reflejo. 0 = no hay.
    #[export]
    mirror_layers: u32,
    proxies: Vec<Proxy>,
    n: usize,
    dx: f32,
    sun: Vector3,
    ground: Vec<f32>,
    ground0: Vec<f32>,
    /// Roca, pasto, arena y luz horneada, como vinieron y como están.
    col0: Vec<[u8; 4]>,
    col: Vec<[u8; 4]>,
    chunks: Vec<Chunk>,
    material: Option<Gd<Material>>,
    dry: Option<Gd<Material>>,
    far: Option<Gd<Material>>,
    /// A partir de esta distancia un bloque seco usa el material de lejos.
    #[export]
    far_distance: f32,
    damp: Vec<bool>,
}

#[godot_api]
impl INode3D for CaudalTerrain {
    fn init(base: Base<Node3D>) -> Self {
        CaudalTerrain {
            base, detail: 1.0, mirror_layers: 0, proxies: Vec::new(), n: 0, dx: 1.0, sun: Vector3::new(-0.62, 0.55, 0.56).normalized(),
            ground: Vec::new(), ground0: Vec::new(), col0: Vec::new(), col: Vec::new(), chunks: Vec::new(), material: None, dry: None, far: None, far_distance: 135.0, damp: Vec::new(),
        }
    }
    fn process(&mut self, _dt: f64) {
        self.refresh();
    }
    fn exit_tree(&mut self) {
        self.free_all();
    }
}

impl Drop for CaudalTerrain {
    fn drop(&mut self) {
        self.free_all();
    }
}

fn sst(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[godot_api]
impl CaudalTerrain {
    /// `heights`: n*n alturas al centro de cada celda (n múltiplo de 64). `colors`: RGBA8 por
    /// celda, los pesos de roca, pasto y arena y la luz horneada.
    #[func]
    fn setup(&mut self, heights: PackedFloat32Array, colors: PackedByteArray, n: i64, cell: f32, sun: Vector3) -> bool {
        let n = n as usize;
        if n < C || n % C != 0 || heights.len() != n * n || colors.len() != n * n * 4 {
            godot_error!("CaudalTerrain.setup: hacen falta n*n alturas y colores, con n múltiplo de 64");
            return false;
        }
        self.free_all();
        self.n = n;
        self.dx = cell;
        self.sun = sun.normalized_or_zero();
        self.ground = heights.to_vec();
        self.ground0 = self.ground.clone();
        self.col0 = colors.as_slice().chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect();
        self.col = self.col0.clone();
        let world = self.base().get_world_3d().unwrap();
        let xf = self.base().get_global_transform();
        let mut rs = RenderingServer::singleton();
        let m = n / C;
        for j in 0..m {
            for i in 0..m {
                let mesh = ArrayMesh::new_gd();
                let inst = rs.instance_create();
                rs.instance_set_scenario(inst, world.get_scenario());
                rs.instance_set_base(inst, mesh.get_rid());
                rs.instance_set_transform(inst, xf);
                rs.instance_geometry_set_cast_shadows_setting(inst, ShadowCastingSetting::OFF);
                let (mut lo, mut hi) = (f32::MAX, f32::MIN);
                for b in j * C..((j + 1) * C + 1).min(n) {
                    for a in i * C..((i + 1) * C + 1).min(n) {
                        lo = lo.min(self.ground[b * n + a]);
                        hi = hi.max(self.ground[b * n + a]);
                    }
                }
                let s = C as f32 * cell;
                // Con lugar para cavar y levantar.
                rs.instance_set_custom_aabb(inst, Aabb::new(Vector3::new(i as f32 * s, lo - 6.0, j as f32 * s), Vector3::new(s, hi - lo + 12.0, s)));
                if let Some(m) = &self.material {
                    rs.instance_geometry_set_material_override(inst, m.get_rid());
                }
                self.chunks.push(Chunk { inst, mesh, lod: 3, built: [255; 5], dirty: true, look: 0 });
            }
        }
        true
    }

    #[func]
    fn set_material(&mut self, m: Option<Gd<Material>>) {
        self.material = m;
        let rid = self.material.as_ref().map(|m| m.get_rid()).unwrap_or(Rid::Invalid);
        let mut rs = RenderingServer::singleton();
        for c in &mut self.chunks {
            c.look = 0;
            rs.instance_geometry_set_material_override(c.inst, rid);
        }
        // La copia del reflejo se rearma con el material que toque.
        for p in self.proxies.drain(..) {
            rs.free_rid(p.inst);
        }
    }

    /// Material para los bloques sin agua ni arena mojada. Opcional.
    #[func]
    fn set_dry_material(&mut self, m: Option<Gd<Material>>) {
        self.dry = m;
    }

    /// Material para los bloques secos y lejanos. Opcional.
    #[func]
    fn set_far_material(&mut self, m: Option<Gd<Material>>) {
        self.far = m;
    }

    fn free_all(&mut self) {
        let mut rs = RenderingServer::singleton();
        for p in self.proxies.drain(..) {
            rs.free_rid(p.inst);
        }
        for c in self.chunks.drain(..) {
            rs.free_rid(c.inst);
        }
    }

    /// Alturas nuevas de bloques de 16x16 celdas.
    pub fn patch(&mut self, list: &[(u32, Vec<f32>)]) {
        let n = self.n;
        let tn = n / TILE;
        for (t, v) in list {
            let (ti, tj) = (*t as usize % tn, *t as usize / tn);
            for j in 0..TILE {
                let a = (tj * TILE + j) * n + ti * TILE;
                self.ground[a..a + TILE].copy_from_slice(&v[j * TILE..j * TILE + TILE]);
            }
        }
        let m = n / C;
        for (t, _) in list {
            let (ti, tj) = (*t as usize % tn, *t as usize / tn);
            if let Some(p) = self.proxies.get_mut(tj * TILE / PC * n.div_ceil(PC) + ti * TILE / PC) {
                p.dirty = true;
            }
            let (x0, z0) = (ti * TILE, tj * TILE);
            self.relight(x0.saturating_sub(1), (x0 + TILE + 1).min(n), z0.saturating_sub(1), (z0 + TILE + 1).min(n));
            // La fila que comparte con el bloque anterior también cambia.
            for cj in [z0.saturating_sub(1) / C, (z0 + TILE).min(n - 1) / C] {
                for ci in [x0.saturating_sub(1) / C, (x0 + TILE).min(n - 1) / C] {
                    self.chunks[cj * m + ci].dirty = true;
                }
            }
        }
    }

    /// Luz y material donde el suelo se movió: tierra removida, y roca si es hondo.
    fn relight(&mut self, x0: usize, x1: usize, z0: usize, z1: usize) {
        let n = self.n;
        let i2 = 0.5 / self.dx;
        for j in z0.max(1)..z1.min(n - 1) {
            for i in x0.max(1)..x1.min(n - 1) {
                let k = j * n + i;
                let dz = self.ground[k] - self.ground0[k];
                let near = dz.abs() + (self.ground[k + 1] - self.ground0[k + 1]).abs() + (self.ground[k + n] - self.ground0[k + n]).abs()
                    + (self.ground[k - 1] - self.ground0[k - 1]).abs() + (self.ground[k - n] - self.ground0[k - n]).abs();
                if near < 0.004 {
                    self.col[k] = self.col0[k];
                    continue;
                }
                let lam = |g: &[f32]| {
                    let (gx, gz) = ((g[k + 1] - g[k - 1]) * i2, (g[k + n] - g[k - n]) * i2);
                    ((-gx * self.sun.x + self.sun.y - gz * self.sun.z) / (gx * gx + gz * gz + 1.0).sqrt()).max(0.0)
                };
                let (l0, l1) = (lam(&self.ground0), lam(&self.ground));
                let c0 = self.col0[k];
                let light = c0[3] as f32 / 255.0;
                // Cuánto sol le llegaba: lo que no es sombra ajena se mantiene.
                let open = if l0 > 0.12 { ((light - 0.24) / (0.74 * l0)).clamp(0.0, 1.0) } else { 0.7 };
                let l = (light + 0.74 * open * (l1 - l0) + (dz * 0.055).clamp(-0.16, 0.05)).clamp(0.10, 1.0);
                let a = sst(0.02, 0.45, dz.abs());
                let deep = sst(1.6, 3.4, -dz) * 0.8;
                let mix = |p: u8, q: f32| (p as f32 + (q * 255.0 - p as f32) * a) as u8;
                let r0 = c0[0] as f32 / 255.0;
                let rock = (r0 * 0.7).max(deep);
                self.col[k] = [mix(c0[0], rock), mix(c0[1], 0.0), mix(c0[2], 1.0 - rock), (l * 255.0) as u8];
            }
        }
    }

    fn refresh(&mut self) {
        if self.chunks.is_empty() {
            return;
        }
        self.mirror();
        let Some(cam) = self.base().get_viewport().and_then(|v| v.get_camera_3d()) else { return };
        let eye = self.base().get_global_transform().affine_inverse() * cam.get_global_transform().origin;
        let m = self.n / C;
        let s = C as f32 * self.dx;
        let d = self.detail.max(0.1);
        let lim = [44.0 * d, 92.0 * d, 190.0 * d];
        for j in 0..m {
            for i in 0..m {
                let near = |a: f32, k: usize| a - a.clamp(k as f32 * s, (k + 1) as f32 * s);
                let (dx, dz) = (near(eye.x, i), near(eye.z, j));
                let g = self.ground[(j * C + C / 2) * self.n + i * C + C / 2];
                let dy = (eye.y - g).abs() - 8.0;
                let q = (dx * dx + dz * dz + dy.max(0.0).powi(2)).sqrt();
                let c = &mut self.chunks[j * m + i];
                let want = lim.iter().filter(|v| q > **v).count() as u8;
                let wet = self.damp.is_empty() || self.damp[j * m + i];
                let look = if wet || self.dry.is_none() { 0 } else if self.far.is_some() && q > self.far_distance { 2 } else { 1 };
                if look != c.look {
                    c.look = look;
                    let r = match look { 1 => &self.dry, 2 => &self.far, _ => &self.material };
                    RenderingServer::singleton().instance_geometry_set_material_override(c.inst, r.as_ref().map(|m| m.get_rid()).unwrap_or(Rid::Invalid));
                }
                // Margen para no ir y venir entre dos detalles.
                if want > c.lod && q > lim[c.lod as usize] * 1.08 || want < c.lod {
                    c.lod = want;
                }
            }
        }
        for j in 0..m {
            for i in 0..m {
                let me = self.chunks[j * m + i].lod;
                let nb = |a: i32, b: i32| {
                    let (x, z) = (i as i32 + a, j as i32 + b);
                    if x < 0 || z < 0 || x >= m as i32 || z >= m as i32 { me } else { self.chunks[z as usize * m + x as usize].lod.max(me) }
                };
                let want = [me, nb(-1, 0), nb(1, 0), nb(0, -1), nb(0, 1)];
                let c = &self.chunks[j * m + i];
                if c.built != want {
                    self.build(i, j, want);
                } else if c.dirty {
                    self.update(i, j);
                }
            }
        }
    }

    /// Bloques de la simulación con agua o húmedos. El que toca el borde moja también al de al lado.
    pub fn set_damp(&mut self, tiles: &[bool]) {
        let m = self.n / C;
        let tn = self.n / TILE;
        if m == 0 || tiles.len() != tn * tn {
            return;
        }
        self.damp.clear();
        self.damp.resize(m * m, false);
        let q = (C / TILE) as i32;
        for j in 0..tn as i32 {
            for i in 0..tn as i32 {
                if tiles[(j * tn as i32 + i) as usize] {
                    for (a, b) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
                        let (x, z) = ((i + a).clamp(0, tn as i32 - 1) / q, (j + b).clamp(0, tn as i32 - 1) / q);
                        self.damp[z as usize * m + x as usize] = true;
                    }
                }
            }
        }
    }

    /// Copia de 2 m por paso que solo ve la cámara del espejo. Se rehace de a un bloque.
    fn mirror(&mut self) {
        let mut rs = RenderingServer::singleton();
        if self.mirror_layers == 0 {
            for p in self.proxies.drain(..) {
                rs.free_rid(p.inst);
            }
            return;
        }
        let m = self.n.div_ceil(PC);
        if self.proxies.is_empty() {
            let Some(world) = self.base().get_world_3d() else { return };
            let xf = self.base().get_global_transform();
            for _ in 0..m * m {
                let mesh = ArrayMesh::new_gd();
                let inst = rs.instance_create();
                rs.instance_set_scenario(inst, world.get_scenario());
                rs.instance_set_base(inst, mesh.get_rid());
                rs.instance_set_transform(inst, xf);
                rs.instance_set_layer_mask(inst, self.mirror_layers);
                rs.instance_geometry_set_cast_shadows_setting(inst, ShadowCastingSetting::OFF);
                if let Some(m) = self.dry.as_ref().or(self.material.as_ref()) {
                    rs.instance_geometry_set_material_override(inst, m.get_rid());
                }
                self.proxies.push(Proxy { inst, mesh, dirty: true });
            }
            for q in 0..m * m {
                self.build_proxy(q % m, q / m);
            }
        } else if let Some(q) = self.proxies.iter().position(|p| p.dirty) {
            self.build_proxy(q % m, q / m);
        }
    }

    fn build_proxy(&mut self, ci: usize, cj: usize) {
        let q = PC / PS;
        let side = q + 1;
        let (mut v, mut c, mut ix) = (Vec::with_capacity(side * side), Vec::with_capacity(side * side), Vec::with_capacity(q * q * 6));
        for j in 0..side {
            for i in 0..side {
                let (a, b) = (ci * PC + i * PS, cj * PC + j * PS);
                let k = self.node(a, b);
                let p = self.at(a, b, k);
                v.push(Vector3::new(p[0], p[1], p[2]));
                let w = self.col[k];
                c.push(Color::from_rgba8(w[0], w[1], w[2], w[3]));
                if i < q && j < q {
                    let a = (j * side + i) as i32;
                    let (b, d, e) = (a + 1, a + side as i32, a + side as i32 + 1);
                    ix.extend_from_slice(&[a, b, d, b, e, d]);
                }
            }
        }
        let mut a = VarArray::new();
        a.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
        a.set(ArrayType::VERTEX.ord() as usize, &PackedVector3Array::from(v).to_variant());
        a.set(ArrayType::COLOR.ord() as usize, &PackedColorArray::from(c).to_variant());
        a.set(ArrayType::INDEX.ord() as usize, &PackedInt32Array::from(ix).to_variant());
        let m = self.n.div_ceil(PC);
        let p = &mut self.proxies[cj * m + ci];
        p.mesh.clear_surfaces();
        p.mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &a);
        p.dirty = false;
    }

    fn node(&self, i: usize, j: usize) -> usize {
        j.min(self.n - 1) * self.n + i.min(self.n - 1)
    }

    fn update(&mut self, ci: usize, cj: usize) {
        let m = self.n / C;
        let st = 1usize << self.chunks[cj * m + ci].built[0];
        let side = C / st + 1;
        let mut v = Vec::with_capacity(side * side * 3);
        let mut c = Vec::with_capacity(side * side * 4);
        for j in 0..side {
            for i in 0..side {
                let (a, b) = (ci * C + i * st, cj * C + j * st);
                let k = self.node(a, b);
                v.extend_from_slice(&self.at(a, b, k));
                c.extend_from_slice(&self.col[k]);
            }
        }
        let ch = &mut self.chunks[cj * m + ci];
        ch.dirty = false;
        let rid = ch.mesh.get_rid();
        let mut rs = RenderingServer::singleton();
        let bytes = unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, v.len() * 4) };
        rs.mesh_surface_update_vertex_region(rid, 0, 0, &PackedByteArray::from(bytes));
        rs.mesh_surface_update_attribute_region(rid, 0, 0, &PackedByteArray::from(c));
    }

    #[inline]
    fn at(&self, a: usize, b: usize, k: usize) -> [f32; 3] {
        let e = self.n - 1;
        [(a.min(e) as f32 + 0.5) * self.dx, self.ground[k], (b.min(e) as f32 + 0.5) * self.dx]
    }

    fn build(&mut self, ci: usize, cj: usize, want: [u8; 5]) {
        let m = self.n / C;
        let st = 1usize << want[0];
        let q = C / st;
        let side = q + 1;
        let mut v = Vec::with_capacity(side * side);
        let mut c = Vec::with_capacity(side * side);
        for j in 0..side {
            for i in 0..side {
                let (a, b) = (ci * C + i * st, cj * C + j * st);
                let k = self.node(a, b);
                let p = self.at(a, b, k);
                v.push(Vector3::new(p[0], p[1], p[2]));
                let w = self.col[k];
                c.push(Color::from_rgba8(w[0], w[1], w[2], w[3]));
            }
        }
        // Salto de cada borde, en pasos propios.
        let e: Vec<usize> = (1..5).map(|k| 1usize << (want[k] - want[0])).collect();
        let snap = |i: usize, j: usize| -> i32 {
            let (mut a, mut b) = (i, j);
            if i == 0 { b = b / e[0] * e[0] }
            if i == q { b = b / e[1] * e[1] }
            if j == 0 { a = a / e[2] * e[2] }
            if j == q { a = a / e[3] * e[3] }
            (b * side + a) as i32
        };
        let mut ix = Vec::with_capacity(q * q * 6);
        for j in 0..q {
            for i in 0..q {
                let (a, b, d, f) = (snap(i, j), snap(i + 1, j), snap(i, j + 1), snap(i + 1, j + 1));
                if a != b && b != d && a != d { ix.extend_from_slice(&[a, b, d]) }
                if b != f && f != d && b != d { ix.extend_from_slice(&[b, f, d]) }
            }
        }
        let mut a = VarArray::new();
        a.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
        a.set(ArrayType::VERTEX.ord() as usize, &PackedVector3Array::from(v).to_variant());
        a.set(ArrayType::COLOR.ord() as usize, &PackedColorArray::from(c).to_variant());
        a.set(ArrayType::INDEX.ord() as usize, &PackedInt32Array::from(ix).to_variant());
        let ch = &mut self.chunks[cj * m + ci];
        ch.mesh.clear_surfaces();
        ch.mesh.add_surface_from_arrays_ex(PrimitiveType::TRIANGLES, &a).flags(ArrayFormat::FLAG_USE_DYNAMIC_UPDATE).done();
        ch.built = want;
        ch.dirty = false;
    }
}
