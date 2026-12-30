//! Trama única del agua: 4 canales de 8 bits, repetible. R vetas, G nubes, BA normal.

fn hash(x: i32, y: i32, s: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ s.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 13;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 16;
    (h & 0xFF_FFFF) as f32 / 16_777_215.0
}

/// Ruido suave con período `p`.
fn noise(x: f32, y: f32, p: i32, s: u32) -> f32 {
    let (xi, yi) = (x.floor(), y.floor());
    let (fx, fy) = (x - xi, y - yi);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let g = |i: i32, j: i32| hash((xi as i32 + i).rem_euclid(p), (yi as i32 + j).rem_euclid(p), s);
    let a = g(0, 0) + (g(1, 0) - g(0, 0)) * sx;
    let b = g(0, 1) + (g(1, 1) - g(0, 1)) * sx;
    a + (b - a) * sy
}

fn fbm(u: f32, v: f32, p: i32, oct: u32, s: u32) -> f32 {
    let (mut a, mut q, mut r, mut t) = (0.5, p, 0.0, 0.0);
    for o in 0..oct {
        r += a * noise(u * q as f32, v * q as f32, q, s + o);
        t += a;
        a *= 0.5;
        q *= 2;
    }
    r / t
}

/// Borde entre celdas: 1 en la veta, 0 lejos.
fn vein(u: f32, v: f32, p: i32, s: u32) -> f32 {
    let (x, y) = (u * p as f32, v * p as f32);
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (mut f1, mut f2) = (9.0f32, 9.0f32);
    for j in -2..=2 {
        for i in -2..=2 {
            let (a, b) = ((xi + i).rem_euclid(p), (yi + j).rem_euclid(p));
            let (cx, cy) = ((xi + i) as f32 + hash(a, b, s), (yi + j) as f32 + hash(a, b, s + 7));
            let d = ((cx - x).powi(2) + (cy - y).powi(2)).sqrt();
            if d < f1 { f2 = f1; f1 = d; } else if d < f2 { f2 = d; }
        }
    }
    1.0 - ((f2 - f1) * 1.55).min(1.0)
}

pub fn detail(size: usize) -> Vec<u8> {
    let n = size;
    let mut hgt = vec![0.0f32; n * n];
    let mut out = vec![0u8; n * n * 4];
    for j in 0..n {
        for i in 0..n {
            let (u, v) = (i as f32 / n as f32, j as f32 / n as f32);
            let wu = u + (fbm(u, v, 4, 4, 50) - 0.5) * 0.24;
            let wv = v + (fbm(u, v, 4, 4, 90) - 0.5) * 0.24;
            // Trazo de ancho variable: gordo donde se junta la espuma, fino o cortado al lado,
            // con burbujas que lo agujerean. El shader elige cuánto se ve con un umbral.
            let cut = fbm(u, v, 5, 3, 130);
            let thin = 1.0 + 3.2 * ((0.62 - cut) * 2.4).clamp(0.0, 1.0);
            let big = (1.0 - (1.0 - vein(wu, wv, 5, 3)) * thin * 0.9).max(0.0);
            let small = (1.0 - (1.0 - vein(wu + 0.13, wv + 0.29, 12, 17)) * (thin * 0.9 + 0.4)).max(0.0);
            let hole = ((vein(wu + 0.41, wv + 0.07, 23, 29) - 0.25) * 1.6).clamp(0.0, 1.0);
            let r = big.max(small * 0.82) * (0.72 + 0.28 * hole) + (cut - 0.5) * 0.12;
            let g = ((fbm(u, v, 5, 4, 210) - 0.5) * 1.7 + 0.5).clamp(0.0, 1.0);
            hgt[j * n + i] = fbm(wu, wv, 6, 4, 260) + big * 0.07;
            let k = (j * n + i) * 4;
            out[k] = (r.clamp(0.0, 1.0) * 255.0) as u8;
            out[k + 1] = (g * 255.0) as u8;
        }
    }
    // Sin grano de un texel: de cerca se notaría como peine.
    for _ in 0..n / 128 {
        let src = hgt.clone();
        for j in 0..n {
            for i in 0..n {
                let h = |a: usize, b: usize| src[(b % n) * n + a % n];
                hgt[j * n + i] = 0.25 * h(i, j) + 0.125 * (h(i + 1, j) + h(i + n - 1, j) + h(i, j + 1) + h(i, j + n - 1))
                    + 0.0625 * (h(i + 1, j + 1) + h(i + n - 1, j + 1) + h(i + 1, j + n - 1) + h(i + n - 1, j + n - 1));
            }
        }
    }
    for j in 0..n {
        for i in 0..n {
            let h = |a: usize, b: usize| hgt[(b % n) * n + a % n];
            let gx = (h(i + n - 1, j) - h(i + 1, j)) * n as f32 * 0.075;
            let gy = (h(i, j + n - 1) - h(i, j + 1)) * n as f32 * 0.075;
            let k = (j * n + i) * 4;
            out[k + 2] = ((gx * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0) as u8;
            out[k + 3] = ((gy * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0) as u8;
        }
    }
    out
}

/// Red de luz del fondo. No se dibuja: se calcula. Miles de rayos bajan parejos,
/// una superficie ondulada los desvía y se cuenta dónde caen; donde se juntan
/// queda la línea brillante. Las ondas son periódicas, así que la textura repite.
pub fn caustic(n: usize) -> Vec<u8> {
    const WAVES: usize = 26;
    let tau = std::f32::consts::TAU;
    let mut w = Vec::with_capacity(WAVES);
    let mut q = 0;
    while w.len() < WAVES {
        let (a, b) = (((hash(q, 1, 901) - 0.5) * 15.0).round(), ((hash(q, 2, 902) - 0.5) * 15.0).round());
        let l = (a * a + b * b).sqrt();
        if (2.5..7.6).contains(&l) {
            w.push((a, b, hash(q, 3, 903) * tau, 1.0 / l.powf(1.5)));
        }
        q += 1;
    }
    let rays = n * 3;
    let mut acc = vec![0.0f32; n * n];
    for j in 0..rays {
        for i in 0..rays {
            let (x, y) = ((i as f32 + 0.5) / rays as f32, (j as f32 + 0.5) / rays as f32);
            let (mut gx, mut gy) = (0.0f32, 0.0f32);
            for (a, b, ph, amp) in &w {
                let c = (tau * (a * x + b * y) + ph).cos() * amp;
                gx += a * c;
                gy += b * c;
            }
            let (px, py) = ((x + gx * 0.0135).rem_euclid(1.0) * n as f32, (y + gy * 0.0135).rem_euclid(1.0) * n as f32);
            // Cada rayo se reparte entre los cuatro puntos vecinos.
            let (fx, fy) = (px - 0.5, py - 0.5);
            let (x0, y0) = (fx.floor(), fy.floor());
            let (tx, ty) = (fx - x0, fy - y0);
            for (dx, dy, k) in [(0, 0, (1.0 - tx) * (1.0 - ty)), (1, 0, tx * (1.0 - ty)), (0, 1, (1.0 - tx) * ty), (1, 1, tx * ty)] {
                let a = (x0 as i32 + dx).rem_euclid(n as i32) as usize;
                let b = (y0 as i32 + dy).rem_euclid(n as i32) as usize;
                acc[b * n + a] += k;
            }
        }
    }
    let mean = (rays * rays) as f32 / (n * n) as f32;
    acc.iter().map(|v| ((1.0 - (-(v / mean) * 0.42).exp()).clamp(0.0, 1.0) * 255.0) as u8).collect()
}
