//! Simulación de aguas someras (Saint-Venant 2D) sobre una grilla escalonada.
//!
//! Esquema explícito con flujo a contracorriente y advección que conserva
//! momento (Stelling y Duinmeijer, 2003), más un limitador por celda que impide
//! sacar de una celda más agua de la que tiene: la masa se conserva y la
//! profundidad nunca es negativa, también en el borde seco/mojado.
//!
//! Solo se calculan los bloques de 16x16 celdas con agua en movimiento y sus
//! vecinos. Un lago quieto no cuesta nada.

use crate::simd::F4;

pub const TILE: usize = 16;
pub const G: f32 = 9.81;
const EPS: f32 = 1.0e-4;
/// Pasos en calma antes de dormir un bloque.
const SLEEP_STEPS: u16 = 45;

#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub x: f32,
    pub z: f32,
    pub radius: f32,
    /// Reparte 1.0 entre las celdas de la boca.
    pub share: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Params {
    pub dt: f32,
    /// Caudal de cada manantial, m3/s.
    pub flow: f32,
    /// Coeficiente de fricción del lecho (adimensional): menos fricción, más corriente.
    pub friction: f32,
    /// Lo que absorbe el suelo donde el agua es una película, m/s.
    pub seep: f32,
    /// Fuerza de la erosión, 0 = el suelo no cambia.
    pub erosion: f32,
}

impl Default for Params {
    fn default() -> Self {
        Params { dt: 1.0 / 60.0, flow: 20.0, friction: 0.012, seep: 0.0004, erosion: 0.0 }
    }
}

pub struct Sim {
    pub n: usize,
    pub dx: f32,
    pub tn: usize,
    /// Fondo que siente el agua: suelo más piedras.
    pub z: Field,
    /// Suelo solo, el que se ve.
    pub ground: Vec<f32>,
    /// Suelo del arranque: límite de la erosión y referencia de la luz.
    pub ground0: Vec<f32>,
    /// Alto de piedra sobre el suelo que vino de fábrica (vacío si no hay).
    pub(crate) cap0: Vec<f32>,
    pub rocks: Vec<crate::ground::Rock>,
    /// 0 = tierra suelta, 1 = roca que no se gasta.
    pub hard: Vec<f32>,
    pub(crate) sed: Vec<f32>,
    pub(crate) sed_n: Vec<f32>,
    /// Cuánto cambió el suelo de cada bloque desde la última vez que se avisó.
    pub touched: Vec<f32>,
    pub(crate) bump: u32,
    pub fall: crate::fall::Falls,
    pub sea: crate::sea::Sea,
    pub bodies: crate::bodies::Bodies,
    /// Profundidad.
    pub h: Field,
    /// Superficie = z + h.
    pub eta: Field,
    /// Velocidad en la cara derecha (x) y en la cara de abajo (z) de cada celda.
    pub u: Field,
    pub v: Field,
    un: Field,
    vn: Field,
    pub qx: Field,
    pub qz: Field,
    lim: Field,
    /// Ritmo de cambio de la profundidad, m/s, suavizado: sirve para interpolar el dibujo.
    pub dhdt: Field,
    /// Espuma 0..1, viaja con la corriente.
    pub foam: Field,
    pub(crate) foam_n: Field,
    /// 0 = nunca tuvo agua o está seco.
    pub wet: Vec<bool>,
    pub awake: Vec<bool>,
    pub(crate) calm: Vec<u16>,
    pub run: Vec<bool>,
    pub(crate) list: Vec<u32>,
    /// Cambia cada vez que el bloque se recalcula: el dibujo lo usa como sello.
    pub stamp: Vec<u32>,
    pub springs: Vec<Spring>,
    pub step_count: u32,
    pub volume_in: f64,
    pub volume_out: f64,
    /// Tiempo acumulado por etapa, para `examples/medir`.
    pub prof: [f64; 5],
}



