use crate::object::{LightSource, Material, Object3D, VertexProc};
use crate::{BAND_SIZE, HEIGHT, TILES_H, TILE_COUNT, WIDTH};
use glam::{Vec3, Vec4Swizzles};
use crate::object::LightType::*;
use rayon::prelude::*;
use crate::clip::{clip_b_sphere, clip_tri_against_all_planes, ndc_to_screen};

const VP_MAX: glam::USizeVec2 = glam::USizeVec2::new(WIDTH-1, HEIGHT-1);

pub fn render_objects_parallel(objects: &Vec<Object3D>, lights: &Vec<LightSource>, view_mat: glam::Mat4, proj_mat: glam::Mat4, frame_buffer: &mut [u32], z_buffer: &mut [f32]) {
    let mut tris: Vec<([VertexProc; 3], &Material)> = Vec::new();

    for obj in objects {
        tris.extend(get_tris(obj, view_mat, proj_mat));
    }

    let mut tile_buckets: Vec<Vec<(usize, (usize, usize, usize, usize))>> = vec![Vec::new(); TILE_COUNT];

    let jobs: Vec<(usize, (usize, usize, usize, usize), Vec<usize>)> = tris.par_iter_mut()
        .enumerate()
        .map(|(i, tri)| {
            tri.0[0].pos = ndc_to_screen(&tri.0[0].pos);
            tri.0[1].pos = ndc_to_screen(&tri.0[1].pos);
            tri.0[2].pos = ndc_to_screen(&tri.0[2].pos);

            let [x0, y0, x1, y1] = aabb_tri(&mut tri.0);

            let (b_min, b_max) = ((y0/TILES_H).min(TILE_COUNT - 1), (y1/TILES_H).min(TILE_COUNT - 1));


            (i, (x0, y0, x1, y1), (b_min..=b_max).collect())


    }).collect();

    for (i, (x0,y0,x1,y1), tiles) in jobs {
        for tile in tiles {
            let t = tile*TILES_H;
            tile_buckets[tile].push((i, (x0, y0.max(t), x1, y1.min(t + TILES_H - 1))));
        }
    }

    frame_buffer
        .par_chunks_mut(BAND_SIZE)
        .zip(z_buffer.par_chunks_mut(BAND_SIZE))
        .zip(tile_buckets.par_iter())
        .for_each( |((frame_chunk, z_chunk), jobs)| {
            for &(tri_index, aabb) in jobs {
                let tri = tris[tri_index];
                render_tri_in_tile(
                    tri.0,
                    tri.1,
                    aabb,
                    lights,
                    frame_chunk,
                    z_chunk
                );
            }
        });
}

pub fn get_tris(obj: &Object3D, view_mat: glam::Mat4, proj_mat: glam::Mat4) -> Vec<([VertexProc; 3], &Material)> {
    let model_mat = obj.model_matrix();
    let mv_mat = view_mat * model_mat;
    let mvp_mat = proj_mat * mv_mat;

    let b_sphere = obj.bounding_sphere();
    let p = mvp_mat * b_sphere.0.extend(1.0);
    // let r = -b_sphere.1 * 0.5 * model_mat.x_axis.length().max(model_mat.y_axis.length()).max(model_mat.z_axis.length());
    let r = -b_sphere.1 * obj.scale.max_element(); //fix later


    if !clip_b_sphere(p, r) {
        return vec![];
    }
    let normal_mat = mv_mat.inverse().transpose();
    let mvp_pts: Vec<(glam::Vec4, glam::Vec3, glam::Vec3)> = obj.vertices.iter().map(|&v| (mvp_mat.mul_vec4(v.pos), mv_mat.transform_point3(v.pos.truncate()), normal_mat.transform_vector3(v.norm))).collect();
    let mut tris: Vec<([VertexProc; 3], &Material)> = obj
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
                    },
                    VertexProc {
                        pos: p1.0,
                        view: p1.1,
                        norm: p1.2,
                    },
                    VertexProc {
                        pos: p2.0,
                        view: p2.1,
                        norm: p2.2,
                    }
                ],
                &obj.materials[i3],
            )
        })
        .collect();
    let mut next = Vec::new();
    for (tri, mat) in tris.drain(..) {
        next.extend( clip_tri_against_all_planes(tri, mat) );
    }
    next
}

