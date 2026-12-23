//! Cuatro f32 a la vez: NEON en celulares, SSE en PC, y arreglos en lo demás.
//! El compilador no vectoriza solo estos lazos (demasiados arreglos para probar
//! que no se pisan), así que se escribe a mano.

use std::ops::{Add, Div, Mul, Sub};

#[cfg(target_arch = "aarch64")]
mod imp {
    use std::arch::aarch64::*;
    pub type R = float32x4_t;
    #[inline(always)] pub unsafe fn load(p: *const f32) -> R { vld1q_f32(p) }
    #[inline(always)] pub unsafe fn store(p: *mut f32, a: R) { vst1q_f32(p, a) }
    #[inline(always)] pub unsafe fn splat(a: f32) -> R { vdupq_n_f32(a) }
    #[inline(always)] pub unsafe fn add(a: R, b: R) -> R { vaddq_f32(a, b) }
    #[inline(always)] pub unsafe fn sub(a: R, b: R) -> R { vsubq_f32(a, b) }
    #[inline(always)] pub unsafe fn mul(a: R, b: R) -> R { vmulq_f32(a, b) }
    #[inline(always)] pub unsafe fn div(a: R, b: R) -> R { vdivq_f32(a, b) }
    #[inline(always)] pub unsafe fn max(a: R, b: R) -> R { vmaxq_f32(a, b) }
    #[inline(always)] pub unsafe fn min(a: R, b: R) -> R { vminq_f32(a, b) }
    #[inline(always)] pub unsafe fn abs(a: R) -> R { vabsq_f32(a) }
    /// a > b ? x : y
    #[inline(always)] pub unsafe fn gt(a: R, b: R, x: R, y: R) -> R { vbslq_f32(vcgtq_f32(a, b), x, y) }
    #[inline(always)] pub unsafe fn top(a: R) -> f32 { vmaxvq_f32(a) }
}

#[cfg(target_arch = "x86_64")]
mod imp {
    use std::arch::x86_64::*;
    pub type R = __m128;
    #[inline(always)] pub unsafe fn load(p: *const f32) -> R { _mm_loadu_ps(p) }
    #[inline(always)] pub unsafe fn store(p: *mut f32, a: R) { _mm_storeu_ps(p, a) }
    #[inline(always)] pub unsafe fn splat(a: f32) -> R { _mm_set1_ps(a) }
    #[inline(always)] pub unsafe fn add(a: R, b: R) -> R { _mm_add_ps(a, b) }
    #[inline(always)] pub unsafe fn sub(a: R, b: R) -> R { _mm_sub_ps(a, b) }
    #[inline(always)] pub unsafe fn mul(a: R, b: R) -> R { _mm_mul_ps(a, b) }
    #[inline(always)] pub unsafe fn div(a: R, b: R) -> R { _mm_div_ps(a, b) }
    #[inline(always)] pub unsafe fn max(a: R, b: R) -> R { _mm_max_ps(a, b) }
    #[inline(always)] pub unsafe fn min(a: R, b: R) -> R { _mm_min_ps(a, b) }
    #[inline(always)] pub unsafe fn abs(a: R) -> R { _mm_andnot_ps(_mm_set1_ps(-0.0), a) }
    #[inline(always)] pub unsafe fn gt(a: R, b: R, x: R, y: R) -> R {
        let m = _mm_cmpgt_ps(a, b);
        _mm_or_ps(_mm_and_ps(m, x), _mm_andnot_ps(m, y))
    }
    #[inline(always)] pub unsafe fn top(a: R) -> f32 {
        let mut o = [0.0f32; 4];
        _mm_storeu_ps(o.as_mut_ptr(), a);
        o[0].max(o[1]).max(o[2]).max(o[3])
    }
}

