//! Costo de armar la malla del valle lleno.
use caudal_nucleo::{demo, sim::*, surface::*};
fn main() {
    let w = demo::generate();
    let mut s = Sim::with_ground(demo::N, demo::DX, w.bed.clone(), w.ground.clone());
    s.add_spring(36.0, 27.0, 2.5);
    let p = Params::default();
    for k in 0..2 {
        for _ in 0..3600 { s.step(&p); }
        let mut f = Surface::new(&s, w.light.clone()); f.opaque = std::env::var("HONDO").map(|v| v.parse().unwrap()).unwrap_or(0.0);
        let mut fr = Frame::default();
        let v = View { eye: [120.0, 45.0, 120.0], ..Default::default() };
        f.build(&s, &v, &mut fr);
        let (mut a, mut b) = (0.0, 0.0);
        for _ in 0..120 {
            let t = std::time::Instant::now();
            s.step(&p); s.step(&p);
            a += t.elapsed().as_secs_f64();
            let t = std::time::Instant::now();
            f.build(&s, &v, &mut fr);
            b += t.elapsed().as_secs_f64();
        }
        print!("campos {:.2} emisión {:.2} | ", f.prof[0] / 0.121, f.prof[1] / 0.121);
        println!("{} min: vol {:.0} | {} bloques activos | paso {:.2} ms | malla {:.2} ms | {} vértices {} triángulos {} páginas",
            k + 1, s.volume(), s.active_tiles(), a / 240.0 * 1e3, b / 120.0 * 1e3, fr.verts, fr.tris, fr.used);
    }
}
