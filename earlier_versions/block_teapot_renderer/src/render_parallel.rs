use crate::clip::{clip_b_sphere, clip_tri_against_all_planes, ndc_to_screen};
use crate::object::LightType::*;
use crate::object::{LightSource, Material, Object3D, Triangle, VertexProc};
use crate::{BAND_COUNT, BAND_HEIGHT, BAND_SIZE, WIDTH};
use glam::{Affine3A, Mat4, Vec2, Vec3A, Vec4, Vec4Swizzles};
use rayon::prelude::*;


pub fn render_objects_parallel<'a>(
    objects: &'a Vec<Object3D>,
    lights: &'a Vec<LightSource>,
    view_mat: Affine3A,
    proj_mat: Mat4,
    frame_buffer: &mut [u32],
    z_buffer: &mut [f32],
) {
    // let tim = Instant::now();

    let mut tris: Vec<Triangle> = Vec::new();

    for obj in objects {
        tris.extend(get_tris(obj, view_mat, proj_mat, lights));
    }

    // println!("get tri: {}", tim.elapsed().as_millis_f32());
    // let tim = Instant::now();

    let tri_blocks = tris.par_iter().map(|tri| {
        tri.tri_block(lights)
    }).collect::<Vec<_>>();

    // println!("blocks: {}", tim.elapsed().as_millis_f32());
    // let tim = Instant::now();

    let mut tri_to_band: Vec<Vec<[usize; 5]>> = vec![vec![]; BAND_COUNT];
    tri_blocks.iter().enumerate().for_each(|(i, tri_block)| {
        let y0 = tri_block.sy;
        let y1 = y0 + tri_block.height;
        let (b_min, b_max) = (
            (y0 / BAND_HEIGHT).min(BAND_COUNT - 1),
            (y1 / BAND_HEIGHT).min(BAND_COUNT - 1),
        );
        for j in b_min..=b_max {
            let t = j * BAND_HEIGHT;
            let y_min = y0.max(t);
            let y_max = y1.min(t + BAND_HEIGHT);
            tri_to_band[j].push([i, y_min%BAND_HEIGHT, y_max%BAND_HEIGHT, y_min-y0, y_max-y_min]);
        }
    });

    frame_buffer.par_chunks_mut(BAND_SIZE)
        .zip(z_buffer.par_chunks_mut(BAND_SIZE))
        .enumerate()
        .for_each(|(i, (f_chunk, z_chunk))| {
            let tris: &Vec<[usize; 5]> = &tri_to_band[i];
            for [tri_idx, y_min, y_max, y_diff, height] in tris {
                let tri = &tri_blocks[*tri_idx];
                let off_x = tri.sx;
                let c_block = &tri.color;
                let z_block = &tri.depth;
                for y in 0..*height {
                    let block_y = (y + y_diff)*tri.width;
                    let buffer_y = (y + y_min)*WIDTH + off_x;
                    for x in 0..tri.width.min(WIDTH - off_x) {
                        let block_idx = block_y + x;
                        let idx = buffer_y + x;
                        if z_block[block_idx] < z_chunk[idx] {
                            z_chunk[idx] = z_block[block_idx];
                            f_chunk[idx] = c_block[block_idx];
                        }
                    }
                }
            }
        });
    // for tri_block in tri_blocks {
    //     let off_y = tri_block.sy;
    //     let off_x = tri_block.sx;
    //     let f_buf = &tri_block.color;
    //     let z_buf = &tri_block.depth;
    //     for y in 0..tri_block.height {
    //         let block_y = tri_block.width * y;
    //         let buffer_y = (off_y + y) * WIDTH + off_x;
    //         for x in 0..tri_block.width {
    //             let block_idx = block_y + x;
    //             let idx = buffer_y + x;
    //             if z_buf[block_idx] < z_buffer[idx] {
    //                 z_buffer[idx] = z_buf[block_idx];
    //                 frame_buffer[idx] = f_buf[block_idx];
    //             }
    //         }
    //     }
    // }

    // println!("draw: {}", tim.elapsed().as_millis_f32());
    // let jobs: Vec<(usize, Vec<usize>)> = tris
    //     .par_iter()
    //     .enumerate()
    //     .map(|(i, tri)| {
    //
    //         let [_, y0, _, y1] = tri.aabb;
    //         let (b_min, b_max) = (
    //             (y0 / BAND_HEIGHT).min(BAND_COUNT - 1),
    //             (y1 / BAND_HEIGHT).min(BAND_COUNT - 1),
    //         );
    //         (i, (b_min..=b_max).collect())
    //     })
    //     .collect();
    //
    // for (tri_idx, tiles) in &jobs {
    //     for &tile in tiles {
    //         let t = tile * BAND_HEIGHT;
    //         let tri = &tris[*tri_idx];
    //         let mut aabb = tri.aabb.clone();
    //         aabb[1] = aabb[1].max(t);
    //         aabb[3] = aabb[3].min(t + BAND_HEIGHT - 1);
    //         buffer_bands[tile].job_queue.push_back(RenderJob {
    //             job_type: Depth([tri.v0.pos, tri.v1.pos, tri.v2.pos], aabb, WIDTH, BAND_SIZE),
    //         });
    //         buffer_bands[tile].job_queue.push_back(RenderJob {
    //             job_type: Color(*tri_idx, aabb),
    //         });
    //     }
    // }

    // buffer_bands.par_iter_mut().for_each(move |band| {
    //     band.process_jobs(Some(&tris), Some(lights));
    // });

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
    lights: &[LightSource],
    framebuffer: &mut [u32],
    z_buffer: &mut [f32],
) {
    let [sv0, sv1, sv2] = [tri.v0.pos, tri.v1.pos, tri.v2.pos];
    let (sv0_2, sv1_2, sv2_2) = (sv0.xy(), sv1.xy(), sv2.xy());
    let inv_area = tri.inv_area;

    let [v0, v1, v2] = [tri.v0.view, tri.v1.view, tri.v2.view];
    let [n0, n1, n2] = [tri.v0.norm, tri.v1.norm, tri.v2.norm];

    let [w0, w1, w2] = [1.0 / sv0.w, 1.0 / sv1.w, 1.0 / sv2.w];

    let (shine, diffuse, specular, m_color) = (
        tri.material.shine,
        tri.material.diffuse,
        tri.material.specular,
        tri.material.color,
    );

    let [x0, y0, x1, y1] = tri.aabb;

    let light_depths = &tri.light_space;

    for y in y0..=y1 {
        for x in x0..=x1 {
            let idx = (y * WIDTH + x) % BAND_SIZE;

            let frag_coord = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);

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
                0,
                0
            );

            let color_vec = ((intensity * m_color).clamp(Vec3A::ZERO, Vec3A::ONE) * 255.0).as_uvec3();
            let color = (color_vec.x << 16) | (color_vec.y << 8) | color_vec.z;
            framebuffer[idx] = color;
        }
    }
}

pub(crate) fn compute_lighting(
    lights: &[LightSource],
    v_p: Vec3A,
    normal: Vec3A,
    shine: f32,
    diffuse: f32,
    specular: f32,
    light_depths: &Vec<[Vec4; 3]>,
    b0: f32,
    b1: f32,
    b2: f32,
    x0: usize,
    y0: usize,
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
                let spec = specular * h.dot(normal).max(0.0).powf(shine);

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
    shine: f32,
    diffuse: f32,
    specular: f32,
) -> f32 {
    let half_dir = (view_dir + light_dir).normalize();
    let spec_dot = half_dir.dot(normal).max(0.0);
    diffuse + spec_dot.powf(shine) * specular
}



#[inline(always)]
pub(crate) fn area(a: Vec2, b: Vec2, c: Vec2) -> f32 {
    (b - a).perp_dot(c - a)
}