#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
mod imp {
    pub type R = [f32; 4];
    #[inline(always)] fn z(a: R, b: R, f: impl Fn(f32, f32) -> f32) -> R { [f(a[0], b[0]), f(a[1], b[1]), f(a[2], b[2]), f(a[3], b[3])] }
    #[inline(always)] pub unsafe fn load(p: *const f32) -> R { *(p as *const R) }
    #[inline(always)] pub unsafe fn store(p: *mut f32, a: R) { *(p as *mut R) = a }
    #[inline(always)] pub unsafe fn splat(a: f32) -> R { [a; 4] }
    #[inline(always)] pub unsafe fn add(a: R, b: R) -> R { z(a, b, |x, y| x + y) }
    #[inline(always)] pub unsafe fn sub(a: R, b: R) -> R { z(a, b, |x, y| x - y) }
    #[inline(always)] pub unsafe fn mul(a: R, b: R) -> R { z(a, b, |x, y| x * y) }
    #[inline(always)] pub unsafe fn div(a: R, b: R) -> R { z(a, b, |x, y| x / y) }
    #[inline(always)] pub unsafe fn max(a: R, b: R) -> R { z(a, b, |x, y| if x > y { x } else { y }) }
    #[inline(always)] pub unsafe fn min(a: R, b: R) -> R { z(a, b, |x, y| if x < y { x } else { y }) }
    #[inline(always)] pub unsafe fn abs(a: R) -> R { [a[0].abs(), a[1].abs(), a[2].abs(), a[3].abs()] }
    #[inline(always)] pub unsafe fn gt(a: R, b: R, x: R, y: R) -> R { let mut o = y; for i in 0..4 { if a[i] > b[i] { o[i] = x[i] } } o }
    #[inline(always)] pub unsafe fn top(a: R) -> f32 { a[0].max(a[1]).max(a[2]).max(a[3]) }
}

#[derive(Clone, Copy)]
pub struct F4(imp::R);

// NEON y SSE son parte de la base de estas arquitecturas: siempre están.
impl F4 {
    /// # Safety
    /// `p` tiene que tener cuatro f32 legibles.
    #[inline(always)] pub unsafe fn load(p: *const f32) -> F4 { F4(imp::load(p)) }
    /// # Safety
    /// `p` tiene que tener cuatro f32 escribibles.
    #[inline(always)] pub unsafe fn store(self, p: *mut f32) { imp::store(p, self.0) }
    #[inline(always)] pub fn of(a: f32) -> F4 { F4(unsafe { imp::splat(a) }) }
    #[inline(always)] pub fn max(self, b: F4) -> F4 { F4(unsafe { imp::max(self.0, b.0) }) }
    #[inline(always)] pub fn min(self, b: F4) -> F4 { F4(unsafe { imp::min(self.0, b.0) }) }
    #[inline(always)] pub fn abs(self) -> F4 { F4(unsafe { imp::abs(self.0) }) }
    #[inline(always)] pub fn pos(self) -> F4 { self.max(F4::of(0.0)) }
    #[inline(always)] pub fn neg(self) -> F4 { self.min(F4::of(0.0)) }
    /// self > b ? x : y
    #[inline(always)] pub fn gt(self, b: F4, x: F4, y: F4) -> F4 { F4(unsafe { imp::gt(self.0, b.0, x.0, y.0) }) }
    #[inline(always)] pub fn top(self) -> f32 { unsafe { imp::top(self.0) } }
}
impl Add for F4 { type Output = F4; #[inline(always)] fn add(self, b: F4) -> F4 { F4(unsafe { imp::add(self.0, b.0) }) } }
impl Sub for F4 { type Output = F4; #[inline(always)] fn sub(self, b: F4) -> F4 { F4(unsafe { imp::sub(self.0, b.0) }) } }
impl Mul for F4 { type Output = F4; #[inline(always)] fn mul(self, b: F4) -> F4 { F4(unsafe { imp::mul(self.0, b.0) }) } }
impl Div for F4 { type Output = F4; #[inline(always)] fn div(self, b: F4) -> F4 { F4(unsafe { imp::div(self.0, b.0) }) } }

/// Redondea a cero los números casi nulos en este hilo. Sin esto, el agua que se
/// va apagando deja restos de 1e-40 y cada cuenta con ellos tarda decenas de veces más.
pub fn flush_tiny() {
    #[cfg(target_arch = "x86_64")]
    unsafe {
        let mut c = 0u32;
        std::arch::asm!("stmxcsr [{0}]", in(reg) &mut c, options(nostack));
        c |= 0x8040;
        std::arch::asm!("ldmxcsr [{0}]", in(reg) &c, options(nostack));
    }
    #[cfg(target_arch = "aarch64")]
    unsafe {
        let mut c: u64;
        std::arch::asm!("mrs {0}, fpcr", out(reg) c, options(nomem, nostack));
        c |= 1 << 24;
        std::arch::asm!("msr fpcr, {0}", in(reg) c, options(nomem, nostack));
    }
}
