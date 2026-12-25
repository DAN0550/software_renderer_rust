use std::arch::x86_64::*;
// {__m256, _mm256_add_ps, _mm256_and_si256, _mm256_castps_si256, _mm256_cmp_ps, _mm256_fmadd_ps, _mm256_fmsub_ps, _mm256_load_ps, _mm256_maskstore_epi32, _mm256_maskstore_ps, _mm256_movemask_epi8, _mm256_mul_ps, _mm256_set1_epi32, _mm256_set1_ps, _mm256_set_ps, _mm256_sub_ps};
use crate::clip::{clip_b_sphere, clip_tri_against_all_planes, ndc_to_screen};
use crate::object::JobType::{Color, Depth};
use crate::object::LightType::*;
use crate::object::{BufferBand, LightSource, Material, Object3D, RenderJob, Triangle, VertexProc};
use crate::{BAND_COUNT, BAND_HEIGHT, BAND_SIZE, WIDTH};
use glam::{Affine3A, Mat4, Vec2, Vec3A, Vec4, Vec4Swizzles};
use rayon::prelude::*;


#[target_feature(enable = "avx2")]
pub fn render_objects_parallel<'a>(
    objects: &'a Vec<Object3D>,
    lights: &'a Vec<LightSource>,
    view_mat: Affine3A,
    proj_mat: Mat4,
    buffer_bands: &mut [BufferBand<'a>],
) {
    let mut tris: Vec<Triangle> = Vec::new();

    for obj in objects {
        tris.extend(get_tris(obj, view_mat, proj_mat, lights));
    }
    let jobs: Vec<(usize, Vec<usize>)> = tris
        .par_iter()
        .enumerate()
        .map(|(i, tri)| {

            let [_, y0, _, y1] = tri.aabb;
            let (b_min, b_max) = (
                (y0 / BAND_HEIGHT).min(BAND_COUNT - 1),
                (y1 / BAND_HEIGHT).min(BAND_COUNT - 1),
            );
            (i, (b_min..=b_max).collect())
        })
        .collect();

    for (tri_idx, tiles) in &jobs {
        for &tile in tiles {
            let t = tile * BAND_HEIGHT;
            let tri = &tris[*tri_idx];
            let mut aabb = tri.aabb.clone();
            aabb[1] = aabb[1].max(t);
            aabb[3] = aabb[3].min(t + BAND_HEIGHT - 1);
            buffer_bands[tile].job_queue.push_back(RenderJob {
                job_type: Depth([tri.v0.pos, tri.v1.pos, tri.v2.pos], aabb, WIDTH, BAND_SIZE),
            });
            buffer_bands[tile].job_queue.push_back(RenderJob {
                job_type: Color(*tri_idx, aabb),
            });
        }
    }

    buffer_bands.par_iter_mut().for_each(move |band| {
        band.process_jobs(Some(&tris), Some(lights));
    });
}

pub fn get_tris<'a>(
    obj: &'a Object3D<'a>,
    view_mat: Affine3A,
    proj_mat: Mat4,
    lights: &'a Vec<LightSource>,
) -> Vec<Triangle<'a>> {
    let model_mat = obj.model_mat;
    let mv_mat = view_mat * model_mat;
    let mvp_mat = proj_mat * mv_mat;

    let b_sphere = obj.b_sphere;
    let p = proj_mat * view_mat * b_sphere.0.extend(1.0);
    let r = -b_sphere.1; //fix later

    if !clip_b_sphere(p, r) {
        return vec![];
    }
    let mesh = obj.mesh;
    let mut normal_mat = mv_mat.inverse();
    normal_mat.matrix3 = normal_mat.matrix3.transpose();
    let mvp_pts: Vec<(Vec4, Vec3A, Vec3A, Vec4)> = mesh
        .vertices
        .iter()
        .map(|&v| {
            (
                mvp_mat.mul_vec4(v.pos.extend(1.0)),
                mv_mat.transform_point3a(v.pos),
                normal_mat.transform_vector3a(v.norm),
                model_mat.transform_point3a(v.pos).extend(1.0),
            )
        })
        .collect();
    let mut ts: Vec<([VertexProc; 3], &Material)> = mesh
        .indices
        .chunks_exact(4)
        .map(|i| {
            let (i0, i1, i2, i3) = (i[0], i[1], i[2], i[3]);
            let (p0, p1, p2) = (mvp_pts[i0], mvp_pts[i1], mvp_pts[i2]);
            (
                [
                    VertexProc {
                        pos: p0.0,
                        view: p0.1,
                        norm: p0.2,
                        world: p0.3,
                    },
                    VertexProc {
                        pos: p1.0,
                        view: p1.1,
                        norm: p1.2,
                        world: p1.3,
                    },
                    VertexProc {
                        pos: p2.0,
                        view: p2.1,
                        norm: p2.2,
                        world: p2.3,
                    },
                ],
                &mesh.materials[i3],
            )
        })
        .collect();
    let mut tris = Vec::new();
    for (tri, mat) in ts.drain(..) {
        tris.extend(clip_tri_against_all_planes(tri, mat));
    }
    tris.into_par_iter().filter_map(|mut tri| {
        tri.v0.pos = ndc_to_screen(&tri.v0.pos);
        tri.v1.pos = ndc_to_screen(&tri.v1.pos);
        tri.v2.pos = ndc_to_screen(&tri.v2.pos);


        //idea: use inv mat here or in previous part
        //it would be used to avoid carrying world coords here
        tri.aabb_tri();

        let inv_area = tri.compute_area();
        if inv_area.is_none() {
            return None;
        }
        tri.inv_area = inv_area.unwrap();
        tri.gen_light_pts(lights);

        Some(tri)
    }).collect()

}

