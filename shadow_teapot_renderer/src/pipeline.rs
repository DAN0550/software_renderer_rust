use glam::{Vec2, Vec4, Vec4Swizzles};

pub fn depth_pass(vertices: [Vec4; 3], aabb: [usize; 4], z_buf: &mut [f32], width: usize, band_size: usize) {
    let Some(((v0, v1, v2), inv_area)) = pass_setup(&vertices) else {
        return;
    };
    // let [t21, t02] = [(v1 - v2).perp() * inv_area, (v2 - v0).perp() * inv_area];
    // let [c21, c02] = [v2.perp_dot(v1) * inv_area, v0.perp_dot(v2) * inv_area];
    let [sv0, sv1, sv2] = vertices;

    let [w0, w1, w2] = [1.0 / sv0.w, 1.0 / sv1.w, 1.0 / sv2.w];

    let [x0, y0, x1, y1] = aabb;
    for y in y0..=y1 {
        let mut frag_coord = Vec2::new(f32::NAN, y as f32 + 0.5);
        for x in x0..=x1 {
            frag_coord.x = x as f32 + 0.5;
            // let b0 = c21 + frag_coord.dot(t21);
            // if b0 < 0.0 { continue; }
            // let b1 = c02 + frag_coord.dot(t02);
            // if b1 < 0.0 { continue; }
            // let b2 = 1.0 - b0 - b1;
            // if b2 < 0.0 { continue; }
            let b0 = area(frag_coord, v1, v2) * inv_area;
            let b1 = area(v0, frag_coord, v2) * inv_area;
            let b2 = area(v0, v1, frag_coord) * inv_area;
            if b0 < 0.0 || b1 < 0.0 || b2 < 0.0 {
                continue;
            }


            let inv_w = 1.0 / (b0 * w0 + b1 * w1 + b2 * w2);

            let z = (b0 * sv0.z * w0 + b1 * sv1.z * w1 + b2 * sv2.z * w2) * inv_w;

            let idx = (y * width + x) % band_size;

            if z < z_buf[idx] {
                z_buf[idx] = z
            }
        }
    }
}

#[inline(always)]
fn pass_setup(vertices: &[Vec4; 3]) -> Option<((Vec2, Vec2, Vec2), f32)> {
    let (sv0_2, sv1_2, sv2_2) = (vertices[0].xy(), vertices[1].xy(), vertices[2].xy());
    let inv_area = area(sv0_2, sv1_2, sv2_2);
    if inv_area <= 0.0 {
        return None;
    }
    Some(((sv0_2, sv1_2, sv2_2), 1.0 / inv_area))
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
