//! Prueba de todo junto visto de arriba: mar, río, barco, bombas y erosión.
use caudal_nucleo::{bodies::*, demo, ground::Rock, sim::*};
use std::io::Write;
fn main() {
    caudal_nucleo::simd::flush_tiny();
    let w = demo::generate();
    let n = demo::N;
    let mut s = Sim::with_ground(n, demo::DX, w.ground.clone(), w.ground.clone());
    s.hard = w.hard.clone();
    let rocks: Vec<Rock> = w.rocks.iter().enumerate().map(|(i, r)| Rock { x: r.x, z: r.z, r: r.r, squash: r.squash, id: i as i32 }).collect();
    s.add_rocks(&rocks);
    let same = s.z.iter().zip(&w.bed).filter(|(a, b)| (*a - *b).abs() > 1e-3).count();
    println!("celdas de lecho distintas al estampar piedras: {same}");
    s.add_spring(36.0, 27.0, 2.5);
    let p = Params { erosion: 0.4, flow: 24.0, ..Default::default() };
    let dir = std::env::args().nth(1).unwrap_or(".".into());
    s.sea.target = demo::SEA;
    s.sea.on = true;
    s.sea.height = 0.5;
    for k in 0..12 {
        if k == 6 { s.add_boat(1, 230.0, 228.0, 0.7, 5.0); s.bodies.boats[0].throttle = 1.0; s.bodies.boats[0].rudder = 0.25; }
        if k == 7 { s.throw(Shot { id: 5, kind: BOMB, p: [82.0, 45.0, 76.0], v: [0.0; 3], r: 1.0, fuse: 9.0, wet: false, squash: 1.0 }); }
        let sec = if k == 6 { 9.0 } else if k == 7 { 2.6 } else { 20.0 };
        s.prof = [0.0; 5];
        let t = std::time::Instant::now();
        let m = (sec * 60.0) as usize;
        for _ in 0..m { s.step(&p); }
        let e = 1e3 / m as f64;
        let f = s.fall.power.iter().cloned().fold([0.0f32; 4], |a, b| if b[0] > a[0] { b } else { a });
        let om = s.fall.ox.iter().zip(&s.fall.oz).map(|(a, b)| (a * a + b * b).sqrt()).fold(0.0f32, f32::max);
        println!("k{k}: {} bloques {:.2} ms/paso (mom {:.2} flujo {:.2} esp {:.2} resto {:.2} caídas {:.2}) vol {:.0} err {:.1} caída {:?} arco {:.2} mar {:.2}", s.active_tiles(), t.elapsed().as_secs_f64() * e,
            s.prof[0] * e, s.prof[1] * e, s.prof[2] * e, s.prof[3] * e, s.prof[4] * e, s.volume(), s.volume_in - s.volume_out - s.volume(), f, om, s.sea.level);
        for b in &s.bodies.boats { println!("   barco p {:.2?} v {:.2?} yaw {:.2} cab {:.2} rol {:.2} flota {:.2} agua {:?}", b.p, b.v, b.yaw, b.pitch, b.roll, b.afloat, s.level_at(b.p[0], b.p[2])); }
        for e in s.bodies.events.drain(..) { println!("   {e:?}"); }
        let mut img = Vec::with_capacity(n * n * 3);
        for i in 0..n * n {
            let (gx, gz) = if i > n && i % n > 0 { (s.ground[i] - s.ground[i - 1], s.ground[i] - s.ground[i - n]) } else { (0.0, 0.0) };
            let l = (0.62 + gx * 0.6 - gz * 0.6).clamp(0.15, 1.2);
            let sp = w.splat[i];
            let mut c = [0.0f32; 3];
            for (q, col) in [[0.55, 0.4, 0.5], [0.45, 0.62, 0.25], [0.85, 0.72, 0.5]].iter().enumerate() {
                for e in 0..3 { c[e] += col[e] * sp[q] as f32 / 255.0 * l * 1.4; }
            }
            let dz = s.ground[i] - s.ground0[i];
            c[0] += (dz.abs() * 1.2).min(0.5) * if dz < 0.0 { 1.0 } else { 0.0 };
            c[2] += (dz.abs() * 1.2).min(0.5) * if dz > 0.0 { 1.0 } else { 0.0 };
            let h = s.h[i];
            if h > 0.02 && i > n {
                let a = 1.0 - (-h * 1.5f32).exp();
                let sl = ((s.eta[i] - s.eta[i - 1]) - (s.eta[i] - s.eta[i - n])) * 2.5;
                let wc = [0.05, 0.6 - 0.12 * h.min(3.0) + sl, 0.75 - 0.08 * h.min(3.0) + sl];
                for e in 0..3 { c[e] = c[e] * (1.0 - a) + wc[e] * a + s.foam[i] * 0.7; }
            }
            img.extend(c.iter().map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8));
        }
        let mut f = std::fs::File::create(format!("{dir}/m{k:02}.ppm")).unwrap();
        write!(f, "P6 {n} {n} 255\n").unwrap();
        f.write_all(&img).unwrap();
    }
}
