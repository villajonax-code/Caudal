//! Cuánto cuesta en el procesador cada agregado de la 1.1, en la PC que corre esto.
use caudal_nucleo::{demo, ripple::Ripples, sim::*, spray::Spray, surface::*, watermap::*};
use std::time::Instant;
fn main() {
    let w = demo::generate();
    let mut s = Sim::with_ground(demo::N, demo::DX, w.bed.clone(), w.ground.clone());
    s.sea.on = true;
    s.sea.target = demo::SEA;
    s.add_spring(36.0, 27.0, 2.4);
    let p = Params { flow: 60.0, ..Default::default() };
    for _ in 0..60 * 60 { s.step(&p); }
    let (mut f, mut fr) = (Surface::new(&s, w.light.clone()), Frame::default());
    let (mut m, mut mi, mut r, mut sp) = (WaterMap::new(&s), Mirror::default(), Ripples::new(), Spray::new());
    let eye = [153.0, 21.0, 133.0];
    let v = View { eye, lod: [22.0, 60.0, 150.0], ..Default::default() };
    f.opaque = 3.2;
    let mut t = [0.0f64; 8];
    let n = 200;
    for _ in 0..n {
        for _ in 0..2 {
            let q = Instant::now(); s.step(&p); t[0] += q.elapsed().as_secs_f64();
            let q = Instant::now(); r.step(&s, p.dt); t[1] += q.elapsed().as_secs_f64();
            let q = Instant::now(); sp.step(&s, &mut r, eye, 1.0, p.dt); t[2] += q.elapsed().as_secs_f64();
        }
        let q = Instant::now(); f.build(&s, &v, &mut fr); t[3] += q.elapsed().as_secs_f64();
        let q = Instant::now(); m.update(&s, p.dt * 2.0); t[4] += q.elapsed().as_secs_f64();
        let q = Instant::now(); mi.pick(&s, &f.vis, eye); t[5] += q.elapsed().as_secs_f64();
        let q = Instant::now(); r.follow(&s, eye, [-0.7, -0.05, -0.7]); r.draw(); sp.draw(); t[6] += q.elapsed().as_secs_f64();
    }
    let k = 1000.0 / n as f64;
    println!("por paso: simulación {:.3} ondas {:.3} gotas {:.3} ({} vivas)", t[0] * k / 2.0, t[1] * k / 2.0, t[2] * k / 2.0, sp.len());
    println!("por malla: malla {:.3} mapa {:.3} espejo {:.3} dibujo {:.3}", t[3] * k, t[4] * k, t[5] * k, t[6] * k);
    println!("bloques {} páginas {:?}", s.active_tiles(), fr.pages[..fr.used].iter().map(|p| (p.kind, p.pos.len() / 3)).collect::<Vec<_>>());
}
