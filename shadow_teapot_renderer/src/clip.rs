use crate::object::{Material, Triangle, VertexProc};
use crate::{HEIGHT, WIDTH};
use glam::{FloatExt, Vec4};

pub const F_HEIGHT: f32 = HEIGHT as f32;
pub const F_WIDTH: f32 = WIDTH as f32;

pub(crate) const CLIP_PLANES: [glam::Vec4; 6] = [
    glam::Vec4::from_array([1.0f32, 0.0f32, 0.0f32, 1.0f32]),
    glam::Vec4::from_array([-1.0f32, 0.0f32, 0.0f32, 1.0f32]),
    glam::Vec4::from_array([0.0f32, 1.0f32, 0.0f32, 1.0f32]),
    glam::Vec4::from_array([0.0f32, -1.0f32, 0.0f32, 1.0f32]),
    glam::Vec4::from_array([0.0f32, 0.0f32, 1.0f32, 1.0f32]),
    glam::Vec4::from_array([0.0f32, 0.0f32, -1.0f32, 1.0f32]),
];

#[inline(always)]
pub fn ndc_to_screen(vertex: &glam::Vec4) -> glam::Vec4 {
    let ndc = vertex / vertex.w;
    glam::Vec4::new(
        ndc.x.remap(-1.0, 1.0, 0.0, F_WIDTH),
        ndc.y.remap(-1.0, 1.0, 0.0, F_HEIGHT),
        vertex.z,
        vertex.w,
    )
}

#[inline(always)]
pub fn clip_b_sphere(point: glam::Vec4, radius: f32) -> bool {
    for plane in CLIP_PLANES {
        if plane.dot(point) < radius {
            // println!("Clipped");
            return false;
        }
    }
    true
}

pub fn clip_tri_against_all_planes(tri: [VertexProc; 3], mat: &Material) -> Vec<Triangle> {

    let mut poly: Vec<VertexProc> = tri.to_vec();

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
    for i in 1..(poly.len() - 1) {
        let [a, b, c] = [poly[0], poly[i], poly[i + 1]];
        result.push(Triangle {
            v0: a,
            v1: b,
            v2: c,
            aabb: Default::default(),
            inv_area: 0.0,
            material: &mat,
            light_space: vec![],
        });
    }
    result
}

pub fn clip_poly_against_plane(poly: &[VertexProc], plane: Vec4) -> Vec<VertexProc> {
    let mut out = Vec::new();
    if poly.len() == 0 {
        return out;
    }
    for (&a, &b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        let da = plane.dot(a.pos);
        let db = plane.dot(b.pos);

        if da >= 0.0 {
            out.push(a);
        }

        if (da >= 0.0) != (db >= 0.0) {
            let t = da / (da - db);
            let tt = (da/a.pos.w) / ((da/a.pos.w) - (db/b.pos.w));
            out.push(VertexProc {
                pos: a.pos + (b.pos - a.pos) * t,
                norm: a.norm + (b.norm - a.norm) * t,
                view: a.view + (b.view - a.view) * tt,
                world: a.world + (b.world - a.world) * tt,
            });
        }
    }
    out
}

// #[inline(always)]
// fn aabb_tri(tri: &[VertexProc; 3]) -> [usize; 4] {
//     let [sv0, sv1, sv2] = [tri[0].pos.xy(), tri[1].pos.xy(), tri[2].pos.xy()];
//     let aabb_min = sv0.min(sv1).min(sv2).as_usizevec2();
//     let aabb_max = sv0.max(sv1).max(sv2).as_usizevec2();
//
//     [aabb_min.x, aabb_min.y, aabb_max.x, aabb_max.y]
// }