/// Un campo de la grilla. Cada uno arranca corrido respecto de los demás: si todos
/// empezaran alineados igual, la misma celda de cada campo pelearía por el mismo
/// lugar de la memoria rápida y el paso costaría el doble.
#[derive(Default)]
pub struct Field {
    buf: Vec<f32>,
    off: usize,
    len: usize,
}
impl Field {
    pub fn new(init: &[f32], k: usize) -> Field {
        // 5 líneas de 64 bytes entre campo y campo.
        let mut buf = vec![0.0f32; init.len() + 32 * 80];
        let base = (buf.as_ptr() as usize / 4) % 1024;
        let off = (k * 80 + 2048 - base) % 1024;
        buf[off..off + init.len()].copy_from_slice(init);
        Field { buf, off, len: init.len() }
    }
}
impl std::ops::Deref for Field {
    type Target = [f32];
    #[inline(always)]
    fn deref(&self) -> &[f32] {
        &self.buf[self.off..self.off + self.len]
    }
}
impl std::ops::DerefMut for Field {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut [f32] {
        &mut self.buf[self.off..self.off + self.len]
    }
}

/// Punteros a los campos. En cada etapa un bloque escribe solo sus propias filas,
/// en arreglos que ningún otro bloque lee durante esa etapa, así que el orden de
/// los bloques no cambia el resultado.
struct Raw {
    n: usize, tn: usize, dx: f32, step: u32,
    z: *mut f32, h: *mut f32, eta: *mut f32, u: *mut f32, v: *mut f32, un: *mut f32, vn: *mut f32,
    qx: *mut f32, qz: *mut f32, lim: *mut f32, dhdt: *mut f32, foam: *mut f32, foam_n: *mut f32,
    wet: *mut bool, awake: *mut bool, calm: *mut u16, stamp: *mut u32,
}

/// Rapidez sin raíz cuadrada: error de hasta 4 %, solo se usa en el roce.
#[inline(always)]
fn speed(a: F4, b: F4) -> F4 {
    let (a, b) = (a.abs(), b.abs());
    F4::of(0.96) * a.max(b) + F4::of(0.4) * a.min(b)
}

/// Marco del mapa que no se calcula. Múltiplo de 4: las filas van de a cuatro celdas.
const FRAME: usize = 4;

impl Raw {
    /// Rango de filas y columnas de un bloque, sin el marco.
    #[inline]
    fn range(&self, t: u32) -> (usize, usize, usize, usize) {
        let (ti, tj) = (t as usize % self.tn, t as usize / self.tn);
        let c = |v: usize| v.clamp(FRAME, self.n - FRAME);
        (c(ti * TILE), c(ti * TILE + TILE), c(tj * TILE), c(tj * TILE + TILE))
    }