pub fn render_tri_in_tile(
    tri: &Triangle,
    aabb: [usize; 4],
    lights: &[LightSource],
    framebuffer: &mut [u32],
    z_buffer: &mut [f32],
) {
    let [sv0, sv1, sv2] = [tri.v0.pos, tri.v1.pos, tri.v2.pos];
    let [sv0_2, sv1_2, sv2_2] = [sv0.xy(), sv1.xy(), sv2.xy()];
    let inv_area = tri.inv_area;
    // let [t21, t02] = [(sv1_2 - sv2_2).perp() * inv_area, (sv2_2 - sv0_2).perp() * inv_area];
    // let [c21, c02] = [sv2_2.perp_dot(sv1_2) * inv_area, sv0_2.perp_dot(sv2_2) * inv_area];

    let [v0, v1, v2] = [tri.v0.view, tri.v1.view, tri.v2.view];
    let [n0, n1, n2] = [tri.v0.norm, tri.v1.norm, tri.v2.norm];

    let [w0, w1, w2] = [1.0 / sv0.w, 1.0 / sv1.w, 1.0 / sv2.w];

    let (shine, diffuse, specular, m_color) = (
        tri.material.shine,
        tri.material.diffuse,
        tri.material.specular,
        tri.material.color,
    );

    let [x0, y0, x1, y1] = aabb;

    let light_depths = &tri.light_space;

    for y in y0..=y1 {
        let mut frag_coord = Vec2::new(f32::NAN, y as f32 + 0.5);
        for x in x0..=x1 {
            let idx = (y * WIDTH + x) % BAND_SIZE;
            frag_coord.x = x as f32 + 0.5;
            // let b0 = c21 + frag_coord.dot(t21);
            // if b0 < 0.0 { continue; }
            // let b1 = c02 + frag_coord.dot(t02);
            // if b1 < 0.0 { continue; }
            // let b2 = 1.0 - b0 - b1;
            // if b2 < 0.0 { continue; }
            let b0 = area(frag_coord, sv1_2, sv2_2) * inv_area;
            let b1 = area(sv0_2, frag_coord, sv2_2) * inv_area;
            let b2 = area(sv0_2, sv1_2, frag_coord) * inv_area;

            if b0 < 0.0 || b1 < 0.0 || b2 < 0.0 {
                continue;
            }


            let inv_w = 1.0 / (b0 * w0 + b1 * w1 + b2 * w2);

            let z = (b0 * sv0.z * w0 + b1 * sv1.z * w1 + b2 * sv2.z * w2) * inv_w;

            if z > z_buffer[idx] {
                continue;
            }

            let v_p = b0 * v0 + b1 * v1 + b2 * v2;
            let normal = (b0 * n0 + b1 * n1 + b2 * n2).normalize();

            let intensity = compute_lighting(
                lights,
                v_p,
                normal,
                shine,
                diffuse,
                specular,
                light_depths,
                b0,
                b1,
                b2,
            );

            let color_vec = ((intensity * m_color).clamp(Vec3A::ZERO, Vec3A::ONE) * 255.0).as_uvec3();
            let color = (color_vec.x << 16) | (color_vec.y << 8) | color_vec.z;
            framebuffer[idx] = color;
        }
    }
}

