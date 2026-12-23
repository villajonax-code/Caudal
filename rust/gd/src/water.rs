use crate::terrain::CaudalTerrain;
use caudal_nucleo::bodies::{Event, Shot, What, BOMB, STONE};
use caudal_nucleo::ground::Rock;
use caudal_nucleo::sim::{Params, Sim, TILE};
use caudal_nucleo::surface::{Frame, Page, Surface, View, ATTR_STRIDE, PAGE_INDEX, PAGE_VERTS};
use godot::classes::mesh::{ArrayFormat, ArrayType, PrimitiveType};
use godot::classes::image::Format;
use godot::classes::{ArrayMesh, Image, INode3D, Material, Node3D, RenderingServer};
use godot::prelude::*;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// Cada página rota entre tres mallas: nunca se escribe una que la GPU está usando.
const RING: usize = 3;

enum Cmd {
    Spring(f32, f32, f32),
    ClearSprings,
    Reset,
    Hard(Vec<f32>),
    Rocks(Vec<Rock>),
    Sculpt(f32, f32, f32, f32),
    Shot(Shot),
    Explode([f32; 3], f32),
    Boat(i32, f32, f32, f32, f32),
    Drive(i32, f32, f32),
    NoBoats,
    Restore(Vec<Rock>),
    Pick(i32, [f32; 3], [f32; 3]),
    /// Avanza justo este tiempo y entrega la malla: para grabar video cuadro a cuadro.
    Advance(f32),
}

#[derive(Clone, Copy, Default)]
struct Stats {
    step_ms: f32,
    mesh_ms: f32,
    steps: u32,
    active_tiles: u32,
    verts: u32,
    tris: u32,
    volume: f64,
    springs: u32,
    /// Tiempo simulado / tiempo real pedido: menos de 1 = el procesador no llega.
    pace: f32,
    /// Nivel del agua bajo la cámara (o el fondo si está seco).
    eye_level: f32,
    sea_level: f32,
    sea_time: f32,
    /// Cascada, corriente, mar y orilla mansa: volumen 0..1 y de dónde viene.
    sound: [[f32; 4]; 4],
    boats: u32,
}

/// Fila de `bodies()`: id, tipo, posición, giro, cabeceo, rolido, velocidad, dato.
type Row = [f32; 12];

/// Lo que el hilo del agua le cuenta al juego.
#[derive(Default)]
struct News {
    events: Vec<Event>,
    picks: Vec<(i32, Option<([f32; 3], f32)>)>,
    /// Bloque y sus 16x16 alturas nuevas de suelo.
    patches: Vec<(u32, Vec<f32>)>,
    bodies: Vec<Row>,
    bodies_at: Option<Instant>,
}

struct Shared {
    cmds: Vec<Cmd>,
    params: Params,
    speed: f32,
    paused: bool,
    view: View,
    view_rev: u32,
    ready: Option<Frame>,
    spare: Vec<Frame>,
    stats: Stats,
    mesh_hz: f32,
    quit: bool,
    sea: (bool, f32, f32),
    news: News,
}

struct Link {
    m: Mutex<Shared>,
    cv: Condvar,
}

/// Qué se oye desde la cámara: suma las caídas, los rápidos, la rompiente y la orilla
/// mansa que hay alrededor, con su dirección.
fn listen(sim: &Sim, eye: [f32; 3]) -> [[f32; 4]; 4] {
    let mut o = [[0.0f32; 4]; 4];
    let ts = TILE as f32 * sim.dx;
    let mut add = |k: usize, e: f32, p: [f32; 3], near: f32| {
        let d2 = (p[0] - eye[0]).powi(2) + (p[1] - eye[1]).powi(2) + (p[2] - eye[2]).powi(2);
        let w = e / (1.0 + d2 / (near * near));
        o[k][0] += w;
        for q in 0..3 {
            o[k][q + 1] += w * p[q];
        }
    };
    let sea = sim.sea.level;
    for t in 0..sim.tn * sim.tn {
        if !sim.wet[t] {
            continue;
        }
        let f = sim.fall.power[t];
        if f[0] > 0.3 {
            add(0, f[0] * 0.012, [f[1], f[2], f[3]], 16.0);
        }
        let (ti, tj) = (t % sim.tn, t / sim.tn);
        let (mut run, mut surfz, mut calm) = (0.0, 0.0, 0.0);
        for (a, b) in [(4, 4), (12, 4), (4, 12), (12, 12), (8, 8)] {
            let k = (tj * TILE + b) * sim.n + ti * TILE + a;
            let h = sim.h[k];
            if h < 0.04 {
                continue;
            }
            let v = (sim.u[k] * sim.u[k] + sim.v[k] * sim.v[k]).sqrt();
            if sim.z[k] < sea && sim.z[k] > sea - 1.6 {
                surfz += 0.05 + sim.foam[k] * 0.35 + (v * 0.10).min(0.3);
            } else {
                run += (h.min(0.8) * (v - 0.7).max(0.0)).min(3.0);
                if v < 0.6 && h < 1.4 {
                    calm += 0.12;
                }
            }
        }
        let c = [(ti as f32 + 0.5) * ts, sim.eta[(tj * TILE + 8) * sim.n + ti * TILE + 8], (tj as f32 + 0.5) * ts];
        if run > 0.0 { add(1, run * 0.07, c, 10.0) }
        if surfz > 0.0 { add(2, surfz * 0.5, c, 22.0) }
        if calm > 0.0 { add(3, calm * 0.6, c, 9.0) }
    }
    for v in &mut o {
        if v[0] > 1.0e-5 {
            for q in 1..4 {
                v[q] /= v[0];
            }
        }
        // Sube rápido al principio y nunca satura.
        v[0] = 1.0 - (-v[0] * 1.6).exp();
    }
    o
}