    unsafe fn momentum(&self, t: u32, p: &Params) {
        let (x0, x1, y0, y1) = self.range(t);
        let n = self.n;
        let half = F4::of(0.5);
        let gdt = F4::of(G * p.dt / self.dx);
        let adt = F4::of(p.dt / self.dx);
        let cf = F4::of(p.friction * p.dt);
        // Rozamiento lineal chico: apaga el vaivén de un lago en vez de dejarlo eterno.
        let damp = F4::of(0.05 * 0.03 * p.dt);
        let umax = F4::of(0.42 * self.dx / p.dt);
        let umin = F4::of(-0.42 * self.dx / p.dt);
        // Todo en una sola división: (u - advección/h - g dη) / (1 + roce).
        let solve = |u: F4, adv: F4, slope: F4, hb: F4, hf: F4, sp: F4| {
            let hb = hb.max(F4::of(0.01));
            let a = hf.max(F4::of(0.004));
            let b = F4::of(0.03) + sp * sp;
            let ab = a * b;
            let r = ((u - gdt * slope) * hb - adt * adv) * ab / (hb * (ab + cf * sp * b + damp * a));
            hf.gt(F4::of(EPS), r.max(umin).min(umax), F4::of(0.0))
        };
        for y in y0..y1 {
            let mut k = y * n + x0;
            let end = y * n + x1;
            while k < end {
                let at = |b: *mut f32, o: usize| F4::load(b.add(o));
                let (h0, e0, z0) = (at(self.h, k), at(self.eta, k), at(self.z, k));
                let (ex, ez) = (at(self.eta, k + 1), at(self.eta, k + n));
                // El nivel se adelanta un instante: apaga el rizado del tamaño de una celda
                // que dejan las rompientes y casi no toca las olas de verdad.
                let tau = F4::of(0.028);
                let p0 = e0 + tau * at(self.dhdt, k);
                let (px, pz) = (ex + tau * at(self.dhdt, k + 1), ez + tau * at(self.dhdt, k + n));
                let (u0, ul, ur, uu, ud) = (at(self.u, k), at(self.u, k - 1), at(self.u, k + 1), at(self.u, k - n), at(self.u, k + n));
                let (v0, vl, vr, vu, vd) = (at(self.v, k), at(self.v, k - 1), at(self.v, k + 1), at(self.v, k - n), at(self.v, k + n));
                let (qx0, qxl) = (at(self.qx, k), at(self.qx, k - 1));
                let (qz0, qzu) = (at(self.qz, k), at(self.qz, k - n));

                let hf = e0.max(ex) - z0.max(at(self.z, k + 1));
                let adv = (half * (qxl + qx0)).pos() * (u0 - ul) + (half * (qx0 + at(self.qx, k + 1))).neg() * (ur - u0)
                    + (half * (qzu + at(self.qz, k + 1 - n))).pos() * (u0 - uu) + (half * (qz0 + at(self.qz, k + 1))).neg() * (ud - u0);
                let sp = speed(u0, F4::of(0.25) * (v0 + vr + vu + at(self.v, k + 1 - n)));
                solve(u0, adv, px - p0, half * (h0 + at(self.h, k + 1)), hf, sp).store(self.un.add(k));

                let hf = e0.max(ez) - z0.max(at(self.z, k + n));
                let adv = (half * (qzu + qz0)).pos() * (v0 - vu) + (half * (qz0 + at(self.qz, k + n))).neg() * (vd - v0)
                    + (half * (qxl + at(self.qx, k + n - 1))).pos() * (v0 - vl) + (half * (qx0 + at(self.qx, k + n))).neg() * (vr - v0);
                let sp = speed(v0, F4::of(0.25) * (u0 + ul + ud + at(self.u, k + n - 1)));
                solve(v0, adv, pz - p0, half * (h0 + at(self.h, k + n)), hf, sp).store(self.vn.add(k));
                k += 4;
            }
        }
    }

    unsafe fn fluxes(&self, t: u32) {
        let (x0, x1, y0, y1) = self.range(t);
        let n = self.n;
        let zero = F4::of(0.0);
        for y in y0..y1 {
            for k in (y * n + x0..y * n + x1).step_by(4) {
                let at = |b: *mut f32, o: usize| F4::load(b.add(o));
                let (e0, z0) = (at(self.eta, k), at(self.z, k));
                let (u, v) = (at(self.u, k), at(self.v, k));
                let up = u.gt(zero, e0, at(self.eta, k + 1));
                (u * (up - z0.max(at(self.z, k + 1))).pos()).store(self.qx.add(k));
                let up = v.gt(zero, e0, at(self.eta, k + n));
                (v * (up - z0.max(at(self.z, k + n))).pos()).store(self.qz.add(k));
            }
        }
    }

    unsafe fn limiter(&self, t: u32, p: &Params) {
        let (x0, x1, y0, y1) = self.range(t);
        let n = self.n;
        let c = F4::of(p.dt / self.dx);
        for y in y0..y1 {
            for k in (y * n + x0..y * n + x1).step_by(4) {
                let at = |b: *mut f32, o: usize| F4::load(b.add(o));
                let out = c * (at(self.qx, k).pos() - at(self.qx, k - 1).neg() + at(self.qz, k).pos() - at(self.qz, k - n).neg());
                (at(self.h, k) / out.max(F4::of(1.0e-9))).min(F4::of(1.0)).store(self.lim.add(k));
            }
        }
    }

