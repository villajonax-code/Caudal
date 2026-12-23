//! Valle de prueba: montaña, laguna alta, garganta, escalón de roca, poza, río y
//! lago grande que desagua por el borde del mapa. Todo se calcula acá; no hay
//! texturas ni modelos importados.

pub const N: usize = 512;
pub const DX: f32 = 0.5;

fn hash(x: i32, y: i32, s: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ s.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h & 0xFF_FFFF) as f32 / 16_777_215.0
}

pub fn noise(x: f32, y: f32, s: u32) -> f32 {
    let (xi, yi) = (x.floor(), y.floor());
    let (fx, fy) = (x - xi, y - yi);
    let (sx, sy) = (fx * fx * fx * (fx * (fx * 6.0 - 15.0) + 10.0), fy * fy * fy * (fy * (fy * 6.0 - 15.0) + 10.0));
    let (i, j) = (xi as i32, yi as i32);
    let a = hash(i, j, s) + (hash(i + 1, j, s) - hash(i, j, s)) * sx;
    let b = hash(i, j + 1, s) + (hash(i + 1, j + 1, s) - hash(i, j + 1, s)) * sx;
    a + (b - a) * sy
}

/// Ruido fractal en -1..1 aproximadamente.
pub fn fbm(x: f32, y: f32, oct: u32, s: u32) -> f32 {
    let (mut a, mut f, mut r, mut t) = (0.5, 1.0, 0.0, 0.0);
    for o in 0..oct {
        r += a * (noise(x * f, y * f, s + o) * 2.0 - 1.0);
        t += a;
        a *= 0.5;
        f *= 2.03;
    }
    r / t
}