fn collect(sim: &mut Sim, news: &mut News, speed: f32, acc: f32, touched: &mut Vec<u32>, min: f32) {
    news.events.append(&mut sim.bodies.events);
    news.bodies.clear();
    for s in &sim.bodies.shots {
        news.bodies.push([s.id as f32, s.kind as f32, s.p[0], s.p[1], s.p[2], 0.0, 0.0, 0.0, s.v[0], s.v[1], s.v[2], s.r]);
    }
    for b in &sim.bodies.boats {
        news.bodies.push([b.id as f32, 2.0, b.p[0], b.p[1], b.p[2], b.yaw, b.pitch, b.roll, b.v[0], b.v[1], b.v[2], b.afloat]);
    }
    let back = Duration::from_secs_f32((acc / speed.max(0.05)).clamp(0.0, 0.05));
    news.bodies_at = Instant::now().checked_sub(back);
    if news.patches.len() < 24 {
        sim.take_touched(12, min, touched);
        let n = sim.n;
        for &t in touched.iter() {
            let (ti, tj) = (t as usize % sim.tn, t as usize / sim.tn);
            let mut v = Vec::with_capacity(TILE * TILE);
            for j in 0..TILE {
                let a = (tj * TILE + j) * n + ti * TILE;
                v.extend_from_slice(&sim.ground[a..a + TILE]);
            }
            news.patches.push((t, v));
        }
    }
}