    unsafe fn continuity(&self, t: u32, p: &Params) {
        let (x0, x1, y0, y1) = self.range(t);
        let n = self.n;
        let c = F4::of(p.dt / self.dx);
        let idt = F4::of(1.0 / p.dt);
        let seep = F4::of(p.seep * p.dt);
        let zero = F4::of(0.0);
        let (mut hmax, mut wet, mut qmax) = (zero, zero, zero);
        for y in y0..y1 {
            for k in (y * n + x0..y * n + x1).step_by(4) {
                let at = |b: *mut f32, o: usize| F4::load(b.add(o));
                let l0 = at(self.lim, k);
                let (qr, ql, qd, qu) = (at(self.qx, k), at(self.qx, k - 1), at(self.qz, k), at(self.qz, k - n));
                let fr = qr.pos() * l0 + qr.neg() * at(self.lim, k + 1);
                let fl = ql.pos() * at(self.lim, k - 1) + ql.neg() * l0;
                let fd = qd.pos() * l0 + qd.neg() * at(self.lim, k + n);
                let fu = qu.pos() * at(self.lim, k - n) + qu.neg() * l0;
                let d = c * (fl - fr + fu - fd);
                let nh = (at(self.h, k) + d).pos();
                let nh = (nh - F4::of(0.012).gt(nh, seep, zero)).pos();
                let dh = at(self.dhdt, k);
                let dh = dh + F4::of(0.25) * (d * idt - dh);
                dh.store(self.dhdt.add(k));
                nh.store(self.h.add(k));
                (at(self.z, k) + nh).store(self.eta.add(k));
                hmax = hmax.max(dh.abs());
                wet = wet.max(nh);
                qmax = qmax.max(qr.abs()).max(qd.abs());
            }
        }
        let (hmax, wet, qmax) = (hmax.top(), wet.top(), qmax.top());
        let t = t as usize;
        *self.stamp.add(t) = self.step;
        *self.wet.add(t) = wet > 1.0e-5;
        // En calma: el nivel no cambia ni 1 mm/s y no pasa corriente.
        if wet > 1.0e-5 && (hmax > 1.0e-3 || qmax > 0.02) {
            *self.awake.add(t) = true;
            *self.calm.add(t) = 0;
        } else {
            let c = (*self.calm.add(t)).saturating_add(1);
            *self.calm.add(t) = c;
            if c > SLEEP_STEPS || wet <= 1.0e-5 {
                *self.awake.add(t) = false;
            }
        }
    }

    /// La espuma nace donde el agua choca o se frena de golpe, viaja y se disuelve.
    unsafe fn foam_step(&self, t: u32, dt: f32, sea: f32) {
        let (x0, x1, y0, y1) = self.range(t);
        let n = self.n;
        let idx = F4::of(1.0 / self.dx);
        let c = F4::of(dt / self.dx);
        let (half, one) = (F4::of(0.5), F4::of(1.0));
        for y in y0..y1 {
            for k in (y * n + x0..y * n + x1).step_by(4) {
                let at = |b: *mut f32, o: usize| F4::load(b.add(o));
                let (h, f) = (at(self.h, k), at(self.foam, k));
                let (u, ul, v, vu) = (at(self.u, k), at(self.u, k - 1), at(self.v, k), at(self.v, k - n));
                let (uc, vc) = (half * (u + ul), half * (v + vu));
                let bx = (uc * c).max(F4::of(-0.5)).min(half);
                let bz = (vc * c).max(F4::of(-0.5)).min(half);
                let q = f * (one - bx.abs() - bz.abs()) + at(self.foam, k - 1) * bx.pos() - at(self.foam, k + 1) * bx.neg()
                    + at(self.foam, k - n) * bz.pos() - at(self.foam, k + n) * bz.neg();
                let conv = (ul - u + vu - v) * idx;
                let sp2 = uc * uc + vc * vc;
                // Régimen muy rápido (Froude al cuadrado mayor a 3), sin dividir.
                let fast = (sp2 - F4::of(3.0 * G) * h.max(F4::of(0.05))).pos().min(F4::of(8.0)) * F4::of(0.007);
                let src = (conv - one).pos() * F4::of(0.55) * (sp2 * F4::of(0.2)).min(one) + fast;
                // En el mar la rompiente es más mansa y hace más espuma.
                let surf = (conv - F4::of(0.22)).pos() * F4::of(2.6) * (sp2 * F4::of(2.0)).min(one);
                let surf = surf * (F4::of(0.82) - f).pos() * F4::of(1.6);
                let src = F4::of(sea).gt(at(self.z, k), src.max(surf), src);
                let r = ((q + src * F4::of(dt)) * F4::of(1.0 - 0.7 * dt)).min(one);
                // Restos invisibles a cero: los números casi nulos frenan al procesador.
                let r = r.gt(F4::of(1.0e-4), r, F4::of(0.0));
                F4::of(0.01).gt(h, f * F4::of(0.9), r).store(self.foam_n.add(k));
            }
        }
    }
}