fn render_tri_in_tile(vertices: [VertexProc; 3], material: &Material, aabb: (usize, usize, usize, usize), lights: &Vec<LightSource>, framebuffer: &mut [u32], z_buffer: &mut [f32]) {
    let [sv0, sv1, sv2] = [vertices[0].pos, vertices[1].pos, vertices[2].pos];
    let (sv0_2, sv1_2, sv2_2) = (sv0.xy(), sv1.xy(), sv2.xy());
    let mut inv_area = area(sv0_2, sv1_2, sv2_2);
    if inv_area > 0.0 { return; }
    inv_area = 1.0 / inv_area;

    let [v0, v1, v2] = [vertices[0].view, vertices[1].view, vertices[2].view];
    let [n0, n1, n2] = [vertices[0].norm, vertices[1].norm, vertices[2].norm];


    let [w0, w1, w2] = [1.0/sv0.w, 1.0/sv1.w, 1.0/sv2.w];

    let (shine, diffuse, specular, m_color) = (material.shine, material.diffuse, material.specular, material.color);

    let (x0, y0, x1, y1) = aabb;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let frag_coord = glam::Vec2::new(x as f32 + 0.5, y as f32 + 0.5);

            let b0 = area(frag_coord, sv1_2, sv2_2) * inv_area;
            let b1 = area(sv0_2, frag_coord, sv2_2) * inv_area;
            let b2 = area(sv0_2, sv1_2, frag_coord) * inv_area;

            if b0 < 0.0 || b1 < 0.0 || b2 < 0.0 {
                continue;
            }

            let inv_w = 1.0 / (b0 * w0 + b1 * w1 + b2 * w2);

            let z = (b0*sv0.z*w0 + b1*sv1.z*w1 + b2*sv2.z*w2) * inv_w;

            let idx = (y * WIDTH + x) % BAND_SIZE;
            if z >= z_buffer[idx] {
                continue;
            }
            z_buffer[idx] = z;

            let v_p = b0*v0 + b1*v1 + b2*v2;
            let normal = (b0*n0 + b1*n1 + b2*n2).normalize();

            let intensity = compute_lighting(lights, v_p, normal, shine, diffuse, specular);

            let color_vec = ((intensity * m_color).clamp(Vec3::ZERO, Vec3::ONE) * 255.0).as_uvec3();
            let color = (color_vec.x << 16) | (color_vec.y << 8) | color_vec.z;
            framebuffer[idx] = color;
        }
    }
}

fn compute_lighting(lights: &Vec<LightSource>, v_p: Vec3, normal: Vec3, shine: f32, diffuse: f32, specular: f32) -> f32 {
    let mut intensity = 0.0;
    // let view_dir = (dir - v_p).normalize();
    let view_dir = (-v_p).normalize();
    for light in lights {
        match light.light_type {
            Ambient => intensity += light.intensity,
            Point => {
                let light_dir = light.light_vec - v_p;
                let dist = light_dir.length();
                if dist == 0.0 { continue; }
                let l = light_dir / dist;
                let falloff = light.intensity / (dist * dist);
                let n_l = normal.dot(l).max(0.0);
                let diff = diffuse * n_l;
                let h = (view_dir + l).normalize();
                let spec = specular * h.dot(normal).max(0.0).powf(shine);

                intensity += falloff * (diff + spec)


            },
            Directional => {
                let light_dir = (-light.light_vec).normalize();
                let n_l = normal.dot(light_dir).max(0.0);
                if n_l > 0.0 {
                    let brdf = b_phong(light_dir, view_dir, normal, shine, diffuse, specular);
                    intensity += brdf * n_l * light.intensity;
                }
            }
        }
    }
    intensity
}

fn b_phong(light_dir: Vec3, view_dir: Vec3, normal: Vec3, shine: f32, diffuse: f32, specular: f32) -> f32 {
    let half_dir = (view_dir + light_dir).normalize();
    let spec_dot = half_dir.dot(normal).max(0.0);
    diffuse + spec_dot.powf(shine) * specular

}



#[inline (always)]
fn aabb_tri(tri: &mut [VertexProc; 3]) -> [usize; 4] {
    let [sv0, sv1, sv2] = [tri[0].pos.xy(), tri[1].pos.xy(), tri[2].pos.xy()];
    let aabb_min = sv0.min(sv1).min(sv2).as_usizevec2();
    let aabb_max = sv0.max(sv1).max(sv2).as_usizevec2();

    [aabb_min.x, aabb_min.y, aabb_max.x, aabb_max.y]
}



#[inline (always)]
fn area(a: glam::Vec2, b: glam::Vec2, c: glam::Vec2) -> f32 {
    (b - a).perp_dot(c - a)
}