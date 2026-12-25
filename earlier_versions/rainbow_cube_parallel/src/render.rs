use crate::object::{Object3D, Vertex};
use crate::{HEIGHT, WIDTH};
use glam::{FloatExt, USizeVec2, Vec4Swizzles};
use rayon::prelude::*;

pub(crate) const F_HEIGHT: f32 = HEIGHT as f32;
pub(crate) const F_WIDTH: f32 = WIDTH as f32;
const VP_MAX: glam::USizeVec2 = glam::USizeVec2::new(WIDTH-1, HEIGHT-1);
pub(crate) const CLIP_PLANES: [glam::Vec4; 6] = [
                                    glam::Vec4::from_array([1.0f32, 0.0f32, 0.0f32, 1.0f32]),
                                    glam::Vec4::from_array([-1.0f32, 0.0f32, 0.0f32, 1.0f32]),
                                    glam::Vec4::from_array([0.0f32, 1.0f32, 0.0f32, 1.0f32]),
                                    glam::Vec4::from_array([0.0f32, -1.0f32, 0.0f32, 1.0f32]),
                                    glam::Vec4::from_array([0.0f32, 0.0f32, 1.0f32, 1.0f32]),
                                    glam::Vec4::from_array([0.0f32, 0.0f32, -1.0f32, 1.0f32])
                                    ];

pub fn render_object(obj: &Object3D, vp_mat: glam::Mat4, framebuffer: &mut [u32], z_buffer: &mut [f32]) {
    let model_mat = obj.model_matrix();
    let mvp_mat = vp_mat * model_mat;
    let b_sphere = obj.bounding_sphere();
    let p = mvp_mat * b_sphere.0.extend(1.0);
    // let r = -b_sphere.1 * 0.5 * model_mat.x_axis.length().max(model_mat.y_axis.length()).max(model_mat.z_axis.length());
    let r = -b_sphere.1 * obj.scale.max_element(); //fix later

    for plane in CLIP_PLANES.iter() {
        if plane.dot(p) < r {
            // println!("Culled!");
            return;
        }
    }
    let mvp_pts: Vec<glam::Vec4> = obj.vertices.iter().map(|&v| mvp_mat.mul_vec4(v.pos)).collect();

    let mut tris: Vec<[Vertex; 3]> = obj
        .indices
        .chunks_exact(3)
        .map(|c| {
            [
                Vertex {
                    pos: mvp_pts[c[0]],
                    color: obj.vertices[c[0]].color,
                },
                Vertex {
                    pos: mvp_pts[c[1]],
                    color: obj.vertices[c[1]].color,
                },
                Vertex {
                    pos: mvp_pts[c[2]],
                    color: obj.vertices[c[2]].color,
                }
            ]
        })
        .collect();

    // for tri in tris.drain(..) {
    //     tris.extend( clip_tri_against_all_planes(tri) );
    // }
    // bruh
    // for tri in tris {
    //     render_primitive(tri, framebuffer, z_buffer);
    // }
    
    let mut next = Vec::new();
    for tri in tris.drain(..) {
        next.extend( clip_tri_against_all_planes(tri) );
    }

    for tri in next {
        render_primitive(tri, framebuffer, z_buffer);
    }
}


