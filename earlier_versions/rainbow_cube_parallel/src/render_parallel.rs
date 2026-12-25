use crate::object::{Object3D, Vertex};
use crate::render::clip_tri_against_all_planes;
use crate::{BAND_SIZE, HEIGHT, TILES_H, TILE_COUNT, WIDTH};
use glam::{FloatExt, Vec4Swizzles};
use rayon::prelude::*;

const VP_MAX: glam::USizeVec2 = glam::USizeVec2::new(WIDTH-1, HEIGHT-1);

pub fn render_objects_parallel(objects: &Vec<Object3D>, vp_mat: glam::Mat4, frame_buffer: &mut [u32], z_buffer: &mut [f32]) {
    let mut tris: Vec<[Vertex; 3]> = Vec::new();

    for obj in objects {
        tris.extend(get_tris(obj, vp_mat));
    }

    let mut tile_buckets: Vec<Vec<(usize, (usize, usize, usize, usize))>> = vec![Vec::new(); TILE_COUNT];

    let jobs: Vec<(usize, (usize, usize, usize, usize), Vec<usize>)> = tris.par_iter_mut()
        .enumerate()
        .map(|(i, tri)| {
            tri[0].pos = ndc_to_screen(&tri[0].pos);
            tri[1].pos = ndc_to_screen(&tri[1].pos);
            tri[2].pos = ndc_to_screen(&tri[2].pos);

            let [x0, y0, x1, y1] = aabb_tri(tri);

            let (b_min, b_max) = ((y0.saturating_sub(1))/TILES_H, y1.saturating_sub(1)/TILES_H);


            (i, (x0, y0, x1, y1), (b_min..=b_max).collect())


        //
        // let mut tile_bucket: Vec<(usize, (usize, usize, usize, usize))> = Vec::new();
        // for b in b_min..=b_max {
        //     let t = b*TILES_H;
        //     y0 = y0.max(t);
        //     tile_bucket.push((i, (x0, y0, x1, y1.min(t + TILES_H-1))));
        // }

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
                    tri,
                    aabb,
                    frame_chunk,
                    z_chunk
                );
            }
        });
}


fn render_tri_in_tile(vertices: [Vertex; 3], aabb: (usize, usize, usize, usize), framebuffer: &mut [u32], z_buffer: &mut [f32]) {
    let area = |a: glam::Vec2, b: glam::Vec2, c: glam::Vec2| (b - a).perp_dot(c - a);
    let [sv0, sv1, sv2] = [vertices[0].pos, vertices[1].pos, vertices[2].pos];
    let (sv0_2, sv1_2, sv2_2) = (sv0.xy(), sv1.xy(), sv2.xy());
    let mut inv_area = area(sv0_2, sv1_2, sv2_2);
    if inv_area > 0.0 { return; }
    inv_area = 1.0 / inv_area;

    let [c0, c1, c2] = [vertices[0].color, vertices[1].color, vertices[2].color];

    let [w0, w1, w2] = [1.0/sv0.w, 1.0/sv1.w, 1.0/sv2.w];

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

            let color_vec = (((b0 * c0 * w0 + b1 * c1 * w1 + b2 * c2 * w2) * inv_w).clamp(glam::Vec3::ZERO, glam::Vec3::ONE) * 255.0).as_uvec3();
            let color = (color_vec.x << 16) | (color_vec.y << 8) | color_vec.z;
            framebuffer[idx] = color;
        }
    }
}


pub fn get_tris(obj: &Object3D, vp_mat: glam::Mat4) -> Vec<[Vertex; 3]> {
    let model_mat = obj.model_matrix();
    let mvp_mat = vp_mat * model_mat;
    let b_sphere = obj.bounding_sphere();
    let p = mvp_mat * b_sphere.0.extend(1.0);
    // let r = -b_sphere.1 * 0.5 * model_mat.x_axis.length().max(model_mat.y_axis.length()).max(model_mat.z_axis.length());
    let r = -b_sphere.1 * obj.scale.max_element(); //fix later

    for plane in crate::render::CLIP_PLANES.iter() {
        if plane.dot(p) < r {
            // println!("Culled!");
            return vec![];
        }
    }
    let mvp_pts: Vec<glam::Vec4> = obj.vertices.iter().map(|&v| mvp_mat.mul_vec4(v.pos)).collect();

    let mut tris: Vec<[Vertex; 3]> = Vec::new();
    for chunk in obj.indices.chunks_exact(3) {
        let (i0, i1, i2) = (chunk[0], chunk[1], chunk[2]);
        tris.extend(
            clip_tri_against_all_planes(
                [
                    Vertex {
                        pos: mvp_pts[i0],
                        color: obj.vertices[i0].color,
                    },
                    Vertex {
                        pos: mvp_pts[i1],
                        color: obj.vertices[i1].color,
                    },
                    Vertex {
                        pos: mvp_pts[i2],
                        color: obj.vertices[i2].color,
                    }
                ]
            ))
        }
    tris
}

#[inline (always)]
fn aabb_tri(tri: &mut [Vertex; 3]) -> [usize; 4] {
    let [sv0, sv1, sv2] = [tri[0].pos.xy(), tri[1].pos.xy(), tri[2].pos.xy()];
    let aabb_min = sv0.min(sv1).min(sv2).as_usizevec2();
    let aabb_max = sv0.max(sv1).max(sv2).as_usizevec2();

    [aabb_min.x, aabb_min.y, aabb_max.x, aabb_max.y]
}

#[inline (always)]
fn ndc_to_screen(vertex: &glam::Vec4) -> glam::Vec4 {
    let ndc = vertex / vertex.w;
    glam::Vec4::new(
        ndc.x.remap(-1.0, 1.0, 0.0, crate::render::F_WIDTH),
        ndc.y.remap(-1.0, 1.0, 0.0, crate::render::F_HEIGHT),
        ndc.z,
        vertex.w
    )
}
