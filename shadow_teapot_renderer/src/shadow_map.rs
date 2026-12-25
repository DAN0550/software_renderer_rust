use crate::clip::{clip_b_sphere, CLIP_PLANES};
use crate::object::Object3D;
use glam::{FloatExt, Mat4, Vec3Swizzles, Vec4, Vec4Swizzles};

pub fn get_tris_light<'a>(obj: &'a Object3D<'a>, light_mat: Mat4) -> Vec<[Vec4; 3]> {
    let mvp_mat = light_mat * obj.model_mat;

    let b_sphere = obj.b_sphere;

    if !clip_b_sphere(light_mat * b_sphere.0.extend(1.0), -b_sphere.1) {
        return vec![];
    }
    let mesh = obj.mesh;
    let mvp_pts: Vec<Vec4> = mesh
        .vertices
        .iter()
        .map(|&v| mvp_mat.mul_vec4(v.pos.extend(1.0)))
        .collect();
    let mut tris: Vec<[Vec4; 3]> = mesh
        .indices
        .chunks_exact(4)
        .map(|i| [mvp_pts[i[0]], mvp_pts[i[1]], mvp_pts[i[2]]])
        .collect();
    let mut next = Vec::new();
    for tri in tris.drain(..) {
        next.extend(clip_tri_depth(tri));
    }
    next
}

fn clip_tri_depth(tri: [Vec4; 3]) -> Vec<[Vec4; 3]> {
    let mut poly: Vec<Vec4> = tri.to_vec();

    for &plane in CLIP_PLANES.iter() {
        poly = clip_poly_depth(&poly, plane);
        if poly.is_empty() {
            break;
        }
    }

    if poly.len() < 3 {
        return Vec::new();
    }

    let mut result = Vec::new();
    for i in 1..(poly.len() - 1) {
        result.push([
            poly[0],
            poly[i],
            poly[i + 1],
        ]);
    }
    result
}

fn clip_poly_depth(poly: &[Vec4], plane: glam::Vec4) -> Vec<Vec4> {
    let mut out = Vec::new();
    if poly.is_empty() {
        return out;
    }
    for (&a, &b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        let da = plane.dot(a);
        let db = plane.dot(b);

        if da >= 0.0 {
            out.push(a);
        }

        if (da >= 0.0) != (db >= 0.0) {
            let t = da / (da - db);
            out.push(a + (b - a) * t);
        }
    }
    out
}
#[inline(always)]
pub fn aabb_tri_light(tri: &mut [Vec4; 3]) -> [usize; 4] {
    let [sv0, sv1, sv2] = [tri[0].xy(), tri[1].xy(), tri[2].xy()];
    let aabb_min = sv0.min(sv1).min(sv2).as_usizevec2();
    let aabb_max = sv0.max(sv1).max(sv2).as_usizevec2();

    [aabb_min.x, aabb_min.y, aabb_max.x, aabb_max.y]
}

#[inline(always)]
pub fn ndc_to_screen_custom(vertex: Vec4, width: f32, height: f32) -> Vec4 {
    let ndc = vertex / vertex.w;
    Vec4::new(
        ndc.x.remap(-1.0, 1.0, 0.0, width),
        ndc.y.remap(-1.0, 1.0, 0.0, height),
        vertex.z,
        vertex.w,
    )
}