impl Sim {
    pub fn new(n: usize, dx: f32, z: Vec<f32>) -> Self {
        assert!(n % TILE == 0 && z.len() == n * n);
        let tn = n / TILE;
        let zero = vec![0.0f32; n * n];
        let mut k = 1;
        let mut f = || {
            k += 1;
            Field::new(&zero, k)
        };
        Sim {
            n, dx, tn,
            eta: Field::new(&z, 0),
            ground: z.clone(),
            ground0: z.clone(),
            cap0: Vec::new(),
            rocks: Vec::new(),
            hard: vec![0.0; n * n],
            sed: vec![0.0; n * n],
            sed_n: vec![0.0; n * n],
            touched: vec![0.0; tn * tn],
            bump: 0,
            fall: crate::fall::Falls::new(n, tn, &z),
            sea: Default::default(),
            bodies: Default::default(),
            z: Field::new(&z, 1),
            h: f(), u: f(), v: f(), un: f(), vn: f(), qx: f(), qz: f(), lim: f(), dhdt: f(),
            foam: f(), foam_n: f(),
            wet: vec![false; tn * tn],
            awake: vec![false; tn * tn],
            calm: vec![0; tn * tn],
            run: vec![false; tn * tn],
            list: Vec::with_capacity(tn * tn),
            stamp: vec![0; tn * tn],
            springs: Vec::new(),
            step_count: 0,
            volume_in: 0.0,
            volume_out: 0.0,
            prof: [0.0; 5],
        }
    }

    /// `bed` incluye las piedras; `ground` es el suelo que se ve.
    pub fn with_ground(n: usize, dx: f32, bed: Vec<f32>, ground: Vec<f32>) -> Self {
        let mut s = Sim::new(n, dx, bed);
        if ground.len() == n * n {
            s.cap0 = s.z.iter().zip(&ground).map(|(a, b)| (a - b).max(0.0)).collect();
            s.ground0 = ground.clone();
            s.ground = ground;
            for t in 0..s.tn * s.tn {
                s.fall.steep[t] = crate::fall::is_steep(&s.ground, n, s.tn, t);
            }
        }
        s
    }

    /// Saca toda el agua. El suelo queda como esté.
    pub fn clear(&mut self) {
        for f in [&mut self.h, &mut self.u, &mut self.v, &mut self.un, &mut self.vn, &mut self.qx, &mut self.qz,
            &mut self.lim, &mut self.dhdt, &mut self.foam, &mut self.foam_n] {
            f.fill(0.0);
        }
        for i in 0..self.z.len() {
            self.eta[i] = self.z[i];
        }
        self.sed.fill(0.0);
        self.sed_n.fill(0.0);
        self.wet.fill(false);
        self.awake.fill(false);
        self.run.fill(false);
        self.calm.fill(0);
        self.springs.clear();
        self.fall.clear();
        self.sea.level = f32::MIN;
        self.volume_in = 0.0;
        self.volume_out = 0.0;
        self.restamp_all();
    }

    pub(crate) fn restamp_all(&mut self) {
        self.bump = self.bump.wrapping_add(1);
        let v = 0x8000_0000u32 | self.bump;
        self.stamp.fill(v);
    }

    /// Avisa al dibujo que un bloque cambió aunque el agua duerma.
    pub(crate) fn restamp(&mut self, t: usize) {
        self.bump = self.bump.wrapping_add(1) & 0x7FFF_FFFF;
        self.stamp[t] = 0x8000_0000 | self.bump;
    }

