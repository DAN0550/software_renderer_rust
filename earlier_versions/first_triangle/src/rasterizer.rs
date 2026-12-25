use euclid::*;
use crate::U_WIDTH;



pub struct Shape {
    pub vertices: Vec<Vector3D<f64,f64>>,
    pub indices: Vec<Triangle>,
    //pub normals: Vec<Vector3D<f64,f64>>,
}

struct Triangle (usize,usize,usize,[u8;4]);

// impl Shape {
//     fn draw(self, framebuffer: &mut [u8]) {
//         let projected = self.project();
//         for tri in self.indices {
//
//         }
//     }
//
//     // fn project(self)
// }


pub fn fill(framebuffer: &mut [u8], v0: Vector3D<f64, f64>, v1: Vector3D<f64, f64>, v2: Vector3D<f64, f64>, c: [u8; 4]) {
    let v_min = v0.min(v1).min(v2).floor().to_usize();
    let v_max = v0.max(v1).max(v2).ceil().to_usize();
    let mut inv_area2 = edge(v0, v1, v2);
    if inv_area2 == 0.0 {return;} else { inv_area2=1.0/inv_area2 }
    for y in v_min.y..=v_max.y {
        for x in v_min.x..=v_max.x {
            let p: Vector3D<f64, f64> = vec3(x as f64 + 0.5, y as f64 + 0.5, 1.0);
            let u = edge(v1, v2, p)*inv_area2;
            let v = edge(v2, v0, p)*inv_area2;
            let w = edge(v0, v1, p)*inv_area2;
            if 0.0 <= u && 0.0 <= v && 0.0 <= w {
                let idx = (x + y * U_WIDTH)*4;
                framebuffer[idx..idx + 4].copy_from_slice(&c)
            }
        }
    }
}

#[inline]
fn edge(a: Vector3D<f64, f64>, b: Vector3D<f64, f64>, c: Vector3D<f64, f64>) -> f64 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}