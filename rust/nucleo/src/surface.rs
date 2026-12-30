//! Arma la malla del agua a partir de la simulación.
//!
//! - Una sola superficie continua: nodos en el centro de cada celda, más finos
//!   cerca de la cámara y más gruesos lejos, cosidos entre niveles.
//! - El borde no son celdas: es la curva de profundidad cero de un campo
//!   suavizado, así que avanza de forma continua y redondeada.
//! - Todo viaja en atributos de vértice. No se lee ninguna textura en el
//!   vértice ni texturas flotantes, que en varios celulares salen en negro.

use crate::sim::{Sim, TILE};
use crate::simd::F4;

/// Película que todavía no se dibuja como agua.
const FILM: f32 = 0.018;
/// Profundidad desde la que una celda cuenta como mojada del todo.
const FULL: f32 = 0.07;
/// Grosor redondeado del borde.
const LIP: f32 = 0.05;
pub const PAGE_VERTS: usize = 8192;
pub const PAGE_INDEX: usize = 3 * 2 * 9000;
pub const ATTR_STRIDE: usize = 20;

#[derive(Default, Clone)]
pub struct Page {
    pub pos: Vec<f32>,
    /// COLOR rgba8 (normal x, normal z, espuma, luz) + UV (corriente) + UV2 (profundidad, cambio)
    pub attr: Vec<u8>,
    pub idx: Vec<u16>,
    pub kind: u8,
}

/// Tipo de página: cada una puede llevar su material, y así nadie paga lo que no usa.
pub const CALM: u8 = 0;
pub const FALL: u8 = 1;
/// Tan honda que no se ve el fondo: se dibuja opaca y tapa lo de abajo sin sombrearlo.
pub const DEEP: u8 = 2;

#[derive(Default, Clone)]
pub struct Frame {
    pub pages: Vec<Page>,
    pub used: usize,
    pub verts: usize,
    pub tris: usize,
    pub tiles: usize,
    pub extra: Extra,
}

/// Lo que acompaña a la malla cuando se pide: mapa de nivel, ondas finas, gotas y espejo.
/// Vacío = sin cambios.
#[derive(Default, Clone)]
pub struct Extra {
    pub map: Vec<u8>,
    pub ripple: Vec<u8>,
    /// Esquina x, z, lado y fuerza de las ondas finas.
    pub ripple_area: [f32; 4],
    pub drops: Vec<f32>,
    /// Nivel del espejo y su peso (0 = nada que reflejar).
    pub mirror: [f32; 2],
    /// Bloques de agua a la vista: centro x, z y alturas extremas.
    pub tiles: Vec<[f32; 4]>,
    /// Bloques con agua o húmedos, junto con `map`.
    pub damp: Vec<bool>,
}

#[derive(Clone, Copy, Debug)]
pub struct View {
    pub eye: [f32; 3],
    /// Planos del frustum: normal hacia afuera, d. Punto afuera si n.p > d.
    pub planes: [[f32; 4]; 6],
    pub use_planes: bool,
    /// Distancias de cambio de detalle: 0,25 m / 0,5 m / 1 m / 2 m.
    pub lod: [f32; 3],
}

impl Default for View {
    fn default() -> Self {
        View { eye: [0.0; 3], planes: [[0.0; 4]; 6], use_planes: false, lod: [16.0, 48.0, 120.0] }
    }
}

pub struct Surface {
    n: usize,
    tn: usize,
    dx: f32,
    /// Luz horneada del suelo, 0..1.
    pub light: Vec<f32>,
    /// Corrimiento de las caídas, ya suavizado y pegado a la pared en los costados.
    ox: Vec<f32>,
    oz: Vec<f32>,
    fall_was: Vec<bool>,
    /// Profundidad con signo y nivel, sin suavizar y suavizados.
    d0: Vec<f32>,
    e0: Vec<f32>,
    ds: Vec<f32>,
    es: Vec<f32>,
    /// Superficie final en los nodos.
    y: Vec<f32>,
    stamp_a: Vec<u32>,
    stamp_b: Vec<u32>,
    near: Vec<bool>,
    lods: Vec<i8>,
    map: Vec<i32>,
    /// Memoria de trabajo de `emit`, para no limpiarla en cada bloque.
    scratch: Option<Box<Scratch>>,
    /// Tiempo acumulado: niveles y campos / emisión.
    pub prof: [f64; 3],
    /// Bloques con agua a la vista en la última malla.
    pub vis: Vec<u32>,
    /// Hondura desde la que un bloque entero va en páginas opacas. 0 = nunca.
    pub opaque: f32,
    open: [usize; 3],
}