fn worker(link: Arc<Link>, mut sim: Sim, light: Vec<f32>) {
    caudal_nucleo::simd::flush_tiny();
    let mut surf = Surface::new(&sim, light);
    let mut touched = Vec::new();
    let mut ears = 0u32;
    let mut slow_patch = Instant::now();
    let mut last = Instant::now();
    let mut acc = 0.0f32;
    let mut last_mesh = Instant::now() - Duration::from_secs(1);
    let mut mesh_step = u32::MAX;
    let mut mesh_view = u32::MAX;
    let mut st = Stats::default();
    let mut frame = Frame::default();
    let mut vol_t = 0u32;
    let mut manual = 0.0f32;
    loop {
        let (cmds, p, speed, paused, view, rev, want, hz);
        {
            let mut g = link.m.lock().unwrap();
            if g.quit {
                return;
            }
            cmds = std::mem::take(&mut g.cmds);
            p = g.params;
            speed = g.speed;
            paused = g.paused;
            view = g.view;
            rev = g.view_rev;
            want = g.ready.is_none();
            hz = g.mesh_hz;
            sim.sea.on = g.sea.0;
            sim.sea.target = g.sea.1;
            sim.sea.height = g.sea.2;
            g.stats = st;
        }
        for c in cmds {
            match c {
                Cmd::Advance(t) => {
                    manual += t * speed;
                    while manual >= p.dt {
                        sim.step(&p);
                        manual -= p.dt;
                    }
                    surf.build(&sim, &view, &mut frame);
                    st.steps = sim.step_count;
                    st.volume = sim.volume();
                    st.sea_level = sim.sea.level;
                    st.sea_time = sim.sea.time;
                    st.sound = listen(&sim, view.eye);
                    let at = |v: f32| ((v / sim.dx) as i64).clamp(4, sim.n as i64 - 5) as usize;
                    st.eye_level = sim.eta[at(view.eye[2]) * sim.n + at(view.eye[0])];
                    let mut g = link.m.lock().unwrap();
                    g.stats = st;
                    collect(&mut sim, &mut g.news, speed, manual, &mut touched, 0.02);
                    let next = g.spare.pop().unwrap_or_default();
                    g.ready = Some(std::mem::replace(&mut frame, next));
                }
                Cmd::Hard(v) => sim.hard = v,
                Cmd::Rocks(v) => sim.add_rocks(&v),
                Cmd::Sculpt(x, z, r, a) => sim.sculpt(x, z, r, a),
                Cmd::Shot(s) => sim.throw(s),
                Cmd::Explode(p, a) => sim.explode(p, a),
                Cmd::Boat(id, x, z, yaw, len) => sim.add_boat(id, x, z, yaw, len),
                Cmd::Drive(id, t, r) => {
                    if let Some(b) = sim.bodies.boats.iter_mut().find(|b| b.id == id) {
                        b.throttle = t.clamp(-1.0, 1.0);
                        b.rudder = r.clamp(-1.0, 1.0);
                    }
                }
                Cmd::NoBoats => sim.bodies.boats.clear(),
                Cmd::Restore(v) => {
                    sim.bodies.shots.clear();
                    sim.restore_ground(&v);
                }
                Cmd::Pick(id, o, d) => {
                    let p = sim.pick(o, d);
                    link.m.lock().unwrap().news.picks.push((id, p));
                }
                Cmd::Spring(x, z, r) => sim.add_spring(x, z, r),
                Cmd::ClearSprings => sim.springs.clear(),
                Cmd::Reset => {
                    sim.clear();
                    surf.invalidate();
                    acc = 0.0;
                }
            }
            st.springs = sim.springs.len() as u32;
        }
        let now = Instant::now();
        let real = (now - last).as_secs_f32().min(0.25);
        last = now;
        let mut done = 0;
        if !paused {
            acc += real * speed;
            // Tope de trabajo por vuelta: si no llega, el agua va más lenta pero el juego no se traba.
            let budget = Duration::from_millis(24);
            while acc >= p.dt {
                sim.step(&p);
                acc -= p.dt;
                done += 1;
                if now.elapsed() > budget {
                    let lost = (acc / p.dt).floor();
                    acc -= lost * p.dt;
                    let ideal = done as f32 + lost;
                    st.pace += 0.1 * (done as f32 / ideal - st.pace);
                    break;
                }
            }
            if done > 0 {
                let ms = now.elapsed().as_secs_f32() * 1000.0 / done as f32;
                st.step_ms += 0.1 * (ms - st.step_ms);
                if acc < p.dt {
                    st.pace += 0.02 * (1.0 - st.pace);
                }
            }
        }
        let at = |v: f32| ((v / sim.dx) as i64).clamp(4, sim.n as i64 - 5) as usize;
        st.eye_level = sim.eta[at(view.eye[2]) * sim.n + at(view.eye[0])];
        st.steps = sim.step_count;
        st.active_tiles = sim.active_tiles() as u32;
        st.sea_level = sim.sea.level;
        st.sea_time = sim.sea.time - acc;
        st.boats = sim.bodies.boats.len() as u32;
        vol_t += 1;
        if vol_t % 60 == 0 {
            st.volume = sim.volume();
        }
        ears += 1;
        if ears % 8 == 0 {
            st.sound = listen(&sim, view.eye);
        }
        if done > 0 || !sim.bodies.events.is_empty() || sim.touched.iter().any(|t| *t > 0.02) {
            // La erosión lenta se avisa cada tanto; una bomba o el pincel, enseguida.
            let slow = slow_patch.elapsed().as_secs_f32() > 0.25;
            if slow {
                slow_patch = Instant::now();
            }
            let mut g = link.m.lock().unwrap();
            collect(&mut sim, &mut g.news, speed, acc, &mut touched, if slow { 0.03 } else { 0.12 });
        }
        let dirty = mesh_step != sim.step_count || mesh_view != rev;
        if want && dirty && last_mesh.elapsed().as_secs_f32() > 0.92 / hz {
            let t = Instant::now();
            last_mesh = t;
            surf.build(&sim, &view, &mut frame);
            mesh_step = sim.step_count;
            mesh_view = rev;
            st.mesh_ms += 0.1 * (t.elapsed().as_secs_f32() * 1000.0 - st.mesh_ms);
            st.verts = frame.verts as u32;
            st.tris = frame.tris as u32;
            let mut g = link.m.lock().unwrap();
            let next = g.spare.pop().unwrap_or_default();
            g.ready = Some(std::mem::replace(&mut frame, next));
        }
        // Duerme hasta el próximo paso.
        let left = ((p.dt - acc) / speed.max(0.05)).clamp(0.0005, 0.012);
        let g = link.m.lock().unwrap();
        if g.cmds.is_empty() && !g.quit {
            let _ = link.cv.wait_timeout(g, Duration::from_secs_f32(left)).unwrap();
        }
    }
}

struct PageGpu {
    inst: Rid,
    mesh: [Gd<ArrayMesh>; RING],
    /// Índices escritos la última vez en cada malla: el resto queda en cero.
    idx: [usize; RING],
}