    pub fn add_spring(&mut self, x: f32, z: f32, radius: f32) {
        let mut s = Spring { x, z, radius, share: 0.0 };
        let mut sum = 0.0;
        self.for_spring(&s, |_, w| sum += w);
        if sum > 0.0 {
            s.share = 1.0 / sum;
            self.springs.push(s);
        }
    }

    fn for_spring(&self, s: &Spring, mut f: impl FnMut(usize, f32)) {
        let r = (s.radius / self.dx).max(1.0);
        let (cx, cz) = (s.x / self.dx - 0.5, s.z / self.dx - 0.5);
        let lo = |c: f32| ((c - r).floor().max(7.0)) as usize;
        let hi = |c: f32| ((c + r).ceil().max(0.0) as usize).min(self.n - 8);
        for j in lo(cz)..=hi(cz) {
            for i in lo(cx)..=hi(cx) {
                let d2 = ((i as f32 - cx).powi(2) + (j as f32 - cz).powi(2)) / (r * r);
                if d2 < 1.0 {
                    f(j * self.n + i, (1.0 - d2) * (1.0 - d2));
                }
            }
        }
    }

    pub(crate) fn wake_at(&mut self, idx: usize) {
        let t = (idx / self.n / TILE) * self.tn + (idx % self.n) / TILE;
        self.awake[t] = true;
        self.wet[t] = true;
        self.calm[t] = 0;
    }

    /// Despierta los bloques alrededor de un punto (terreno cambiado, objeto que cae).
    pub fn wake_area(&mut self, x: f32, z: f32, radius: f32) {
        let ts = TILE as f32 * self.dx;
        let a = |c: f32| (((c - radius) / ts).floor().max(0.0) as usize).min(self.tn - 1);
        let b = |c: f32| (((c + radius) / ts).floor().max(0.0) as usize).min(self.tn - 1);
        for tj in a(z)..=b(z) {
            for ti in a(x)..=b(x) {
                let t = tj * self.tn + ti;
                if self.wet[t] {
                    self.awake[t] = true;
                    self.calm[t] = 0;
                }
            }
        }
    }

    /// Bloques que se calcularon en el último paso.
    pub fn active_tiles(&self) -> usize {
        self.list.len()
    }

    pub fn volume(&self) -> f64 {
        self.h.iter().map(|&h| h as f64).sum::<f64>() * (self.dx * self.dx) as f64
    }

    fn build_run_list(&mut self) {
        let tn = self.tn;
        self.list.clear();
        for tj in 0..tn {
            for ti in 0..tn {
                let mut on = false;
                for j in tj.saturating_sub(1)..=(tj + 1).min(tn - 1) {
                    for i in ti.saturating_sub(1)..=(ti + 1).min(tn - 1) {
                        on |= self.awake[j * tn + i];
                    }
                }
                let t = tj * tn + ti;
                if on {
                    self.list.push(t as u32);
                } else if self.run[t] {
                    // Se duerme: sin velocidad ni flujo en ningún búfer.
                    for r in 0..TILE {
                        let a = (tj * TILE + r) * self.n + ti * TILE;
                        for b in [&mut self.u, &mut self.v, &mut self.un, &mut self.vn, &mut self.qx, &mut self.qz, &mut self.dhdt] {
                            b[a..a + TILE].fill(0.0);
                        }
                        self.lim[a..a + TILE].fill(1.0);
                        self.foam_n[a..a + TILE].copy_from_slice(&self.foam[a..a + TILE]);
                    }
                    self.stamp[t] = self.step_count + 1;
                }
                self.run[t] = on;
            }
        }
    }

