//! Llena el valle desde el manantial de arriba y guarda vistas cenitales (PPM).
use caudal_nucleo::{demo, sim::*};
use std::io::Write;
fn main() {
    let t = std::time::Instant::now();
    let w = demo::generate();
    println!("terreno en {:.0} ms, {} piedras, {} árboles", t.elapsed().as_secs_f64() * 1e3, w.rocks.len(), w.trees.len());
    let mut s = Sim::with_ground(demo::N, demo::DX, w.bed.clone(), w.ground.clone());
    s.add_spring(36.0, 27.0, 2.5);
    let p = Params::default();
    let dir = std::env::args().nth(1).unwrap_or(".".into());
    for k in 0..=12 {
        let mut img = Vec::with_capacity(demo::N * demo::N * 3);
        for i in 0..demo::N * demo::N {
            let l = w.light[i];
            let sp = w.splat[i];
            let mut c = [0.0f32; 3];
            for (q, col) in [[0.55, 0.4, 0.5], [0.45, 0.62, 0.25], [0.8, 0.7, 0.5]].iter().enumerate() {
                for e in 0..3 { c[e] += col[e] * sp[q] as f32 / 255.0 * l * 1.4; }
            }
            let h = s.h[i];
            if h > 0.02 {
                let a = 1.0 - (-h * 1.5f32).exp();
                let wc = [0.05, 0.6 - 0.12 * h.min(3.0), 0.75 - 0.08 * h.min(3.0)];
                for e in 0..3 { c[e] = c[e] * (1.0 - a) + wc[e] * a + s.foam[i] * 0.5; }
            }
            img.extend(c.iter().map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8));
        }
        let mut f = std::fs::File::create(format!("{dir}/m{k:02}.ppm")).unwrap();
        write!(f, "P6 {} {} 255\n", demo::N, demo::N).unwrap();
        f.write_all(&img).unwrap();
        let t = std::time::Instant::now();
        for _ in 0..900 { s.step(&p); }
        println!("{:4} s: {} bloques, {:.2} ms/paso, vol {:.0}, vmax {:.1}", (k + 1) * 15, s.active_tiles(), t.elapsed().as_secs_f64() * 1e3 / 900.0, s.volume(), s.u.iter().fold(0.0f32, |a, b| a.max(b.abs())));
    }
}