/// Agua simulada sobre un mapa de alturas.
///
/// `setup(alturas, luz, n, celda)` y después `add_spring(x, z, radio)`.
#[derive(GodotClass)]
#[class(base=Node3D)]
struct CaudalWater {
    base: Base<Node3D>,
    /// Caudal de cada manantial en m3/s.
    #[export]
    flow: f32,
    /// Corriente 0..1: a más corriente, menos roce del lecho.
    #[export]
    current: f32,
    /// Velocidad del tiempo del agua.
    #[export]
    speed: f32,
    #[export]
    paused: bool,
    /// Escala las distancias de detalle (1 = normal).
    #[export]
    detail: f32,
    /// Mallas nuevas por segundo; entre medio el shader interpola.
    #[export]
    mesh_hz: f32,
    /// El agua avanza con el reloj del juego y no con el real. Más lento: solo para grabar.
    #[export]
    manual: bool,
    /// Cuánto gasta el agua el suelo, 0..1.
    #[export]
    erosion: f32,
    /// El mar entra por el borde del mapa donde el fondo está debajo de `sea_level`.
    #[export]
    sea: bool,
    #[export]
    sea_level: f32,
    /// Altura de las olas del mar, m.
    #[export]
    sea_waves: f32,
    /// Terreno que se redibuja cuando el suelo cambia.
    #[export]
    terrain: Option<Gd<CaudalTerrain>>,
    bodies: Vec<Row>,
    bodies_at: Option<Instant>,
    material: Option<Gd<Material>>,
    link: Option<Arc<Link>>,
    thread: Option<std::thread::JoinHandle<()>>,
    pages: Vec<PageGpu>,
    ring: usize,
    age: f32,
    upload_ms: f32,
    uploads: u32,
    ground: Vec<f32>,
    n: usize,
    dx: f32,
    last_eye: Vector3,
    last_dir: Vector3,
}

#[godot_api]
impl INode3D for CaudalWater {
    fn init(base: Base<Node3D>) -> Self {
        CaudalWater {
            base,
            flow: 20.0,
            current: 0.5,
            speed: 1.0,
            paused: false,
            detail: 1.0,
            mesh_hz: 30.0,
            manual: false,
            erosion: 0.0,
            sea: false,
            sea_level: 0.0,
            sea_waves: 0.5,
            terrain: None,
            bodies: Vec::new(),
            bodies_at: None,
            material: None,
            link: None,
            thread: None,
            pages: Vec::new(),
            ring: 0,
            age: 0.0,
            upload_ms: 0.0,
            uploads: 0,
            ground: Vec::new(),
            n: 0,
            dx: 1.0,
            last_eye: Vector3::ZERO,
            last_dir: Vector3::ZERO,
        }
    }

    fn process(&mut self, dt: f64) {
        self.tick(dt as f32);
    }

    fn exit_tree(&mut self) {
        self.stop();
    }
}

impl Drop for CaudalWater {
    fn drop(&mut self) {
        self.stop();
    }
}

fn row_rocks(rows: &PackedFloat32Array) -> Vec<Rock> {
    rows.as_slice().chunks_exact(5).map(|r| Rock { x: r[0], z: r[1], r: r[2], squash: r[3], id: r[4] as i32 }).collect()
}

fn v3(a: [f32; 3]) -> Vector3 {
    Vector3::new(a[0], a[1], a[2])
}
fn a3(v: Vector3) -> [f32; 3] {
    [v.x, v.y, v.z]
}

#[godot_api]
impl CaudalWater {
    /// Explosión: posición, tamaño y profundidad del agua (0 = en seco).
    #[signal]
    fn exploded(at: Vector3, size: f32, depth: f32);
    /// Algo entró al agua.
    #[signal]
    fn splashed(at: Vector3, size: f32);
    /// Una piedra tirada con `drop_rock` se asentó.
    #[signal]
    fn rock_landed(id: i64, at: Vector3, radius: f32);
    #[signal]
    fn rock_destroyed(id: i64);
    /// El suelo cambió dentro de este rectángulo (x, z).
    #[signal]
    fn ground_changed(area: Rect2);
    /// Respuesta a `pick`. Sin choque, `at` es Vector3.INF.
    #[signal]
    fn picked(id: i64, at: Vector3, depth: f32);
    #[signal]
    fn body_lost(id: i64);

    /// Dureza del suelo por celda, 0..1: 1 no se erosiona.
    #[func]
    fn set_hardness(&mut self, v: PackedFloat32Array) {
        if v.len() == self.n * self.n {
            self.send(Cmd::Hard(v.to_vec()));
        }
    }

    /// Piedras de la escena, filas de 5: x, z, radio, achatado (0..1), id.
    #[func]
    fn add_rocks(&mut self, rows: PackedFloat32Array) {
        self.send(Cmd::Rocks(row_rocks(&rows)));
    }