    pub fn step(&mut self, p: &Params) {
        self.step_count = self.step_count.wrapping_add(1);
        let area = self.dx * self.dx;

        // Manantiales
        for k in 0..self.springs.len() {
            let s = self.springs[k];
            let add = p.flow * p.dt / area * s.share;
            let mut cells: [(u32, f32); 256] = [(0, 0.0); 256];
            let mut m = 0;
            self.for_spring(&s, |idx, w| {
                if m < 256 {
                    cells[m] = (idx as u32, w);
                    m += 1;
                }
            });
            for &(idx, w) in &cells[..m] {
                let i = idx as usize;
                self.h[i] += add * w;
                self.eta[i] = self.z[i] + self.h[i];
                if p.flow > 0.0 {
                    self.wake_at(i);
                }
            }
            self.volume_in += (p.flow * p.dt) as f64;
        }

        self.build_run_list();
        let list = std::mem::take(&mut self.list);
        let run = |f: &dyn Fn(u32)| list.iter().for_each(|&t| f(t));
        let t0 = std::time::Instant::now();
        let r = self.raw();
        run(&|t| unsafe { r.momentum(t, p) });
        std::mem::swap(&mut self.u, &mut self.un);
        std::mem::swap(&mut self.v, &mut self.vn);
        let t1 = std::time::Instant::now();
        let r = self.raw();
        run(&|t| unsafe { r.fluxes(t) });
        run(&|t| unsafe { r.limiter(t, p) });
        run(&|t| unsafe { r.continuity(t, p) });
        let t2 = std::time::Instant::now();
        // La espuma cambia despacio: una vez cada tres pasos alcanza.
        let sea = self.sea.level.max(-1.0e6) + 0.4;
        if self.step_count % 3 == 0 {
            run(&|t| unsafe { r.foam_step(t, p.dt * 3.0, sea) });
            std::mem::swap(&mut self.foam, &mut self.foam_n);
        }
        if self.step_count % 4 == 1 {
            self.list = list;
            let q = std::time::Instant::now();
            self.falls_pass(p.dt * 4.0);
            self.prof[4] += q.elapsed().as_secs_f64();
        } else {
            self.list = list;
        }
        self.prof[0] += (t1 - t0).as_secs_f64();
        self.prof[1] += (t2 - t1).as_secs_f64();
        self.prof[2] += t2.elapsed().as_secs_f64();
        let t3 = std::time::Instant::now();
        if p.erosion > 0.0 && self.step_count % 10 == 2 {
            self.erode(p, p.dt * 10.0);
        }
        self.sea_step(p.dt);
        self.bodies_step(p);
        self.drain_border();
        self.prof[3] += t3.elapsed().as_secs_f64();
    }

    fn raw(&mut self) -> Raw {
        Raw {
            n: self.n, tn: self.tn, dx: self.dx, step: self.step_count,
            z: self.z.as_mut_ptr(), h: self.h.as_mut_ptr(), eta: self.eta.as_mut_ptr(),
            u: self.u.as_mut_ptr(), v: self.v.as_mut_ptr(), un: self.un.as_mut_ptr(), vn: self.vn.as_mut_ptr(),
            qx: self.qx.as_mut_ptr(), qz: self.qz.as_mut_ptr(), lim: self.lim.as_mut_ptr(), dhdt: self.dhdt.as_mut_ptr(),
            foam: self.foam.as_mut_ptr(), foam_n: self.foam_n.as_mut_ptr(),
            wet: self.wet.as_mut_ptr(), awake: self.awake.as_mut_ptr(), calm: self.calm.as_mut_ptr(), stamp: self.stamp.as_mut_ptr(),
        }
    }