// unsafe fn render_tri_simd(
//     tri: &Triangle,
//     aabb: [usize; 4],
//     lights: &[LightSource],
//     framebuffer: *mut [u32],
//     z_buffer: *mut [f32],
// ) {
//     let
//     let d00 = v0.
//
// }

// idk what blud was trying to do but just remake your own one now k?
pub fn draw_tri(
    // p0: &[f32], p1: &[f32], p2: &[f32],
    // n0: &[f32], n1: &[f32], n2: &[f32],
    // uv0: &[f32], uv1: &[f32], uv2: &[f32],
    // material: &Material,
    [x0, y0, z0]: [f32; 3],
    [x1, y1, z1]: [f32; 3],
    [x2, y2, z2]: [f32; 3],
    zero256: __m256, one256: __m256,
    framebuffer: *mut u32, z_buffer: *mut f32,
) {
    let framebuffer = framebuffer.cast::<i32>();
    let (v0x, v0y) = (x1 - x0, y1 - y0);
    let (v1x, v1y) = (x2 - x0, y2 - y0);
    let d00 = v0x * v0x + v0y * v0y;
    let d01 = v0x * v1x + v0y * v1y;
    let d11 = v1x * v1x + v1y * v1y;
    let denom = d00 * d11 - d01 * d01;
    if denom < f32::EPSILON {
        return;
    }
    let denom = denom.recip();
    let (x_min, y_min) = (x0.min(x1).min(x2) as usize, y0.min(y1).min(y2) as usize);
    let (x_max, y_max) = (x0.max(x1).max(x2) as usize, y0.max(y1).max(y2) as usize);

    let (x0, y0) = (x0 - 0.5, y0 - 0.5);
    let (x_windows, remainder) = {
        let v2x_range = (x_min..x_max)
            .map(|x| x as f32 + 0.5)
            // .map(|x| x - x0)
            .array_chunks::<8>();

        (v2x_range.map(|[x0, x1, x2, x3, x4, x5, x6, x7]| unsafe {
            [
                // idk what past me did here, so either its some weird optimization he found, or he was sleepy
                _mm256_set_ps(x0 * v0x, x1 * v0x, x2 * v0x, x3 * v0x, x4 * v0x, x5 * v0x, x6 * v0x, x7 * v0x),
                _mm256_set_ps(x0 * v1x, x1 * v1x, x2 * v1x, x3 * v1x, x4 * v1x, x5 * v1x, x6 * v1x, x7 * v1x),
            ]
        }).collect::<Vec<[__m256; 2]>>(), //d20x, d21x
         (x_max%8..x_max))
    };
    let (d00, d01, d11, v0z, v1z, v2z) = unsafe {(
        _mm256_set1_ps(d00 * denom),
        _mm256_set1_ps(d01 * denom),
        _mm256_set1_ps(d11 * denom),
        // _mm256_set1_ps(p0[2]),
        // _mm256_set1_ps(p1[2]),
        // _mm256_set1_ps(p2[2]),
        _mm256_set1_ps(z0),
        _mm256_set1_ps(z1),
        _mm256_set1_ps(z2),
    )};
    //todo! handle remainder of x and perspective correctness
    for y in y_min..y_max {
        let iy = y * WIDTH;
        // let v2y = y as f32 - y0;
        let v2y = y as f32;
        unsafe {
            let d0y = _mm256_set1_ps(v2y * v0y);
            let d1y = _mm256_set1_ps(v2y * v1y);
            x_windows.iter().enumerate().for_each(|(ix, d2x)| {
                let d20 = _mm256_add_ps(d2x[0], d0y);
                let d21 = _mm256_add_ps(d2x[1], d1y);

                let v = _mm256_fmsub_ps(d11, d20, _mm256_mul_ps(d01, d21));
                let mut mask256 = _mm256_castps_si256(_mm256_cmp_ps::<_CMP_GE_OQ>(v, zero256));
                if _mm256_movemask_epi8(mask256) == 0 { return }

                let w = _mm256_fmsub_ps(d00, d21, _mm256_mul_ps(d01, d20));
                mask256 = _mm256_and_si256(mask256, _mm256_castps_si256(_mm256_cmp_ps::<_CMP_GE_OQ>(w, zero256)));
                if _mm256_movemask_epi8(mask256) == 0 { return }

                let u = _mm256_sub_ps(_mm256_sub_ps(one256, v), w);
                mask256 = _mm256_and_si256(mask256, _mm256_castps_si256(_mm256_cmp_ps::<_CMP_GE_OQ>(u, zero256)));
                if _mm256_movemask_epi8(mask256) == 0 { return }

                let z = _mm256_fmadd_ps(
                    w, v0z,
                    _mm256_fmadd_ps(
                        u, v1z,
                        _mm256_mul_ps(v, v2z)
                    )
                );
                // let z_buf = z_buffer.add(iy + ix);
                let idx = iy + ix * 8;
                let z_buf = z_buffer.add(idx);
                let mask256i = _mm256_and_si256(
                    mask256,
                    _mm256_castps_si256(
                        _mm256_cmp_ps::<_CMP_LT_OQ>(
                            z,
                            // _mm256_load_ps(z_buf)
                            _mm256_loadu_ps(
                                z_buf
                            )
                        )));
                if _mm256_movemask_epi8(mask256i) == 0 { return }
                _mm256_maskstore_ps(z_buf, mask256i, z);
                let color = _mm256_set1_epi32(0xFF0000FFu32 as i32);
                _mm256_maskstore_epi32(framebuffer.add(idx), mask256i, color);
            })}
    }
}
fn compute_lighting(
    lights: &[LightSource],
    v_p: Vec3A,
    normal: Vec3A,
    shine: i32,
    diffuse: f32,
    specular: f32,
    light_depths: &Vec<[Vec4; 3]>,
    b0: f32,
    b1: f32,
    b2: f32,
) -> f32 {
    let mut intensity = 0.0;
    // let view_dir = (dir - v_p).normalize();
    let view_dir = (-v_p).normalize();
    for (i, light) in lights.iter().enumerate() {
        match light.light_type {
            Ambient => intensity += light.intensity,
            Point => {
                let light_dir = light.light_vec - v_p;
                let dist = light_dir.length();
                if dist == 0.0 {
                    continue;
                }
                let l = light_dir / dist;
                let falloff = light.intensity / (dist * dist);
                let n_l = normal.dot(l).max(0.0);
                let diff = diffuse * n_l;
                let h = (view_dir + l).normalize();
                let spec = specular * h.dot(normal).max(0.0).powi(shine);

                intensity += falloff * (diff + spec)
            }
            Directional => {
                let light_dir = (-light.light_vec).normalize();
                let n_l = normal.dot(light_dir).max(0.0);

                let l_z = light_depths[i];
                let (l0, l1, l2) = (l_z[0], l_z[1], l_z[2]);

                let frag_coords = l0.xy() * b0 + l1.xy() * b1 + l2.xy() * b2;

                let inv_w = b0*l0.w + b1*l1.w + b2*l2.w;
                if inv_w == 0.0 { continue;}

                let light_z = (b0*l0.z*l0.w + b1*l1.z*l1.w + b2*l2.z*l2.w)/inv_w;

                let sx = (frag_coords.x + 0.5).floor() as usize;
                let sy = (frag_coords.y + 0.5).floor() as usize;

                let idx = (sy) * (light.sm_width as usize) + (sx);

                let bias = (0.005 * (1.0 - n_l)).max(0.0005);
                if light_z - bias > light.shadow_map[idx] {
                    continue;
                }
                if n_l > 0.0 {
                    let brdf = b_phong(light_dir, view_dir, normal, shine, diffuse, specular);
                    intensity += brdf * n_l * light.intensity;
                }
            }
        }
    }
    intensity
}

fn b_phong(
    light_dir: Vec3A,
    view_dir: Vec3A,
    normal: Vec3A,
    shine: i32,
    diffuse: f32,
    specular: f32,
) -> f32 {
    let half_dir = (view_dir + light_dir).normalize();
    let spec_dot = half_dir.dot(normal).max(0.0);
    diffuse + spec_dot.powi(shine) * specular
}



#[inline(always)]
fn area(a: Vec2, b: Vec2, c: Vec2) -> f32 {
    (c - a).perp_dot(b - a)
}
#[inline(always)]
fn areaa(a: glam::Vec2, b: glam::Vec2, c: glam::Vec2) -> Option<f32> {
    let area = (c - a).perp_dot(b - a);
    if area >= 0.0 {
        return Some(area);
    }
    None
}