    /// Pincel de terreno: `amount` metros en el centro, negativo cava.
    #[func]
    fn sculpt(&mut self, x: f32, z: f32, radius: f32, amount: f32) {
        self.send(Cmd::Sculpt(x, z, radius.clamp(0.5, 20.0), amount.clamp(-3.0, 3.0)));
    }

    #[func]
    fn throw_bomb(&mut self, id: i64, from: Vector3, velocity: Vector3, size: f32) {
        self.send(Cmd::Shot(Shot { id: id as i32, kind: BOMB, p: a3(from), v: a3(velocity), r: size.clamp(0.3, 3.0), fuse: 9.0, wet: false, squash: 1.0 }));
    }

    #[func]
    fn drop_rock(&mut self, id: i64, from: Vector3, velocity: Vector3, radius: f32, squash: f32) {
        self.send(Cmd::Shot(Shot { id: id as i32, kind: STONE, p: a3(from), v: a3(velocity), r: radius.clamp(0.3, 5.0), fuse: 1.0e9, wet: false, squash }));
    }

    /// Explosión inmediata.
    #[func]
    fn explode(&mut self, at: Vector3, size: f32) {
        self.send(Cmd::Explode(a3(at), size.clamp(0.3, 3.0)));
    }

    #[func]
    fn add_boat(&mut self, id: i64, x: f32, z: f32, yaw: f32, length: f32) {
        self.send(Cmd::Boat(id as i32, x, z, yaw, length.clamp(2.0, 12.0)));
    }

    /// Acelerador y timón, -1..1.
    #[func]
    fn drive_boat(&mut self, id: i64, throttle: f32, rudder: f32) {
        self.send(Cmd::Drive(id as i32, throttle, rudder));
    }

    #[func]
    fn clear_boats(&mut self) {
        self.send(Cmd::NoBoats);
    }

    /// Vuelve al suelo del arranque, con estas piedras.
    #[func]
    fn restore_ground(&mut self, rocks: PackedFloat32Array) {
        self.send(Cmd::Restore(row_rocks(&rocks)));
    }

    /// Rayo contra el agua o el suelo; contesta con la señal `picked`.
    #[func]
    fn pick(&mut self, id: i64, from: Vector3, dir: Vector3) {
        self.send(Cmd::Pick(id as i32, a3(from), a3(dir)));
    }

    /// Bombas (0), piedras en el aire (1) y barcos (2), llevados al instante del cuadro.
    /// Filas de 12: id, tipo, x, y, z, giro, cabeceo, rolido, vx, vy, vz, dato.
    #[func]
    fn bodies(&self) -> PackedFloat32Array {
        let t = match self.bodies_at {
            Some(t) if !self.paused && !self.manual => (t.elapsed().as_secs_f32() * self.speed).min(0.06),
            _ => 0.0,
        };
        let mut o = Vec::with_capacity(self.bodies.len() * 12);
        for r in &self.bodies {
            let mut r = *r;
            for q in 0..3 {
                r[2 + q] += r[8 + q] * t;
            }
            o.extend_from_slice(&r);
        }
        PackedFloat32Array::from(o)
    }

    /// Lo que se oye desde la cámara. Filas de 4: volumen 0..1, x, y, z.
    /// En orden: cascada, corriente, mar, orilla mansa.
    #[func]
    fn sound_sources(&self) -> PackedFloat32Array {
        let s = self.link.as_ref().map(|l| l.m.lock().unwrap().stats.sound).unwrap_or_default();
        PackedFloat32Array::from(s.concat())
    }

    /// Arranca en seco. `heights` es lo que siente el agua: n*n muestras en el centro
    /// de cada celda (n múltiplo de 16), con las piedras incluidas. `ground` es el suelo
    /// que se ve, sin piedras, y `light` la luz horneada 0..1; los dos pueden ir vacíos.
    #[func]
    fn setup(&mut self, heights: PackedFloat32Array, ground: PackedFloat32Array, light: PackedFloat32Array, n: i64, cell: f32) -> bool {
        let n = n as usize;
        if n < 32 || n % 16 != 0 || heights.len() != n * n || cell <= 0.0 {
            godot_error!("CaudalWater.setup: hacen falta n*n alturas con n múltiplo de 16");
            return false;
        }
        self.stop();
        self.ground = if ground.len() == n * n { ground.to_vec() } else { heights.to_vec() };
        self.n = n;
        self.dx = cell;
        let sim = Sim::with_ground(n, cell, heights.to_vec(), ground.to_vec());
        let link = Arc::new(Link {
            m: Mutex::new(Shared {
                cmds: Vec::new(),
                params: Params::default(),
                speed: 1.0,
                paused: false,
                view: View::default(),
                view_rev: 0,
                ready: None,
                spare: Vec::new(),
                stats: Stats { pace: 1.0, ..Default::default() },
                mesh_hz: 30.0,
                quit: false,
                sea: (false, 0.0, 0.5),
                news: News::default(),
            }),
            cv: Condvar::new(),
        });
        let (l2, light) = (link.clone(), light.to_vec());
        self.thread = std::thread::Builder::new().name("caudal".into()).spawn(move || worker(l2, sim, light)).ok();
        self.link = Some(link);
        self.thread.is_some()
    }

