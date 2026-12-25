use std::arch::x86_64::{__m512, __mmask16, _mm256_i32gather_ps, _mm256_set_epi32, _mm512_add_epi32, _mm512_add_ps, _mm512_cmp_ps_mask, _mm512_cmpnle_ps_mask, _mm512_cmpnlt_ps_mask, _mm512_fmadd_ps, _mm512_fmsub_ps, _mm512_fmsubadd_pd, _mm512_mask_and_ps, _mm512_mask_broadcast_f32x8, _mm512_mask_storeu_ps, _mm512_mask_sub_ps, _mm512_maskz_sub_ps, _mm512_mul_ps, _mm512_set1_ps, _mm512_set_ps, _mm512_setzero_ps, _mm512_sub_ps, _mm512_testn_epi16_mask, _mm512_zextps128_ps512, _store_mask16, _CMP_GE_OQ};
use std::time::{Duration, Instant};
const A_COORDS: (f32, f32, f32) = (30., 30., -1.);
const B_COORDS: (f32, f32, f32) = (80., 90., 0.);
const C_COORDS: (f32, f32, f32) = (50., 120., 1.);
const WIDTH: usize = 300;

fn main() {

    // let mut t = Vec::new();
    // for i in 0..500 {
    //     t.push(i as f32);
    // }

    // println!("{:?}", unsafe{_mm256_i32gather_ps::<1>(t.as_ptr(), _mm256_set_epi32(0, 1, 2, 3, 4, 5, 6, 7))});
    // println!("{:?}", unsafe{_mm256_i32gather_ps::<2>(t.as_ptr(), _mm256_set_epi32(0, 1, 2, 3, 4, 5, 6, 7))});
    // println!("{:?}", unsafe{_mm256_i32gather_ps::<4>(t.as_ptr(), _mm256_set_epi32(0, 1, 2, 3, 4, 5, 6, 7))});
    // println!("{:?}", unsafe{_mm256_i32gather_ps::<8>(t.as_ptr(), _mm256_set_epi32(0, 1, 2, 3, 4, 5, 6, 7))});
    let a = vec![5i32, i32::MAX,];
    for i in 0..2{
        unsafe {
            println!("{}", a.as_ptr().add(i).read());
            println!("{}", a.align_to::<u32>().1.as_ptr().add(i).read());
        }
    }


    // let mut z_buf = vec![0.; WIDTH * 300];

    // let now = Instant::now();
    // barycentric(A_COORDS.0, A_COORDS.1, A_COORDS.2, B_COORDS.0, B_COORDS.1, B_COORDS.2, C_COORDS.0, C_COORDS.1, C_COORDS.2, &mut z_buf);
    // unsafe { barycentric_intrinsic(A_COORDS.0, A_COORDS.1, A_COORDS.2, B_COORDS.0, B_COORDS.1, B_COORDS.2, C_COORDS.0, C_COORDS.1, C_COORDS.2, z_buf.as_mut_ptr()); }
    // println!("{:?}", now.elapsed());
    // for i in 0..300 {
    //     println!();
    //     for j in i*300..(i+1)*300 {
    //         match z_buf[j] {
    //             0. => print!("■"),
    //             _ => print!("□")
    //         }
    //     }
    // }
}
#[inline]
#[target_feature(enable = "avx512f")]
unsafe fn barycentric_intrinsic(x0: f32, y0: f32, z0: f32, x1: f32, y1: f32, z1: f32, x2: f32, y2: f32, z2: f32, z_buffer: *mut f32) {
    let BASE_COORDS: __m512 = _mm512_set_ps(0., 1., 2., 3., 4., 5., 6., 7., 8., 9., 10., 11., 12., 13., 14., 15.);
    let ZERO: __m512 = _mm512_setzero_ps();
    let ONE: __m512 = _mm512_set1_ps(1.0);

    let (v0x, v0y) = (x1-x0,y1-y0);

    let (v1x, v1y) = (x2-x0,y2-y0);
    let d00 = v0x * v0x + v0y * v0y;
    let d01 = v0x * v1x + v0y * v1y;
    let d11 = v1x * v1x + v1y * v1y;
    let denom = d00 * d11 - d01 * d01;
    if denom.abs() < f32::EPSILON {
        return;
    }
    let denom = 1. / denom;
    let (x_min, y_min) = (x0.min(x1).min(x2).floor() as usize, y0.min(y1).min(y2).floor() as usize);
    let (x_max, y_max) = (x0.max(x1).max(x2).ceil() as usize, y0.max(y1).max(y2).ceil() as usize);

    let (v0x, v0y, v1x, v1y, d00, d01, d11, denom, v0z, v1z, v2z) =
    (
        _mm512_set1_ps(v0x),
        _mm512_set1_ps(v0y),
        _mm512_set1_ps(v1x),
        _mm512_set1_ps(v1y),
        _mm512_set1_ps(d00*denom),
        _mm512_set1_ps(d01*denom),
        _mm512_set1_ps(d11*denom),
        _mm512_set1_ps(denom),
        _mm512_set1_ps(z0),
        _mm512_set1_ps(z1),
        _mm512_set1_ps(z2),
        );
    let (x0, y0) = (x0 - 0.5, y0 - 0.5);
    for y in y_min..y_max {
        let v2y = _mm512_set1_ps(y as f32 - y0);
        for x in (x_min..x_max).step_by(16) {
            let rem = x_max.saturating_sub(x);
            let mask: __mmask16 = if rem >= 16 {
                0xFFFFu16 as __mmask16
            } else if rem == 0 {
                0
            } else { ((1u32 << rem) - 1) as __mmask16 };

            let v2x = _mm512_add_ps(_mm512_set1_ps(x as f32 - x0), BASE_COORDS);
            let d20 = _mm512_fmadd_ps(v2x, v0x, _mm512_mul_ps(v2y, v0y));
            let d21 = _mm512_fmadd_ps(v2x, v1x, _mm512_mul_ps(v2y, v1y));
            let u = _mm512_fmsub_ps(d11, d20, _mm512_mul_ps(d01, d21));
            let mask_u = _mm512_cmp_ps_mask::<_CMP_GE_OQ>(u, ZERO);
            let v = _mm512_fmsub_ps(d00, d21, _mm512_mul_ps(d01, d20));
            let mask_v = _mm512_cmp_ps_mask::<_CMP_GE_OQ>(v, ZERO);
            let w = _mm512_sub_ps(ONE, _mm512_add_ps(u, v));
            let mask_w = _mm512_cmp_ps_mask::<_CMP_GE_OQ>(w, ZERO);

            let store_mask = mask_u & mask_v & mask_w & mask;

            if store_mask != 0 {
                let z0w = _mm512_mul_ps(v0z, w);
                let z1u = _mm512_mul_ps(v1z, u);
                let z2v = _mm512_mul_ps(v2z, v);
                let z = _mm512_add_ps(z0w, _mm512_add_ps(z1u, z2v));
                let dst_ptr = z_buffer.add(y * WIDTH + x);
                _mm512_mask_storeu_ps(dst_ptr, store_mask, z);
            }
        }
    }
}