    /// El marco del mapa es un desagüe: el agua que llega se va.
    fn drain_border(&mut self) {
        let n = self.n;
        let mut out = 0.0f64;
        let sea = self.sea.level;
        let mut one = |s: &mut Sim, i: usize| {
            if s.h[i] > 0.0 && s.z[i] >= sea {
                out += s.h[i] as f64;
                s.h[i] = 0.0;
                s.eta[i] = s.z[i];
            }
        };
        for k in 0..n {
            for b in FRAME..FRAME + 2 {
                one(self, b * n + k);
                one(self, (n - 1 - b) * n + k);
                one(self, k * n + b);
                one(self, k * n + n - 1 - b);
            }
        }
        self.volume_out += out * (self.dx * self.dx) as f64;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(n: usize, f: impl Fn(usize, usize) -> f32) -> Sim {
        let mut z = vec![0.0; n * n];
        for j in 0..n { for i in 0..n { z[j * n + i] = f(i, j); } }
        Sim::new(n, 0.5, z)
    }

    fn bowl(n: usize) -> Sim {
        let c = n as f32 / 2.0;
        flat(n, |i, j| ((i as f32 - c).powi(2) + (j as f32 - c).powi(2)) * 0.002)
    }

    #[test]
    fn conserva_masa_y_no_da_negativos() {
        let mut s = bowl(128);
        s.add_spring(20.0, 32.0, 2.0);
        let p = Params { seep: 0.0, ..Default::default() };
        for _ in 0..1200 { s.step(&p); }
        assert!(s.h.iter().all(|h| *h >= 0.0 && h.is_finite()));
        let err = (s.volume() + s.volume_out - s.volume_in).abs() / s.volume_in;
        assert!(err < 0.002, "error de masa {err}");
        assert!(s.volume_out < 1.0, "se escapó por el borde {}", s.volume_out);
    }

    #[test]
    fn lago_quieto_se_duerme_y_queda_plano() {
        let mut s = bowl(128);
        s.add_spring(32.0, 32.0, 2.0);
        let p = Params { seep: 0.0, ..Default::default() };
        for _ in 0..600 { s.step(&p); }
        s.springs.clear();
        for _ in 0..12000 { s.step(&p); }
        let um = s.u.iter().chain(s.v.iter()).fold(0.0f32, |a, b| a.max(b.abs()));
        let dm = s.dhdt.iter().fold(0.0f32, |a, b| a.max(b.abs()));
        assert_eq!(s.active_tiles(), 0, "sigue despierto: velocidad {um} cambio {dm}");
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for i in 0..s.h.len() {
            if s.h[i] > 0.05 { lo = lo.min(s.eta[i]); hi = hi.max(s.eta[i]); }
        }
        assert!(hi - lo < 0.01, "desnivel {}", hi - lo);
    }

    #[test]
    fn el_frente_avanza_parejo_en_todas_direcciones() {
        // En un plano sin pendiente el charco tiene que ser redondo, no un rombo ni un cuadrado.
        let mut s = flat(192, |_, _| 0.0);
        s.add_spring(48.0, 48.0, 2.0);
        let p = Params { seep: 0.0, ..Default::default() };
        for _ in 0..300 { s.step(&p); }
        let c = 95.5;
        let reach = |dx: f32, dz: f32| {
            let mut r = 0.0;
            for k in 0..180 {
                let q = k as f32 * 0.5;
                let (i, j) = ((c + dx * q).round() as usize, (c + dz * q).round() as usize);
                if i >= 188 || j >= 188 || i < 4 || j < 4 { break; }
                if s.h[j * 192 + i] > 0.01 { r = q; }
            }
            r
        };
        let d = std::f32::consts::FRAC_1_SQRT_2;
        let (ax, di) = (reach(1.0, 0.0), reach(d, d));
        assert!(ax > 15.0 && (ax / di - 1.0).abs() < 0.12, "eje {ax} diagonal {di}");
    }

    #[test]
    fn rio_uniforme_da_la_velocidad_teorica() {
        // Canal con pendiente: u^2 = g h S / cf
        let mut s = flat(256, |i, j| (256 - i) as f32 * 0.5 * 0.02 + if j < 118 || j > 138 || i < 12 { 6.0 } else { 0.0 });
        s.add_spring(12.0, 64.0, 3.0);
        let p = Params { flow: 20.0, seep: 0.0, ..Default::default() };
        for _ in 0..6000 { s.step(&p); }
        let i = 128 * 256 + 200;
        let (h, u) = (s.h[i], s.u[i]);
        let teo = (G * h * 0.02 / p.friction).sqrt();
        assert!((u / teo - 1.0).abs() < 0.12, "h {h} u {u} teórica {teo}");
        let q: f32 = (100..156).map(|j| s.qx[j * 256 + 200]).sum::<f32>() * 0.5;
        assert!((q / 20.0 - 1.0).abs() < 0.05, "caudal {q}");
    }
}