    /// Textura única que usa el shader (vetas, nubes y normal), calculada al arrancar.
    #[func]
    fn detail_image(size: i64) -> Option<Gd<Image>> {
        let size = size.clamp(64, 1024) as i32;
        let d = PackedByteArray::from(caudal_nucleo::texture::detail(size as usize));
        let mut im = Image::create_from_data(size, size, false, Format::RGBA8, &d)?;
        im.generate_mipmaps();
        Some(im)
    }

    #[func]
    fn set_material(&mut self, m: Option<Gd<Material>>) {
        self.material = m;
        let rid = self.material.as_ref().map(|m| m.get_rid()).unwrap_or(Rid::Invalid);
        let mut rs = RenderingServer::singleton();
        for p in &self.pages {
            rs.instance_geometry_set_material_override(p.inst, rid);
        }
    }

    /// Manantial infinito en coordenadas locales.
    #[func]
    fn add_spring(&mut self, x: f32, z: f32, radius: f32) {
        self.send(Cmd::Spring(x, z, radius));
    }

    #[func]
    fn clear_springs(&mut self) {
        self.send(Cmd::ClearSprings);
    }

    /// Saca toda el agua. Los manantiales también.
    #[func]
    fn reset(&mut self) {
        self.send(Cmd::Reset);
    }

    #[func]
    fn ground_height(&self, x: f32, z: f32) -> f32 {
        let n = self.n;
        if n == 0 {
            return 0.0;
        }
        let f = |v: f32| (v / self.dx - 0.5).clamp(0.0, n as f32 - 1.001);
        let (fx, fz) = (f(x), f(z));
        let (i, j) = (fx as usize, fz as usize);
        let (tx, tz) = (fx - i as f32, fz - j as f32);
        let g = |i: usize, j: usize| self.ground[j * n + i];
        (g(i, j) * (1.0 - tx) + g(i + 1, j) * tx) * (1.0 - tz) + (g(i, j + 1) * (1.0 - tx) + g(i + 1, j + 1) * tx) * tz
    }