fn barycentric(x0: f32, y0: f32, z0: f32, x1: f32, y1: f32, z1: f32, x2: f32, y2: f32, z2: f32, z_buffer: &mut [f32]) {
    let (v0x, v0y) = (x1-x0,y1-y0);
    let (v1x, v1y) = (x2-x0,y2-y0);
    let d00 = v0x * v0x + v0y * v0y;
    let d01 = v0x * v1x + v0y * v1y;
    let d11 = v1x * v1x + v1y * v1y;
    let denom = d00 * d11 - d01 * d01;
    if denom.abs() < f32::EPSILON {
        return;
    }
    let denom = 1. / denom;
    let (x_min, y_min) = (x0.min(x1).min(x2).floor() as usize, y0.min(y1).min(y2).floor() as usize);
    let (x_max, y_max) = (x0.max(x1).max(x2).ceil() as usize, y0.max(y1).max(y2).ceil() as usize);
    let x_range = x_max - x_min;
    for y in y_min..y_max {
        let i = y * WIDTH;
        for x in x_min..x_max {
            let (v2x, v2y) = (x as f32 + 0.5 - x0, y as f32 + 0.5 - y0);
            let d20 = v2x * v0x + v2y * v0y;
            let d21 = v2x * v1x + v2y * v1y;
            let u = (d11 * d20 - d01 * d21) * denom;
            if u < 0. { continue; }
            let v = (d00 * d21 - d01 * d20) * denom;
            if v < 0. { continue; }
            let w = 1. - u - v;
            if w < 0. { continue; }
            z_buffer[i+x] = z0 * w + z1 * u + z2 * v;
        }
    }
}

fn perp_dot(x0: f32, y0: f32, x1: f32, y1: f32) -> f32 {
    x0 * y1 - x1 * y0
}

fn dot(x0: f32, y0: f32, x1: f32, y1: f32) -> f32 {
    x0 * y0 + x1 * y1
}