//changes: pulled 2d vecs (sv0, sv1, sv2) into variables, shaved off almost 20% of time?? check again later ig...
fn render_primitive(vertices: [Vertex; 3], frame_buffer: &mut [u32], z_buffer: &mut [f32]) {
    let area = |a: glam::Vec2, b: glam::Vec2, c: glam::Vec2| (b - a).perp_dot(c - a);
    let [sv0, sv1, sv2] = [ndc_to_screen(&vertices[0].pos), ndc_to_screen(&vertices[1].pos), ndc_to_screen(&vertices[2].pos)];
    let (sv0_2, sv1_2, sv2_2) = (sv0.xy(), sv1.xy(), sv2.xy());
    let mut inv_area = area(sv0_2, sv1_2, sv2_2);
    if inv_area > 0.0 { return; }
    inv_area = 1.0 / inv_area;
    let [c0, c1, c2] = [vertices[0].color, vertices[1].color, vertices[2].color];
    let aabb_min = sv0_2.min(sv1_2).min(sv2_2);
    let aabb_max = sv0_2.max(sv1_2).max(sv2_2);

    let i_aabb_min = aabb_min.floor().as_usizevec2().clamp(USizeVec2::ZERO, VP_MAX);
    let i_aabb_max = aabb_max.ceil().as_usizevec2().clamp(USizeVec2::ZERO, VP_MAX);

    let [w0, w1, w2] = [1.0/sv0.w, 1.0/sv1.w, 1.0/sv2.w];


    for y in i_aabb_min.y ..= i_aabb_max.y {
        for x in i_aabb_min.x ..= i_aabb_max.x {
            let frag_coord = glam::Vec2::new(x as f32 + 0.5, y as f32 + 0.5);

            let b0 = area(frag_coord, sv1_2, sv2_2) * inv_area;
            let b1 = area(sv0_2, frag_coord, sv2_2) * inv_area;
            let b2 = area(sv0_2, sv1_2, frag_coord) * inv_area;

            if b0 < 0.0 || b1 < 0.0 || b2 < 0.0 {
                continue;
            }

            let inv_w = 1.0 / (b0 * w0 + b1 * w1 + b2 * w2);

            let z = (b0*sv0.z*w0 + b1*sv1.z*w1 + b2*sv2.z*w2) * inv_w;

            let idx = y * WIDTH + x;
            if z >= z_buffer[idx] {
                continue;
            }
            z_buffer[idx] = z;

            let color_vec = (((b0 * c0 * w0 + b1 * c1 * w1 + b2 * c2 * w2) * inv_w).clamp(glam::Vec3::ZERO, glam::Vec3::ONE) * 255.0).as_uvec3();
            let color = (color_vec.x << 16) | (color_vec.y << 8) | color_vec.z;
            frame_buffer[idx] = color;
        }
    }
}


#[inline (always)]
fn ndc_to_screen(vertex: &glam::Vec4) -> glam::Vec4 {
    let ndc = vertex / vertex.w;
    glam::Vec4::new(
        ndc.x.remap(-1.0, 1.0, 0.0, F_WIDTH),
        ndc.y.remap(-1.0, 1.0, 0.0, F_HEIGHT),
        ndc.z,
        vertex.w
    )
}

pub(crate) fn clip_tri_against_all_planes(tri: [Vertex;3]) -> Vec<[Vertex;3]> {
    let mut poly: Vec<Vertex> = tri.to_vec();

    for &plane in CLIP_PLANES.iter() {
        poly = clip_poly_against_plane(&poly, plane);
        if poly.is_empty() {
            break;
        }
    }

    if poly.len() < 3 {
        return Vec::new();
    }

    let mut result = Vec::new();
    for i in 1 .. (poly.len() - 1) {
        result.push([ poly[0], poly[i], poly[i+1] ]);
    }
    result
}


fn clip_poly_against_plane(
    poly: &[Vertex],
    plane: glam::Vec4
) -> Vec<Vertex> {
    let mut out = Vec::new();
    let n = poly.len();
    if n == 0 { return out; }
    for (&a, &b) in poly
        .iter()
        .zip(poly.iter().cycle().skip(1))
    {
        let da = plane.dot(a.pos);
        let db = plane.dot(b.pos);

        // keep 'a' if inside
        if da >= 0.0 {
            out.push(a);
        }

        // if arc intersects the plane, add vertex
        if (da >= 0.0) != (db >= 0.0) {
            let t = da / (da - db);
            out.push(Vertex {
                pos:   a.pos   + (b.pos   - a.pos)   * t,
                color: a.color + (b.color - a.color) * t,
            });
        }
    }
    out
}