fn sst(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Punto del cauce: x, z, fondo, medio ancho.
const PATH: &[[f32; 4]] = &[
    [22.0, 20.0, 37.0, 3.2],
    [40.0, 30.0, 34.0, 3.6],
    [47.0, 48.0, 31.0, 3.8],
    [66.0, 58.0, 28.6, 4.2],
    [80.0, 72.0, 26.6, 5.0],
    [98.0, 88.0, 26.3, 5.0],
    [112.0, 98.0, 26.0, 4.6],
    [124.0, 103.0, 25.4, 4.4],
    [132.0, 112.0, 24.6, 4.8],
    [135.4, 117.0, 24.3, 5.2],
    [137.8, 120.6, 14.6, 5.6],
    [141.0, 126.0, 12.6, 6.5],
    [150.0, 138.0, 13.4, 5.4],
    [166.0, 146.0, 12.6, 4.6],
    [178.0, 158.0, 11.6, 4.8],
    [172.0, 174.0, 9.6, 5.2],
    [180.0, 188.0, 7.8, 6.0],
    [192.0, 200.0, 5.9, 7.5],
    [206.0, 214.0, 4.6, 9.0],
    [226.0, 230.0, 2.6, 11.0],
    [262.0, 252.0, 1.0, 12.0],
];

/// Nivel del mar en la esquina sudeste.
pub const SEA: f32 = 5.6;

/// Metros hasta la costa: negativo mar adentro.
pub fn coast(x: f32, z: f32) -> f32 {
    let (a, b) = ((268.0 - x).max(0.0), (268.0 - z).max(0.0));
    (a * a + b * b).sqrt() - 98.0 + fbm(x * 0.022, z * 0.022, 3, 515) * 17.0 + fbm(x * 0.09, z * 0.09, 2, 519) * 3.0
}

/// Playa y fondo del mar según la distancia a la costa.
fn shore(c: f32) -> f32 {
    if c > 0.0 { SEA + 0.25 + c * 0.10 } else { SEA + 0.25 + (c * 0.085).max(-1.7) + ((c + 20.0) * 0.075).clamp(-2.9, 0.0) }
}

/// Centro x, z, radio, fondo, borde.
const LAKES: &[[f32; 5]] = &[
    [84.0, 78.0, 19.0, 22.8, 28.6],
    [143.0, 129.0, 11.0, 10.4, 16.2],
];

pub struct Rock {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub r: f32,
    pub squash: f32,
    pub yaw: f32,
    pub kind: u8,
}
pub struct Tree {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub s: f32,
    pub yaw: f32,
    pub kind: u8,
    pub tint: f32,
}

pub struct World {
    /// Terreno que se ve.
    pub ground: Vec<f32>,
    /// Terreno + piedras: lo que siente el agua.
    pub bed: Vec<f32>,
    /// Pesos: roca, pasto, arena; luz del sol con sombras.
    pub splat: Vec<[u8; 4]>,
    pub light: Vec<f32>,
    pub rocks: Vec<Rock>,
    pub trees: Vec<Tree>,
    /// Cuánto resiste el suelo a la erosión, 0..1.
    pub hard: Vec<f32>,
}

/// Cauce suavizado (Catmull-Rom) cada ~1 m.
fn dense_path() -> Vec<[f32; 4]> {
    let g = |i: i32| PATH[i.clamp(0, PATH.len() as i32 - 1) as usize];
    let mut out = Vec::new();
    for i in 0..PATH.len() as i32 - 1 {
        let (a, b, c, d) = (g(i - 1), g(i), g(i + 1), g(i + 2));
        let len = ((c[0] - b[0]).powi(2) + (c[1] - b[1]).powi(2)).sqrt();
        let m = (len / 0.8).ceil() as i32;
        for k in 0..m {
            let t = k as f32 / m as f32;
            let mut p = [0.0; 4];
            for q in 0..4 {
                p[q] = if q < 2 {
                    0.5 * (2.0 * b[q] + (c[q] - a[q]) * t + (2.0 * a[q] - 5.0 * b[q] + 4.0 * c[q] - d[q]) * t * t
                        + (3.0 * b[q] - a[q] - 3.0 * c[q] + d[q]) * t * t * t)
                } else {
                    mix(b[q], c[q], t)
                };
            }
            out.push(p);
        }
    }
    out
}

pub const SUN: [f32; 3] = [-0.62, 0.55, 0.56];

pub fn generate() -> World {
    let path = dense_path();
    // Nivel general del valle: promedio pesado del cauce. Liso, sin saltos entre meandros.
    const C: usize = 65;
    let mut valley = vec![0.0f32; C * C];
    for j in 0..C {
        for i in 0..C {
            let (x, z) = (i as f32 * 4.0, j as f32 * 4.0);
            let (mut a, mut b) = (0.0, 0.0);
            for p in &path {
                let d = (p[0] - x).powi(2) + (p[1] - z).powi(2) + 60.0;
                let k = 1.0 / (d * d);
                a += k * p[2];
                b += k;
            }
            valley[j * C + i] = a / b;
        }
    }
    let valley_at = |x: f32, z: f32| {
        let (fx, fz) = ((x / 4.0).clamp(0.0, C as f32 - 1.01), (z / 4.0).clamp(0.0, C as f32 - 1.01));
        let (i, j) = (fx as usize, fz as usize);
        let (tx, tz) = (sst(0.0, 1.0, fx - i as f32), sst(0.0, 1.0, fz - j as f32));
        let k = j * C + i;
        mix(mix(valley[k], valley[k + 1], tx), mix(valley[k + C], valley[k + C + 1], tx), tz)
    };
    let mut ground = vec![0.0f32; N * N];
    let mut near = vec![0.0f32; N * N];
    let mut dist = vec![0.0f32; path.len()];
    for j in 0..N {
        for i in 0..N {
            let (x, z) = ((i as f32 + 0.5) * DX, (j as f32 + 0.5) * DX);
            // Deforma las coordenadas: orillas y barrancas irregulares.
            let wx = x + fbm(x * 0.05, z * 0.05, 3, 11) * 5.0 + fbm(x * 0.21, z * 0.21, 2, 31) * 1.3;
            let wz = z + fbm(x * 0.05, z * 0.05, 3, 57) * 5.0 + fbm(x * 0.21, z * 0.21, 2, 77) * 1.3;
            let mut bd = f32::MAX;
            for (o, p) in dist.iter_mut().zip(&path) {
                *o = (p[0] - wx).powi(2) + (p[1] - wz).powi(2);
                bd = bd.min(*o);
            }
            let d = bd.sqrt();
            // Fondo y ancho mezclados entre los puntos más cercanos: donde el cauce dobla
            // no queda un escalón entre un tramo y otro.
            let (mut bp, mut sw) = ([0.0f32; 4], 0.0f32);
            let far = (d + 9.0) * (d + 9.0);
            for (o, p) in dist.iter().zip(&path) {
                if *o < far {
                    let k = (-(o.sqrt() - d) * mix(2.2, 0.55, sst(4.0, 30.0, d))).exp();
                    bp[2] += p[2] * k;
                    bp[3] += p[3] * k;
                    sw += k;
                }
            }
            bp[2] /= sw;
            bp[3] /= sw;
            let w = bp[3];
            let hill = fbm(x * 0.013 + 3.0, z * 0.013, 5, 5);
            let base = valley_at(wx, wz) + 4.2 + 5.0 * sst(8.0, 40.0, d) + sst(18.0, 85.0, d) * (10.0 + 13.0 * hill)
                + fbm(x * 0.06, z * 0.06, 4, 21) * 1.6 * sst(6.0, 24.0, d);
            let cross = d / w;
            let chan = bp[2] + if cross < 1.0 { 1.35 * cross * cross } else { 1.35 + (d - w) * 0.75 };
            let mut h = mix(chan, base, sst(w * 1.1, w * 1.1 + 13.0, d));
            for l in LAKES {
                let ang = (wz - l[1]).atan2(wx - l[0]);
                let r = l[2] * (1.0 + 0.16 * (ang * 2.0 + l[0]).sin() + 0.09 * (ang * 5.0 + l[1]).cos());
                let q = ((wx - l[0]).powi(2) + (wz - l[1]).powi(2)).sqrt() / r;
                if q < 1.5 {
                    let bowl = l[3] + (l[4] - l[3]) * q.powf(2.2);
                    h = mix(bowl, h, sst(0.86, 1.45, q));
                }
            }
            // El cauce corta los bordes de las lagunas.
            h = h.min(chan + sst(w * 0.8, w * 2.2, d) * 40.0);
            let c = coast(x, z);
            if c < 34.0 {
                let s = shore(c).min(h.max(shore(c) - 1.2 * sst(-14.0, 6.0, c)));
                h = mix(s, h, sst(2.0, 34.0, c + fbm(x * 0.07, z * 0.07, 2, 523) * 9.0));
            }
            h += fbm(x * 0.35, z * 0.35, 3, 91) * mix(0.12, 0.3, sst(w, w * 3.0, d)) * sst(-12.0, 10.0, c).max(0.3);
            ground[j * N + i] = h;
            near[j * N + i] = d / w;
        }
    }

    // Las paredes casi verticales se reparten en varias celdas: un salto de una sola
    // celda en diagonal quedaría como una escalera que asoma por el agua.
    for _ in 0..7 {
        let src = ground.clone();
        for j in 1..N - 1 {
            for i in 1..N - 1 {
                let k = j * N + i;
                let gx = (src[k + 1] - src[k - 1]).abs().max((src[k + 1] - src[k]).abs() * 1.5).max((src[k] - src[k - 1]).abs() * 1.5);
                let gz = (src[k + N] - src[k - N]).abs().max((src[k + N] - src[k]).abs() * 1.5).max((src[k] - src[k - N]).abs() * 1.5);
                let w = sst(1.1, 2.2, gx.max(gz));
                if w > 0.0 {
                    let a = 0.25 * src[k] + 0.125 * (src[k + 1] + src[k - 1] + src[k + N] + src[k - N])
                        + 0.0625 * (src[k + N + 1] + src[k + N - 1] + src[k - N + 1] + src[k - N - 1]);
                    ground[k] = mix(src[k], a, w);
                }
            }
        }
    }

    let at = |g: &Vec<f32>, x: f32, z: f32| sample(g, x, z);
    // Piedras: en el cauce, en las orillas y sueltas en las laderas.
    let mut rocks = Vec::new();
    let mut seed = 1;
    let mut rnd = || {
        seed += 1;
        hash(seed, seed * 7 + 3, 1234)
    };
    for (k, p) in path.iter().enumerate() {
        if k + 2 >= path.len() || p[0] > 250.0 || p[1] > 250.0 {
            continue;
        }
        let q = path[k + 1];
        let (tx, tz) = (q[0] - p[0], q[1] - p[1]);
        let l = (tx * tx + tz * tz).sqrt().max(1e-3);
        let (nx, nz) = (-tz / l, tx / l);
        let steep = (p[2] - q[2]).max(0.0) / l;
        // En el escalón no se ponen: tapan la caída.
        if steep > 0.7 {
            continue;
        }
        let chance = 0.10 + (steep * 2.2).min(0.16);
        for side in [-1.0f32, 1.0] {
            if rnd() < chance + 0.16 {
                let off = side * p[3] * mix(0.8, 1.55, rnd());
                rocks.push((p[0] + nx * off, p[1] + nz * off, mix(0.5, 1.7, rnd() * rnd())));
            }
        }
        if rnd() < chance {
            let off = (rnd() * 2.0 - 1.0) * p[3] * 0.62;
            rocks.push((p[0] + nx * off, p[1] + nz * off, mix(0.55, 1.35, rnd())));
        }
    }
    for l in LAKES {
        for _ in 0..(l[2] * 0.9) as i32 {
            let a = rnd() * std::f32::consts::TAU;
            let r = l[2] * mix(0.86, 1.12, rnd());
            rocks.push((l[0] + a.cos() * r, l[1] + a.sin() * r, mix(0.5, 2.2, rnd() * rnd())));
        }
    }
    for _ in 0..150 {
        rocks.push((8.0 + rnd() * 240.0, 8.0 + rnd() * 240.0, mix(0.6, 2.6, rnd() * rnd())));
    }
    let rocks: Vec<Rock> = rocks
        .into_iter()
        .filter(|r| r.0 > 5.0 && r.1 > 5.0 && r.0 < 250.0 && r.1 < 250.0)
        // Mar adentro el fondo queda limpio para navegar.
        .filter(|r| coast(r.0, r.1) > -4.0 || r.2 < 0.62 && coast(r.0, r.1) < -20.0)
        // En las paredes no: quedarían colgadas.
        .filter(|r| (-2..=2).all(|o| slope(&ground, (r.0 / DX) as usize, ((r.1 / DX) as i32 + o * 2) as usize) < 1.15))
        .map(|(x, z, r)| Rock {
            x, z, r,
            y: at(&ground, x, z),
            squash: mix(0.62, 0.95, rnd()),
            yaw: rnd() * 6.28,
            kind: (rnd() * 3.0) as u8,
        })
        .collect();

    let mut bed = ground.clone();
    for r in &rocks {
        // Casquete liso: la piedra hundida un tercio.
        let c = r.y - r.r * r.squash * 0.25;
        let m = (r.r / DX).ceil() as i32;
        let (ci, cj) = ((r.x / DX - 0.5).round() as i32, (r.z / DX - 0.5).round() as i32);
        for j in cj - m..=cj + m {
            for i in ci - m..=ci + m {
                if i < 0 || j < 0 || i >= N as i32 || j >= N as i32 {
                    continue;
                }
                let (dx, dz) = ((i as f32 + 0.5) * DX - r.x, (j as f32 + 0.5) * DX - r.z);
                let q = 1.0 - (dx * dx + dz * dz) / (r.r * r.r * 0.68);
                if q > 0.0 {
                    let k = j as usize * N + i as usize;
                    bed[k] = bed[k].max(c + r.r * r.squash * 0.9 * q.sqrt());
                }
            }
        }
    }

    let mut trees: Vec<Tree> = Vec::new();
    let mut tries = 0;
    while trees.len() < 620 && tries < 9000 {
        tries += 1;
        let (x, z) = (5.0 + rnd() * 246.0, 5.0 + rnd() * 246.0);
        let (i, j) = ((x / DX) as usize, (z / DX) as usize);
        let c = near[j * N + i];
        let inside = LAKES.iter().any(|l| ((x - l[0]).powi(2) + (z - l[1]).powi(2)).sqrt() < l[2] * 1.32);
        let slope = slope(&ground, i, j);
        let dens = sst(-0.25, 0.35, fbm(x * 0.03, z * 0.03, 3, 301));
        if c < 2.3 || coast(x, z) < 9.0 || inside || slope > 0.62 || rnd() > 0.15 + dens {
            continue;
        }
        let s = mix(0.75, 1.35, rnd());
        if trees.iter().any(|t| (t.x - x).powi(2) + (t.z - z).powi(2) < 9.0) {
            continue;
        }
        let y = at(&ground, x, z);
        let pine = y > 34.0 || fbm(x * 0.02, z * 0.02, 2, 777) > 0.05;
        trees.push(Tree { x, y, z, s, yaw: rnd() * 6.28, kind: pine as u8, tint: rnd() });
    }

    let light = bake_light(&ground, &rocks, &trees);
    let mut splat = vec![[0u8; 4]; N * N];
    for j in 0..N {
        for i in 0..N {
            let k = j * N + i;
            let s = slope(&ground, i, j);
            let (x, z) = (i as f32 * DX, j as f32 * DX);
            let n = fbm(x * 0.12, z * 0.12, 3, 401) * 0.12;
            let rock = sst(0.55, 0.95, s + n);
            let mut sand = 1.0 - sst(0.95, 1.55, near[k] + n * 1.5);
            for l in LAKES {
                let q = ((x - l[0]).powi(2) + (z - l[1]).powi(2)).sqrt() / l[2];
                sand = f32::max(sand, 1.0 - sst(0.92, 1.12, q + n));
            }
            sand = f32::max(sand, 1.0 - sst(2.0, 13.0, coast(x, z) + n * 30.0));
            let sand = sand * (1.0 - rock * 0.85);
            splat[k] = [
                (rock * 255.0) as u8,
                ((1.0 - rock - sand).max(0.0) * 255.0) as u8,
                (sand * 255.0) as u8,
                (light[k].clamp(0.0, 1.0) * 255.0) as u8,
            ];
        }
    }
    // Bordes entre materiales más anchos que un triángulo: sin dientes de sierra.
    let src = splat.clone();
    for j in 2..N - 2 {
        for i in 2..N - 2 {
            for q in 0..3 {
                let mut a = 0u32;
                for y in j - 2..=j + 2 {
                    for x in i - 2..=i + 2 {
                        a += src[y * N + x][q] as u32;
                    }
                }
                splat[j * N + i][q] = (a / 25) as u8;
            }
        }
    }
    let mut hard = vec![0.0f32; N * N];
    for j in 6..N - 6 {
        for i in 6..N - 6 {
            let mut m = 0u8;
            for (a, b) in [(0i32, 0i32), (5, 0), (-5, 0), (0, 5), (0, -5), (3, 3), (-3, 3), (3, -3), (-3, -3)] {
                m = m.max(splat[(j as i32 + b) as usize * N + (i as i32 + a) as usize][0]);
            }
            let (x, z) = (i as f32 * DX, j as f32 * DX);
            // El escalón de la cascada es roca firme: el agua no se la come.
            let lip = 1.0 - sst(8.0, 13.0, ((x - 136.0).powi(2) + (z - 118.0).powi(2)).sqrt());
            hard[j * N + i] = (m as f32 / 150.0).min(0.97).max(lip * 0.97);
        }
    }
    World { ground, bed, splat, light, rocks, trees, hard }
}

/// Paisaje de afuera, grueso: cerros que siguen el borde y suben hacia el horizonte.
/// Devuelve altura y pesos para un punto fuera del mapa.
pub fn outside(w: &World, x: f32, z: f32) -> (f32, [f32; 3]) {
    let s = N as f32 * DX;
    let (cx, cz) = (x.clamp(0.3, s - 0.3), z.clamp(0.3, s - 0.3));
    let d = ((x - cx).powi(2) + (z - cz).powi(2)).sqrt();
    let e = sample(&w.ground, cx, cz);
    let far = 14.0 + fbm(x * 0.006 + 9.0, z * 0.006, 4, 66) * 34.0 + sst(120.0, 520.0, d) * (46.0 + 60.0 * fbm(x * 0.009, z * 0.009, 4, 88));
    let h = mix(e, far, sst(0.0, 110.0, d)) + fbm(x * 0.03, z * 0.03, 3, 99) * 3.0 * sst(0.0, 40.0, d);
    let c = coast(x, z);
    let h = mix(e, mix(shore(c).min(h), h, sst(0.0, 46.0, c)), sst(0.0, 34.0, d));
    let rock = sst(0.0, 0.5, fbm(x * 0.012, z * 0.012, 3, 111)) * sst(20.0, 90.0, h);
    let sand = 1.0 - sst(2.0, 16.0, c);
    // Pegado al mapa sigue el mismo material: sin una línea recta donde termina.
    let k = ((cz / DX - 0.5).max(0.0) as usize).min(N - 1) * N + ((cx / DX - 0.5).max(0.0) as usize).min(N - 1);
    let t = sst(4.0, 60.0, d + fbm(x * 0.05, z * 0.05, 2, 133) * 14.0);
    let e = w.splat[k];
    let q = |i: usize, v: f32| mix(e[i] as f32 / 255.0, v, t);
    (h, [q(0, rock * (1.0 - sand)), q(1, (1.0 - rock) * (1.0 - sand)), q(2, sand)])
}

fn slope(g: &[f32], i: usize, j: usize) -> f32 {
    let (a, b) = (i.saturating_sub(1), (i + 1).min(N - 1));
    let (c, d) = (j.saturating_sub(1), (j + 1).min(N - 1));
    let sx = (g[j * N + b] - g[j * N + a]) / ((b - a) as f32 * DX);
    let sz = (g[d * N + i] - g[c * N + i]) / ((d - c) as f32 * DX);
    (sx * sx + sz * sz).sqrt()
}

/// Altura bilineal; las muestras están en el centro de cada celda.
pub fn sample(g: &[f32], x: f32, z: f32) -> f32 {
    let (fx, fz) = ((x / DX - 0.5).clamp(0.0, N as f32 - 1.001), (z / DX - 0.5).clamp(0.0, N as f32 - 1.001));
    let (i, j) = (fx as usize, fz as usize);
    let (tx, tz) = (fx - i as f32, fz - j as f32);
    let k = j * N + i;
    mix(mix(g[k], g[k + 1], tx), mix(g[k + N], g[k + N + 1], tx), tz)
}

fn bake_light(g: &[f32], rocks: &[Rock], trees: &[Tree]) -> Vec<f32> {
    let l = (SUN[0] * SUN[0] + SUN[1] * SUN[1] + SUN[2] * SUN[2]).sqrt();
    let s = [SUN[0] / l, SUN[1] / l, SUN[2] / l];
    let hl = (s[0] * s[0] + s[2] * s[2]).sqrt();
    let (dx, dz, rise) = (s[0] / hl, s[2] / hl, s[1] / hl);
    // Techo de sombra que tapan copas y piedras: un disco oscuro corrido por el sol.
    let mut blob = vec![1.0f32; N * N];
    let mut disc = |x: f32, z: f32, r: f32, dark: f32| {
        let m = (r / DX).ceil() as i32 + 1;
        let (ci, cj) = ((x / DX) as i32, (z / DX) as i32);
        for j in (cj - m).max(0)..=(cj + m).min(N as i32 - 1) {
            for i in (ci - m).max(0)..=(ci + m).min(N as i32 - 1) {
                let q = (((i as f32 + 0.5) * DX - x).powi(2) + ((j as f32 + 0.5) * DX - z).powi(2)).sqrt() / r;
                let v = 1.0 - dark * (1.0 - sst(0.62, 1.05, q + noise(i as f32 * 0.6, j as f32 * 0.6, 9) * 0.25 - 0.12));
                let k = j as usize * N + i as usize;
                blob[k] = blob[k].min(v);
            }
        }
    };
    for t in trees {
        let hc = if t.kind == 1 { 4.2 } else { 4.6 } * t.s;
        disc(t.x, t.z, 1.1 * t.s, 0.7);
        // La copa proyecta hacia el lado contrario al sol, sobre el terreno en ese punto.
        let mut q = hc / rise;
        for _ in 0..3 {
            let gy = sample(g, t.x - dx * q, t.z - dz * q);
            q = ((t.y + hc - gy) / rise).clamp(0.0, 30.0);
        }
        disc(t.x - dx * q, t.z - dz * q, if t.kind == 1 { 1.7 } else { 2.5 } * t.s, 0.8);
    }
    for r in rocks {
        disc(r.x - dx * r.r * 0.5, r.z - dz * r.r * 0.5, r.r * 1.25, 0.6);
    }
    // Media ancha para la oclusión del cielo.
    let wide = blur(g, 14);
    let mut out = vec![0.0f32; N * N];
    for j in 0..N {
        for i in 0..N {
            let k = j * N + i;
            let (a, b) = (i.saturating_sub(1), (i + 1).min(N - 1));
            let (c, d) = (j.saturating_sub(1), (j + 1).min(N - 1));
            let gx = (g[j * N + b] - g[j * N + a]) / ((b - a) as f32 * DX);
            let gz = (g[d * N + i] - g[c * N + i]) / ((d - c) as f32 * DX);
            let il = 1.0 / (gx * gx + gz * gz + 1.0).sqrt();
            let lam = ((-gx * s[0] + s[1] - gz * s[2]) * il).max(0.0);
            // Sombra del relieve, con penumbra.
            let (x, z) = ((i as f32 + 0.5) * DX, (j as f32 + 0.5) * DX);
            let mut sh = 1.0f32;
            let mut q = 1.0;
            while q < 70.0 && sh > 0.0 {
                let (px, pz) = (x + dx * q, z + dz * q);
                if px < 0.0 || pz < 0.0 || px > N as f32 * DX || pz > N as f32 * DX {
                    break;
                }
                let gap = g[k] + 0.1 + rise * q - sample(g, px, pz);
                sh = sh.min(1.0 + gap * 7.0 / q);
                q += 0.6 + q * 0.06;
            }
            let sh = sst(0.0, 1.0, sh.max(0.0)) * blob[k];
            let ao = (1.0 + (g[k] - wide[k]) * 0.09).clamp(0.45, 1.1);
            // 0..1: ambiente frío + sol
            out[k] = (0.26 * ao + 0.74 * lam * sh).clamp(0.0, 1.0);
        }
    }
    out
}

fn blur(g: &[f32], r: usize) -> Vec<f32> {
    let mut a = vec![0.0f32; N * N];
    let mut b = vec![0.0f32; N * N];
    let pass = |src: &[f32], dst: &mut [f32], step: usize, other: usize| {
        for l in 0..N {
            let at = |i: i32| src[l * other + i.clamp(0, N as i32 - 1) as usize * step];
            let mut s: f32 = (-(r as i32)..=r as i32).map(at).sum();
            for i in 0..N as i32 {
                dst[l * other + i as usize * step] = s / (2 * r + 1) as f32;
                s += at(i + r as i32 + 1) - at(i - r as i32);
            }
        }
    };
    pass(g, &mut a, 1, N);
    pass(&a, &mut b, N, 1);
    b
}
