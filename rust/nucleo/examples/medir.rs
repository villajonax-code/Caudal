//! Mide el costo por celda activa en esta máquina.
use caudal_nucleo::sim::*;
fn main() {
    let n = 512;
    let mut z = vec![0.0f32; n * n];
    for j in 0..n { for i in 0..n {
        let (x, y) = (i as f32, j as f32);
        z[j * n + i] = (n - i) as f32 * 0.01 + ((y - 256.0) * 0.01).powi(2) * 3.0 + (x * 0.11).sin() * (y * 0.13).cos() * 0.2;
    } }
    let mut s = Sim::new(n, 0.5, z);
    for k in 0..6 { s.add_spring(20.0 + 30.0 * k as f32, 128.0, 3.0); }
    let p = Params::default();
    for _ in 0..3000 { s.step(&p); }
    s.prof = [0.0; 5];
    let t = std::time::Instant::now();
    let mut cells = 0usize;
    for _ in 0..600 { s.step(&p); cells += s.active_tiles() * TILE * TILE; }
    let e = t.elapsed().as_secs_f64();
    println!("bloques activos {} | {:.3} ms por paso | {:.2} ns por celda", s.active_tiles(), e * 1000.0 / 600.0, e * 1e9 / cells as f64);
    println!("momento {:.2} | flujo y nivel {:.2} | espuma {:.2} ns por celda", s.prof[0] * 1e9 / cells as f64, s.prof[1] * 1e9 / cells as f64, s.prof[2] * 1e9 / cells as f64);
}