struct Scratch {
    nodes: [V; 17 * 17],
    vs: [V; 33 * 33],
}

const NIL: V = V { y: 0.0, ox: 0.0, oz: 0.0, d: -1.0, nx: 0.0, nz: 0.0, u: 0.0, v: 0.0, foam: 0.0, light: 1.0, dh: 0.0 };

#[derive(Clone, Copy)]
struct V {
    y: f32,
    ox: f32,
    oz: f32,
    d: f32,
    nx: f32,
    nz: f32,
    u: f32,
    v: f32,
    foam: f32,
    light: f32,
    dh: f32,
}

impl V {
    fn mix(a: &V, b: &V, t: f32) -> V {
        let m = |x: f32, y: f32| x + (y - x) * t;
        V {
            y: m(a.y, b.y), ox: m(a.ox, b.ox), oz: m(a.oz, b.oz), d: m(a.d, b.d), nx: m(a.nx, b.nx), nz: m(a.nz, b.nz),
            u: m(a.u, b.u), v: m(a.v, b.v), foam: m(a.foam, b.foam), light: m(a.light, b.light), dh: m(a.dh, b.dh),
        }
    }
}

#[inline(always)]
fn sst(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Altura de la superficie: en lo playo copia el suelo con un borde redondo,
/// en lo hondo es el nivel del agua.
#[inline(always)]
fn compose(d: f32, e: f32, z: f32) -> f32 {
    let lip = LIP * (1.0 - 1.0 / (1.0 + d.max(0.0) * (1.0 / (LIP * 0.6))));
    let thin = z + if d > 0.0 { d } else { 2.0 * d };
    let w = sst(0.05, 0.32, d);
    thin + (e - thin) * w + lip
}

impl Surface {
    pub fn new(sim: &Sim, light: Vec<f32>) -> Self {
        let n = sim.n;
        let f = || vec![0.0f32; n * n];
        let t2 = sim.tn * sim.tn;
        Surface {
            n, tn: sim.tn, dx: sim.dx,
            light: if light.len() == n * n { light } else { vec![1.0; n * n] },
            ox: f(), oz: f(), fall_was: vec![false; t2],
            d0: vec![-FILM; n * n], e0: sim.z.to_vec(), ds: f(), es: f(), y: f(),
            stamp_a: vec![u32::MAX; t2], stamp_b: vec![u32::MAX; t2],
            near: vec![false; t2],
            lods: vec![-1; t2],
            map: vec![-1; 33 * 33],
            scratch: Some(Box::new(Scratch { nodes: [NIL; 17 * 17], vs: [NIL; 33 * 33] })),
            prof: [0.0; 3],
            vis: Vec::with_capacity(256),
            opaque: 0.0,
            open: [usize::MAX; 3],
        }
    }

    pub fn invalidate(&mut self) {
        self.stamp_a.fill(u32::MAX);
        self.stamp_b.fill(u32::MAX);
    }

    /// Paso A: profundidad con signo. En celdas secas pegadas al agua extiende el
    /// nivel vecino por debajo del suelo, para que la orilla salga del cruce real.
    fn pass_a(&mut self, s: &Sim, t: usize) {
        let n = self.n;
        let (ti, tj) = (t % self.tn, t / self.tn);
        let c = |v: usize| v.clamp(4, n - 4);
        let (h_, z_, e_): (&[f32], &[f32], &[f32]) = (&s.h, &s.z, &s.eta);
        for j in c(tj * TILE)..c(tj * TILE + TILE) {
            for i in c(ti * TILE)..c(ti * TILE + TILE) {
                let k = j * n + i;
                let h = h_[k];
                let z = s.ground[k];
                let rock = z_[k] - z;
                if h >= FULL && (rock < 0.03 || h > 0.2) {
                    self.d0[k] = h + rock;
                    self.e0[k] = e_[k];
                    continue;
                }
                let (mut a, mut b) = (0.0f32, 0.0f32);
                // Seco y sin agua alrededor: lo más común, y no hay nada que calcular.
                let up = &h_[k - n - 1..k - n + 2];
                let mid = &h_[k - 1..k + 2];
                let dn = &h_[k + n - 1..k + n + 2];
                if up[0] + up[1] + up[2] + mid[0] + mid[1] + mid[2] + dn[0] + dn[1] + dn[2] <= FILM {
                    self.d0[k] = -FILM;
                    self.e0[k] = z - FILM;
                    continue;
                }
                for (q, w) in [(k - 1, 1.0f32), (k + 1, 1.0), (k - n, 1.0), (k + n, 1.0),
                    (k - n - 1, 0.6), (k - n + 1, 0.6), (k + n - 1, 0.6), (k + n + 1, 0.6)] {
                    let ww = w * (h_[q] - FILM).clamp(0.0, FULL);
                    a += ww * e_[q];
                    b += ww;
                }
                if rock >= 0.03 {
                    let d = if b > 1.0e-5 { (a / b - z).clamp(-1.6, 4.0) } else { -FILM };
                    self.d0[k] = d;
                    self.e0[k] = z + d;
                    continue;
                }
                let mut d = h - FILM;
                if b > 1.0e-5 {
                    let lev = (a / b - z).clamp(-1.6, d);
                    let w = h * (1.0 / FULL);
                    d = lev + (d - lev) * w;
                }
                // Continuo hasta h = FULL.
                d += FILM * h * (1.0 / FULL);
                self.d0[k] = d;
                self.e0[k] = z + d;
            }
        }
        self.frame(t, 0);
        self.stamp_a[t] = s.stamp[t];
    }

    /// El marco del mapa repite la última celda calculada: el agua llega lisa hasta el borde.
    fn frame(&mut self, t: usize, which: u8) {
        let n = self.n;
        let (ti, tj) = (t % self.tn, t / self.tn);
        if ti > 0 && tj > 0 && ti < self.tn - 1 && tj < self.tn - 1 {
            return;
        }
        let e = |v: usize| v.clamp(4, n - 5);
        for j in tj * TILE..tj * TILE + TILE {
            for i in ti * TILE..ti * TILE + TILE {
                let (k, q) = (j * n + i, e(j) * n + e(i));
                if k != q {
                    if which == 0 {
                        self.d0[k] = self.d0[q];
                        self.e0[k] = self.e0[q];
                    } else {
                        self.ds[k] = self.ds[q];
                        self.es[k] = self.es[q];
                        self.y[k] = self.y[q];
                    }
                }
            }
        }
    }

    /// Paso B: suaviza (núcleo 1-2-1) y compone la superficie.
    fn pass_b(&mut self, s: &Sim, t: usize) {
        let n = self.n;
        let (ti, tj) = (t % self.tn, t / self.tn);
        let c = |v: usize| v.clamp(4, n - 4);
        let (x0, x1) = (c(ti * TILE), c(ti * TILE + TILE));
        for j in c(tj * TILE)..c(tj * TILE + TILE) {
            let a = j * n;
            for (src, dst) in [(&self.d0, &mut self.ds), (&self.e0, &mut self.es)] {
                for k in (a + x0..a + x1).step_by(4) {
                    // El marco de 4 celdas deja siempre vecinos adentro del arreglo.
                    unsafe {
                        let at = |o: usize| F4::load(src.as_ptr().add(o));
                        let diag = at(k - n - 1) + at(k - n + 1) + at(k + n - 1) + at(k + n + 1);
                        let side = at(k - n) + at(k + n) + at(k - 1) + at(k + 1);
                        (diag * F4::of(0.0625) + side * F4::of(0.125) + at(k) * F4::of(0.25)).store(dst.as_mut_ptr().add(k));
                    }
                }
            }
            for k in a + x0..a + x1 {
                self.y[k] = compose(self.ds[k], self.es[k], s.ground[k]);
            }
        }
        self.frame(t, 1);
        // Caídas: en los costados, donde se acaba el agua, la lámina vuelve a la pared.
        // Así cierra con bordes redondos y no queda hueco atrás.
        if s.fall.on[t] || self.fall_was[t] {
            self.fall_was[t] = s.fall.on[t];
            for j in c(tj * TILE)..c(tj * TILE + TILE) {
                for k in j * n + x0..j * n + x1 {
                    let sm = |f: &[f32]| 0.25 * f[k] + 0.125 * (f[k - 1] + f[k + 1] + f[k - n] + f[k + n])
                        + 0.0625 * (f[k - n - 1] + f[k - n + 1] + f[k + n - 1] + f[k + n + 1]);
                    let w = sst(0.0, 0.16, self.ds[k]);
                    self.ox[k] = sm(&s.fall.ox) * w;
                    self.oz[k] = sm(&s.fall.oz) * w;
                }
            }
        }
        self.stamp_b[t] = s.stamp[t];
    }

    /// Nodo de la grilla completa.
    #[inline(always)]
    fn node(&self, s: &Sim, i: usize, j: usize) -> V {
        let n = self.n;
        let (i, j) = (i.clamp(4, n - 5), j.clamp(4, n - 5));
        let k = j * n + i;
        let y = self.y[k];
        // Los vecinos secos que suben por la barranca no inclinan la superficie.
        let nb = |q: usize| if self.ds[q] < 0.0 { self.y[q].min(y) } else { self.y[q] };
        let i2 = 0.5 / self.dx;
        let gx = (nb(k + 1) - nb(k - 1)) * i2;
        let gz = (nb(k + n) - nb(k - n)) * i2;
        let (mut nx, mut ny, mut nz) = (-gx, 1.0, -gz);
        let (ox, oz) = (self.ox[k], self.oz[k]);
        if ox != 0.0 || oz != 0.0 {
            // Normal de la superficie corrida: producto de las dos tangentes.
            let (ax, az) = ((self.ox[k + 1] - self.ox[k - 1]) * i2, (self.oz[k + 1] - self.oz[k - 1]) * i2);
            let (bx, bz) = ((self.ox[k + n] - self.ox[k - n]) * i2, (self.oz[k + n] - self.oz[k - n]) * i2);
            let (t1, t2) = ([1.0 + ax, gx, az], [bx, gz, 1.0 + bz]);
            nx = t2[1] * t1[2] - t2[2] * t1[1];
            ny = (t2[2] * t1[0] - t2[0] * t1[2]).max(0.02);
            nz = t2[0] * t1[1] - t2[1] * t1[0];
        }
        let il = 1.0 / (nx * nx + nz * nz + ny * ny).sqrt();
        V {
            y,
            ox,
            oz,
            d: y - s.ground[k],
            nx: nx * il,
            nz: nz * il,
            u: 0.5 * (s.u[k] + s.u[k - 1]),
            v: 0.5 * (s.v[k] + s.v[k - n]),
            foam: s.foam[k],
            light: self.light[k],
            dh: s.dhdt[k],
        }
    }

    /// Punto medio entre nodos ya calculados, con interpolación cúbica de profundidad y nivel.
    fn half(&self, s: &Sim, i: usize, j: usize, ox: bool, oz: bool, nd: [&V; 4]) -> V {
        let n = self.n;
        let (i, j) = (i.clamp(5, n - 7), j.clamp(5, n - 7));
        let k = j * n + i;
        let cub = |f: &Vec<f32>, k: usize, st: usize| (9.0 * (f[k] + f[k + st]) - f[k - st] - f[k + 2 * st]) * 0.0625;
        let (mut m, d, e, z);
        if ox && oz {
            // Mismo criterio de diagonal que los triángulos del terreno.
            m = V::mix(nd[1], nd[2], 0.5);
            let c2 = |f: &Vec<f32>| (9.0 * (cub(f, k, 1) + cub(f, k + n, 1)) - cub(f, k - n, 1) - cub(f, k + 2 * n, 1)) * 0.0625;
            d = c2(&self.ds);
            e = c2(&self.es);
            z = 0.5 * (s.ground[k + 1] + s.ground[k + n]);
        } else {
            let (st, b) = if ox { (1, nd[1]) } else { (n, nd[2]) };
            m = V::mix(nd[0], b, 0.5);
            d = cub(&self.ds, k, st);
            e = cub(&self.es, k, st);
            z = 0.5 * (s.ground[k] + s.ground[k + st]);
        }
        m.y = compose(d, e, z);
        m.d = m.y - z;
        m
    }

    pub fn build(&mut self, s: &Sim, view: &View, out: &mut Frame) {
        let t0 = std::time::Instant::now();
        let tn = self.tn;
        out.used = 0;
        self.open = [usize::MAX; 3];
        out.verts = 0;
        out.tris = 0;
        out.tiles = 0;
        // Nivel de detalle por bloque mojado y vecino de mojado.
        let ts = TILE as f32 * self.dx;
        for tj in 0..tn {
            for ti in 0..tn {
                let t = tj * tn + ti;
                let mut on = false;
                for j in tj.saturating_sub(1)..=(tj + 1).min(tn - 1) {
                    for i in ti.saturating_sub(1)..=(ti + 1).min(tn - 1) {
                        on |= s.wet[j * tn + i];
                    }
                }
                self.near[t] = on;
                let k = (tj * TILE + TILE / 2) * self.n + ti * TILE + TILE / 2;
                let c = [(ti as f32 + 0.5) * ts, s.eta[k], (tj as f32 + 0.5) * ts];
                let dist = ((c[0] - view.eye[0]).powi(2) + (c[1] - view.eye[1]).powi(2) + (c[2] - view.eye[2]).powi(2)).sqrt() - ts * 0.5;
                // La cascada guarda detalle desde más lejos: es donde más se nota la forma.
                let dist = if s.fall.power[t][0] > 0.5 || self.fall_was[t] { dist * 0.42 } else { dist };
                self.lods[t] = if dist < view.lod[0] { 0 } else if dist < view.lod[1] { 1 } else if dist < view.lod[2] { 2 } else { 3 };
            }
        }
        let mut vis = std::mem::take(&mut self.vis);
        vis.clear();
        for t in 0..tn * tn {
            if !s.wet[t] && !self.near[t] {
                continue;
            }
            let (ti, tj) = (t % tn, t / tn);
            if view.use_planes {
                let c = [(ti as f32 + 0.5) * ts, s.eta[(tj * TILE + 8) * self.n + ti * TILE + 8], (tj as f32 + 0.5) * ts];
                // Radio generoso: un bloque sobre un salto ocupa mucha altura.
                let (mut lo, mut hi) = (f32::MAX, f32::MIN);
                for (a, b) in [(0, 0), (15, 0), (0, 15), (15, 15), (8, 8)] {
                    let e = s.eta[(tj * TILE + b) * self.n + ti * TILE + a];
                    lo = lo.min(e);
                    hi = hi.max(e);
                }
                let r = ts * 0.75 + (hi - lo) * 0.5 + if s.fall.on[t] { 3.0 } else { 0.0 };
                let cy = (hi + lo) * 0.5;
                if view.planes.iter().any(|p| p[0] * c[0] + p[1] * cy + p[2] * c[2] > p[3] + r) {
                    continue;
                }
            }
            vis.push(t as u32);
        }
        // Campos: solo bloques visibles que cambiaron (y sus vecinos, que aportan bordes).
        let around = |t: usize, f: &mut dyn FnMut(usize)| {
            let (ti, tj) = (t % tn, t / tn);
            for j in tj.saturating_sub(1)..=(tj + 1).min(tn - 1) {
                for i in ti.saturating_sub(1)..=(ti + 1).min(tn - 1) {
                    f(j * tn + i);
                }
            }
        };
        let mut need_b = vec![false; tn * tn];
        let mut need_a = vec![false; tn * tn];
        for &t in &vis {
            around(t as usize, &mut |q| need_b[q] = true);
        }
        let mut redo = vec![false; tn * tn];
        for t in 0..tn * tn {
            if need_b[t] {
                around(t, &mut |q| need_a[q] = true);
            }
        }
        for t in 0..tn * tn {
            if need_a[t] && self.stamp_a[t] != s.stamp[t] {
                self.pass_a(s, t);
                // La celda vecina usa este nivel al extender: rehacer alrededor.
                around(t, &mut |q| redo[q] = true);
            }
        }
        for t in 0..tn * tn {
            if need_b[t] && (redo[t] || self.stamp_b[t] != s.stamp[t]) {
                self.pass_b(s, t);
            } else if redo[t] {
                self.stamp_b[t] = u32::MAX;
            }
        }
        self.prof[0] += t0.elapsed().as_secs_f64();
        let t0 = std::time::Instant::now();
        for &t in &vis {
            self.emit(s, t as usize, out);
        }
        self.prof[1] += t0.elapsed().as_secs_f64();
        self.vis = vis;
        out.verts = out.pages[..out.used].iter().map(|p| p.pos.len() / 3).sum();
        out.tris = out.pages[..out.used].iter().map(|p| p.idx.len() / 3).sum();
        for p in out.pages.iter_mut().skip(out.used) {
            p.pos.clear();
            p.attr.clear();
            p.idx.clear();
        }
    }

    fn emit(&mut self, s: &Sim, t: usize, out: &mut Frame) {
        let tn = self.tn;
        let (ti, tj) = (t % tn, t / tn);
        let lod = self.lods[t];
        // Coordenadas en medios nodos: paso 1, 2, 4 u 8.
        let st = 1usize << lod;
        let m = (TILE * 2) / st;
        let side = m + 1;
        let (bx, bz) = (ti * TILE * 2, tj * TILE * 2);
        let nl = |dx: isize, dz: isize| -> usize {
            let (a, b) = (ti as isize + dx, tj as isize + dz);
            if a < 0 || b < 0 || a >= tn as isize || b >= tn as isize { return st; }
            1usize << self.lods[b as usize * tn + a as usize].max(lod)
        };
        let (el, er, eu, ed) = (nl(-1, 0), nl(1, 0), nl(0, -1), nl(0, 1));
        // Celdas de la malla que pueden mostrar agua; el resto ni se calcula.
        let (n, nx, nz) = (self.n, ti * TILE, tj * TILE);
        let cs = (st / 2).max(1);
        let cm = TILE / cs;
        let mut live = [false; 16 * 16];
        let mut any = false;
        for j in 0..cm {
            for i in 0..cm {
                let (a, b) = ((nx + i * cs).saturating_sub(1), (nz + j * cs).saturating_sub(1));
                let (c, d) = ((nx + i * cs + cs + 1).min(n - 1), (nz + j * cs + cs + 1).min(n - 1));
                let on = (b..=d).any(|q| self.ds[q * n + a..=q * n + c].iter().any(|v| *v > 0.0));
                live[j * cm + i] = on;
                any |= on;
            }
        }
        if !any {
            return;
        }
        // Nodos de esas celdas.
        let mut scratch = self.scratch.take().unwrap();
        let Scratch { nodes, vs } = &mut *scratch;
        let mut have = [false; 17 * 17];
        for j in 0..cm {
            for i in 0..cm {
                if live[j * cm + i] {
                    for (a, b) in [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)] {
                        let k = b * cs * 17 + a * cs;
                        if !have[k] {
                            have[k] = true;
                            nodes[k] = self.node(s, nx + a * cs, nz + b * cs);
                        }
                    }
                }
            }
        }
        let mut ok = [false; 33 * 33];
        // Punto en coordenadas de medio nodo dentro del bloque.
        let get = |x: usize, z: usize| -> V {
            let (i, j) = (x / 2, z / 2);
            let (ox, oz) = (x % 2 == 1, z % 2 == 1);
            let nd = |a: usize, b: usize| &nodes[b.min(16) * 17 + a.min(16)];
            if !ox && !oz {
                if have[j * 17 + i] { *nd(i, j) } else { self.node(s, nx + i, nz + j) }
            } else {
                self.half(s, nx + i, nz + j, ox, oz, [nd(i, j), nd(i + 1, j), nd(i, j + 1), nd(i + 1, j + 1)])
            }
        };
        let fill = |i: usize, j: usize| -> V {
            let (x2, z2) = (i * st, j * st);
            // Los bordes contra un bloque más grueso usan sus mismos puntos.
            let snap = |along: usize, q: usize, f: &dyn Fn(usize) -> V| -> V {
                let a = along / q * q;
                if a == along { f(along) } else { V::mix(&f(a), &f(a + q), (along - a) as f32 / q as f32) }
            };
            if i == 0 && el > st { snap(z2, el, &|q| get(0, q)) }
            else if i == m && er > st { snap(z2, er, &|q| get(TILE * 2, q)) }
            else if j == 0 && eu > st { snap(x2, eu, &|q| get(q, 0)) }
            else if j == m && ed > st { snap(x2, ed, &|q| get(q, TILE * 2)) }
            else { get(x2, z2) }
        };
        for j in 0..m {
            for i in 0..m {
                let (ci, cj) = if st == 1 { (i / 2, j / 2) } else { (i, j) };
                if live[cj * cm + ci] {
                    for (a, b) in [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)] {
                        let k = b * side + a;
                        if !ok[k] {
                            ok[k] = true;
                            vs[k] = fill(a, b);
                        }
                    }
                }
            }
        }
        // De qué tipo es el bloque.
        let (mut low, mut steep, mut foam) = (f32::MAX, 0.0f32, 0.0f32);
        for k in 0..side * side {
            if ok[k] {
                let v = &vs[k];
                if v.d > 0.0 {
                    steep = steep.max(v.nx * v.nx + v.nz * v.nz);
                }
                low = low.min(v.d);
                foam = foam.max(v.foam);
            } else {
                low = 0.0;
            }
        }
        // El lomo de una ola es empinado y no es cascada: hace falta que el suelo caiga y
        // que la lámina sea fina. En un cráter bajo el agua el suelo cae, pero hay hondura.
        let kind = if steep > 0.24 && s.fall.steep[t] && low < 0.9 { FALL } else if self.opaque > 0.0 && low > self.opaque && foam < 0.58 { DEEP } else { CALM };
        // Un bloque playo puede tener una parte honda: esos cuadros van aparte, opacos, para
        // que tapen al suelo de abajo. En el límite los dos materiales dan el mismo color.
        let sunk = |k: usize| ok[k] && vs[k].d > self.opaque && vs[k].foam < 0.58;
        let split = kind == CALM && self.opaque > 0.0 && (0..side * side).any(sunk);
        for part in 0..if split { 2 } else { 1 } {
            let kind = if part == 1 { DEEP } else { kind };
            // Página con lugar.
            let cur = self.open[kind as usize];
            if cur == usize::MAX || out.pages[cur].pos.len() / 3 + side * side > PAGE_VERTS
                || out.pages[cur].idx.len() + m * m * 6 > PAGE_INDEX {
                if out.pages.len() == out.used {
                    out.pages.push(Page::default());
                }
                let p = &mut out.pages[out.used];
                p.pos.clear();
                p.attr.clear();
                p.idx.clear();
                p.kind = kind;
                self.open[kind as usize] = out.used;
                out.used += 1;
            }
            let page = &mut out.pages[self.open[kind as usize]];
            self.map[..side * side].fill(-1);
            let map = &mut self.map;
            let dx = self.dx;
            let mut put = |k: usize, page: &mut Page| -> u16 {
                if map[k] >= 0 {
                    return map[k] as u16;
                }
                let id = (page.pos.len() / 3) as u16;
                map[k] = id as i32;
                let v = &vs[k];
                let (i, j) = (k % side, k / side);
                let lim = (n as f32 - 0.5) * dx;
                // Raíz con signo: más precisión cerca de cero, donde se nota.
                let e = |q: f32| ((q.signum() * q.abs().sqrt() * 0.5 + 0.5) * 255.0 + 0.5) as u8;
                let x = (((bx + i * st) as f32 * 0.5 + 0.5) * dx).min(lim);
                let z = (((bz + j * st) as f32 * 0.5 + 0.5) * dx).min(lim);
                page.pos.extend_from_slice(&[x + v.ox, v.y, z + v.oz]);
                let mut o = [0u8; ATTR_STRIDE];
                o[0] = e(v.nx);
                o[1] = e(v.nz);
                o[2] = (v.foam.clamp(0.0, 1.0) * 255.0) as u8;
                o[3] = (v.light.clamp(0.0, 1.0) * 255.0) as u8;
                o[4..8].copy_from_slice(&v.u.to_le_bytes());
                o[8..12].copy_from_slice(&v.v.to_le_bytes());
                o[12..16].copy_from_slice(&v.d.to_le_bytes());
                o[16..20].copy_from_slice(&v.dh.to_le_bytes());
                page.attr.extend_from_slice(&o);
                id
            };
            for j in 0..m {
                for i in 0..m {
                    let a = j * side + i;
                    let (b, c, d) = (a + 1, a + side, a + side + 1);
                    if split && (sunk(a) && sunk(b) && sunk(c) && sunk(d)) != (part == 1) {
                        continue;
                    }
                    let (ci, cj) = if st == 1 { (i / 2, j / 2) } else { (i, j) };
                    if !live[cj * cm + ci] || vs[a].d.max(vs[b].d).max(vs[c].d).max(vs[d].d) <= 0.0 {
                        continue;
                    }
                    // Diagonal b-c, igual que el terreno. Caras hacia arriba.
                    if vs[a].d.max(vs[b].d).max(vs[c].d) > 0.0 {
                        let q = [put(a, page), put(b, page), put(c, page)];
                        page.idx.extend_from_slice(&q);
                    }
                    if vs[b].d.max(vs[c].d).max(vs[d].d) > 0.0 {
                        let q = [put(b, page), put(d, page), put(c, page)];
                        page.idx.extend_from_slice(&q);
                    }
                }
            }
        }
        self.scratch = Some(scratch);
        out.tiles += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo;
    use crate::sim::Params;

    fn filled(sec: usize) -> (Sim, Surface) {
        let w = demo::generate();
        let mut s = Sim::with_ground(demo::N, demo::DX, w.bed.clone(), w.ground.clone());
        s.add_spring(36.0, 27.0, 2.5);
        for _ in 0..sec * 60 { s.step(&Params::default()); }
        let f = Surface::new(&s, w.light.clone());
        (s, f)
    }

    /// Cada arista interna de la malla la comparten dos triángulos, salvo en la
    /// orilla (profundidad <= 0) o entre niveles, donde el punto extra cae sobre la arista.
    #[test]
    fn sin_huecos_entre_niveles_de_detalle() {
        let (s, mut f) = filled(40);
        let mut fr = Frame::default();
        let v = View { eye: [60.0, 40.0, 55.0], lod: [10.0, 24.0, 50.0], ..Default::default() };
        f.build(&s, &v, &mut fr);
        assert!(fr.tris > 2000);
        let key = |x: f32| (x * 256.0).round() as i64;
        let mut edges = std::collections::HashMap::new();
        for p in &fr.pages[..fr.used] {
            let q = |i: u16| { let k = i as usize * 3; let o = i as usize * ATTR_STRIDE + 12;
                (key(p.pos[k]), key(p.pos[k + 1]), key(p.pos[k + 2]), f32::from_le_bytes(p.attr[o..o + 4].try_into().unwrap())) };
            for t in p.idx.chunks(3) {
                for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                    let (a, b) = (q(t[a]), q(t[b]));
                    let (ka, kb) = ((a.0, a.1, a.2), (b.0, b.1, b.2));
                    let e = edges.entry(if ka < kb { (ka, kb) } else { (kb, ka) }).or_insert((0, 0.0f32));
                    e.0 += 1;
                    e.1 = a.3.min(b.3);
                }
            }
        }
        // Aristas sueltas con agua de verdad: tienen que estar cubiertas por los puntos del vecino.
        let mut verts: std::collections::HashMap<(i64, i64), i64> = Default::default();
        for ((a, b), _) in &edges { verts.insert((a.0, a.2), a.1); verts.insert((b.0, b.2), b.1); }
        let mut loose = Vec::new();
        for ((a, b), (c, d)) in &edges {
            if *c == 1 && *d > 0.02 {
                let mid = ((a.0 + b.0) / 2, (a.2 + b.2) / 2);
                let full = verts.get(&mid).map(|y| (y - (a.1 + b.1) / 2).abs() <= 2).unwrap_or(false);
                let len = (a.0 - b.0).abs().max((a.2 - b.2).abs());
                // Arista gruesa con punto medio cosido, o arista fina que apoya en una gruesa.
                let on_tile = (a.0 == b.0 && (a.0 - 64).rem_euclid(2048) == 0) || (a.2 == b.2 && (a.2 - 64).rem_euclid(2048) == 0);
                if !full && !(on_tile && len <= 256) { loose.push((*a, *b)); }
            }
        }
        // En las caídas la malla está corrida y no cae en la grilla: se mira que el punto
        // medio de la arista esté sobre otra arista (o que otra la parta al medio).
        let bad = loose.iter().filter(|(a, b)| {
            let on = |p: [f64; 3], a: &(i64, i64, i64), b: &(i64, i64, i64)| {
                let (o, d) = ([a.0 as f64, a.1 as f64, a.2 as f64], [(b.0 - a.0) as f64, (b.1 - a.1) as f64, (b.2 - a.2) as f64]);
                let l2 = d.iter().map(|v| v * v).sum::<f64>().max(1e-9);
                let t = (0..3).map(|q| (p[q] - o[q]) * d[q]).sum::<f64>() / l2;
                (-0.01..=1.01).contains(&t) && (0..3).map(|q| (p[q] - o[q] - d[q] * t).powi(2)).sum::<f64>() < 9.0
            };
            let mid = |a: &(i64, i64, i64), b: &(i64, i64, i64)| [(a.0 + b.0) as f64 * 0.5, (a.1 + b.1) as f64 * 0.5, (a.2 + b.2) as f64 * 0.5];
            !edges.keys().any(|(c, d)| (c, d) != (a, b) && (on(mid(a, b), c, d) || (on([c.0 as f64, c.1 as f64, c.2 as f64], a, b) && on([d.0 as f64, d.1 as f64, d.2 as f64], a, b))))
        }).count();
        assert_eq!(bad, 0, "aristas abiertas de {}", edges.len());
    }

    #[test]
    fn la_orilla_no_salta_entre_cuadros() {
        // El área dibujada crece suave: sin parpadeo de triángulos.
        let (mut s, mut f) = filled(20);
        let mut fr = Frame::default();
        let v = View { eye: [60.0, 40.0, 55.0], ..Default::default() };
        let mut last = 0.0f32;
        for k in 0..60 {
            for _ in 0..2 { s.step(&Params::default()); }
            f.build(&s, &v, &mut fr);
            let mut area = 0.0;
            for j in 3..f.n - 3 { for i in 3..f.n - 3 { let d = f.ds[j * f.n + i]; if s.wet[(j / 16) * 32 + i / 16] { area += (d * 40.0).clamp(0.0, 1.0); } } }
            if k > 0 { assert!((area - last).abs() < 0.03 * last + 8.0, "salto {last} -> {area}"); }
            last = area;
        }
    }
}
