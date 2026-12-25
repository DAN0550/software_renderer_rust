use euclid::Transform3D;
use crate::types::*;

pub struct Vertex {
    pub pos: Point3World,
    pub norm: Vector3World,
    pub color: [u8; 4],
}

pub struct ViewVertex {
    pub pos: Point3View,
    pub norm: Vector3View,
    pub color: [u8; 4],
}

pub struct ClipVertex {
    pub pos: Point3Clip,
    pub color: [u8; 4],
}

// pub fn process_vertices(
//     vertices: &[Vertex],
//     model: TransformWorldToWorld,
//     view: TransformWorldToView,
//     projected: Vector3View) -> Vec<ClipVertex> {
    // let world_to_view: Transform3D<_,_,_> = view * model;
//
// }