    /// Dónde pega un rayo contra el terreno. Vector3.INF si no pega.
    #[func]
    fn raycast(&self, from: Vector3, dir: Vector3) -> Vector3 {
        let size = self.n as f32 * self.dx;
        let d = dir.normalized_or_zero();
        let (mut t, mut prev) = (0.0f32, 0.0f32);
        while t < 1500.0 {
            let p = from + d * t;
            let inside = p.x > 0.0 && p.z > 0.0 && p.x < size && p.z < size;
            let gap = p.y - self.ground_height(p.x, p.z);
            if inside && gap <= 0.0 {
                let (mut a, mut b) = (prev, t);
                for _ in 0..12 {
                    let m = 0.5 * (a + b);
                    let q = from + d * m;
                    if q.y > self.ground_height(q.x, q.z) { a = m } else { b = m }
                }
                return from + d * b;
            }
            prev = t;
            t += if inside { (gap * 0.4).clamp(0.2, 6.0) } else { 2.0 };
        }
        Vector3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY)
    }

    /// Mediciones para el contador en pantalla.
    #[func]
    fn stats(&self) -> VarDictionary {
        let s = self.link.as_ref().map(|l| l.m.lock().unwrap().stats).unwrap_or_default();
        vdict! {
            "step_ms" => s.step_ms, "mesh_ms" => s.mesh_ms, "upload_ms" => self.upload_ms, "uploads" => self.uploads,
            "active_tiles" => s.active_tiles, "verts" => s.verts, "tris" => s.tris, "volume" => s.volume,
            "springs" => s.springs, "pace" => s.pace, "sim_time" => s.steps as f64 / 60.0, "pages" => self.pages.len() as i64,
            "sea_level" => s.sea_level, "sea_time" => s.sea_time, "boats" => s.boats,
        }
    }

    /// Nivel del agua justo debajo de la cámara: para no meterla bajo la superficie.
    #[func]
    fn level_under_camera(&self) -> f32 {
        self.link.as_ref().map(|l| l.m.lock().unwrap().stats.eye_level).unwrap_or(-1.0e6)
    }

    fn send(&mut self, c: Cmd) {
        if let Some(l) = &self.link {
            l.m.lock().unwrap().cmds.push(c);
            l.cv.notify_one();
        }
    }

    fn stop(&mut self) {
        if let Some(l) = self.link.take() {
            l.m.lock().unwrap().quit = true;
            l.cv.notify_one();
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        let mut rs = RenderingServer::singleton();
        for p in self.pages.drain(..) {
            rs.free_rid(p.inst);
        }
    }

    fn tick(&mut self, dt: f32) {
        self.age = (self.age + dt * self.speed * if self.paused { 0.0 } else { 1.0 }).min(0.08);
        let Some(link) = self.link.clone() else { return };
        let cam = self.base().get_viewport().and_then(|v| v.get_camera_3d());
        let mut view = None;
        if let Some(cam) = cam {
            let inv = self.base().get_global_transform().affine_inverse();
            let xf = cam.get_global_transform();
            let eye = inv * xf.origin;
            let dir = xf.basis.col_c();
            // Vista nueva solo si la cámara se movió: agua quieta y cámara quieta no cuestan nada.
            if (eye - self.last_eye).length() > 0.02 || (dir - self.last_dir).length() > 0.002 {
                self.last_eye = eye;
                self.last_dir = dir;
                let mut v = View { eye: [eye.x, eye.y, eye.z], use_planes: true, ..Default::default() };
                for (k, p) in cam.get_frustum().iter_shared().enumerate().take(6) {
                    let p = inv * p;
                    v.planes[k] = [p.normal.x, p.normal.y, p.normal.z, p.d];
                }
                let s = self.detail;
                v.lod = [22.0 * s, 60.0 * s, 150.0 * s];
                view = Some(v);
            }
        }
        let got;
        let news;
        {
            let mut g = link.m.lock().unwrap();
            g.params.flow = self.flow.max(0.0);
            // 0 = lecho rugoso y agua mansa, 1 = lecho liso y agua rápida.
            g.params.friction = 0.05 * (0.06f32).powf(self.current.clamp(0.0, 1.0));
            g.params.erosion = self.erosion.clamp(0.0, 2.0);
            g.sea = (self.sea, self.sea_level, self.sea_waves.clamp(0.0, 2.1));
            g.speed = self.speed.clamp(0.0, 8.0);
            g.paused = self.paused || self.manual;
            g.mesh_hz = self.mesh_hz.clamp(5.0, 120.0);
            if let Some(v) = view {
                g.view = v;
                g.view_rev = g.view_rev.wrapping_add(1);
            }
            if self.manual {
                g.ready = None;
                g.cmds.push(Cmd::Advance(dt));
                link.cv.notify_one();
                while g.ready.is_none() {
                    g = link.cv.wait_timeout(g, Duration::from_micros(300)).unwrap().0;
                }
            }
            got = g.ready.take();
            news = News {
                events: std::mem::take(&mut g.news.events),
                picks: std::mem::take(&mut g.news.picks),
                patches: std::mem::take(&mut g.news.patches),
                bodies: Vec::new(),
                bodies_at: g.news.bodies_at,
            };
            self.bodies.clear();
            self.bodies.extend_from_slice(&g.news.bodies);
        }
        self.bodies_at = news.bodies_at;
        self.tell(news);
        if let Some(f) = got {
            let t = Instant::now();
            self.upload(&f);
            self.upload_ms += 0.1 * (t.elapsed().as_secs_f32() * 1000.0 - self.upload_ms);
            self.uploads += 1;
            self.age = 0.0;
            let mut g = link.m.lock().unwrap();
            if g.spare.len() < 2 {
                g.spare.push(f);
            }
        }
        if let Some(m) = &self.material {
            RenderingServer::singleton().material_set_param(m.get_rid(), "age", &self.age.to_variant());
        }
    }

    /// Aplica los cambios de suelo y emite las señales.
    fn tell(&mut self, news: News) {
        if !news.patches.is_empty() {
            let n = self.n;
            let tn = n / TILE;
            let mut area = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
            let ts = TILE as f32 * self.dx;
            for (t, v) in &news.patches {
                let (ti, tj) = (*t as usize % tn, *t as usize / tn);
                for j in 0..TILE {
                    let a = (tj * TILE + j) * n + ti * TILE;
                    self.ground[a..a + TILE].copy_from_slice(&v[j * TILE..j * TILE + TILE]);
                }
                area[0] = area[0].min(ti as f32 * ts);
                area[1] = area[1].min(tj as f32 * ts);
                area[2] = area[2].max((ti + 1) as f32 * ts);
                area[3] = area[3].max((tj + 1) as f32 * ts);
            }
            if let Some(t) = &mut self.terrain {
                t.bind_mut().patch(&news.patches);
            }
            let r = Rect2::new(Vector2::new(area[0], area[1]), Vector2::new(area[2] - area[0], area[3] - area[1]));
            self.signals().ground_changed().emit(r);
        }
        for e in news.events {
            let p = v3(e.p);
            match e.what {
                What::Blast => self.signals().exploded().emit(p, e.a, 0.0),
                What::WaterBlast => self.signals().exploded().emit(p, e.a, e.b),
                What::Splash => self.signals().splashed().emit(p, e.a),
                What::Landed => self.signals().rock_landed().emit(e.id as i64, p, e.a),
                What::RockGone => self.signals().rock_destroyed().emit(e.id as i64),
                What::Lost => self.signals().body_lost().emit(e.id as i64),
            }
        }
        for (id, p) in news.picks {
            let (at, d) = p.map(|(a, d)| (v3(a), d)).unwrap_or((Vector3::splat(f32::INFINITY), 0.0));
            self.signals().picked().emit(id as i64, at, d);
        }
    }

    fn new_page(&mut self) -> PageGpu {
        let mut rs = RenderingServer::singleton();
        let make = || {
            let mut m = ArrayMesh::new_gd();
            let mut a = VarArray::new();
            a.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
            let mut v = PackedVector3Array::new();
            v.resize(PAGE_VERTS);
            let mut c = PackedColorArray::new();
            c.resize(PAGE_VERTS);
            let mut uv = PackedVector2Array::new();
            uv.resize(PAGE_VERTS);
            let mut ix = PackedInt32Array::new();
            ix.resize(PAGE_INDEX);
            a.set(ArrayType::VERTEX.ord() as usize, &v.to_variant());
            a.set(ArrayType::COLOR.ord() as usize, &c.to_variant());
            a.set(ArrayType::TEX_UV.ord() as usize, &uv.to_variant());
            a.set(ArrayType::TEX_UV2.ord() as usize, &uv.to_variant());
            a.set(ArrayType::INDEX.ord() as usize, &ix.to_variant());
            m.add_surface_from_arrays_ex(PrimitiveType::TRIANGLES, &a).flags(ArrayFormat::FLAG_USE_DYNAMIC_UPDATE).done();
            m
        };
        let mesh = [make(), make(), make()];
        let inst = rs.instance_create();
        let world = self.base().get_world_3d().unwrap();
        rs.instance_set_scenario(inst, world.get_scenario());
        rs.instance_set_base(inst, mesh[0].get_rid());
        let s = self.n as f32 * self.dx;
        rs.instance_set_custom_aabb(inst, Aabb::new(Vector3::new(0.0, -500.0, 0.0), Vector3::new(s, 1000.0, s)));
        rs.instance_geometry_set_cast_shadows_setting(inst, godot::classes::rendering_server::ShadowCastingSetting::OFF);
        rs.instance_set_transform(inst, self.base().get_global_transform());
        if let Some(m) = &self.material {
            rs.instance_geometry_set_material_override(inst, m.get_rid());
        }
        PageGpu { inst, mesh, idx: [0; RING] }
    }

    fn upload(&mut self, f: &Frame) {
        while self.pages.len() < f.used {
            let p = self.new_page();
            self.pages.push(p);
        }
        self.ring = (self.ring + 1) % RING;
        let r = self.ring;
        let mut rs = RenderingServer::singleton();
        for (k, g) in self.pages.iter_mut().enumerate() {
            let on = k < f.used && !f.pages[k].idx.is_empty();
            rs.instance_set_visible(g.inst, on);
            if !on {
                continue;
            }
            let p: &Page = &f.pages[k];
            debug_assert_eq!(p.attr.len() / ATTR_STRIDE, p.pos.len() / 3);
            let rid = g.mesh[r].get_rid();
            rs.mesh_surface_update_vertex_region(rid, 0, 0, &bytes(&p.pos));
            rs.mesh_surface_update_attribute_region(rid, 0, 0, &PackedByteArray::from(p.attr.as_slice()));
            // El sobrante de la vez pasada se vuelve triángulos nulos.
            let len = p.idx.len().max(g.idx[r]);
            let mut ib = PackedByteArray::new();
            ib.resize(len * 2);
            let s = ib.as_mut_slice();
            s[..p.idx.len() * 2].copy_from_slice(as_bytes(&p.idx));
            s[p.idx.len() * 2..].fill(0);
            rs.mesh_surface_update_index_region(rid, 0, 0, &ib);
            g.idx[r] = p.idx.len();
            rs.instance_set_base(g.inst, rid);
        }
    }
}

fn as_bytes<T: Copy>(v: &[T]) -> &[u8] {
    // Solo f32 y u16: sin relleno, y Android/Windows/Linux son little endian.
    unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, std::mem::size_of_val(v)) }
}

fn bytes(v: &[f32]) -> PackedByteArray {
    PackedByteArray::from(as_bytes(v))
}
