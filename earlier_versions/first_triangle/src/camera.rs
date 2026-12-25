use std::ops::Index;
use env_logger::Target;
use  crate::types::*;
use euclid::Transform3D;


pub struct Camera {
    pub eye: Point3World,
    pub target: Point3World,
    pub up: Vector3World,
    pub fov_y: Scalar,
    pub aspect: Scalar,
    pub z_near: Scalar,
    pub z_far: Scalar,
}

impl Camera {
    // pub fn view_transform(&self) -> TransformWorldToView {
    //     TransformWorldToView::look_at(self.eye, self.target, self.up)
    // }
    pub fn proj_transform(&self) -> Transform3D<Scalar, ViewSpace, ClipSpace> {
        perspective_mat(self.fov_y, self.aspect, self.z_near, self.z_far)
    }
}

pub fn perspective_mat<T: Copy + Into<f64> + From<Scalar>>(
    fov_y: T, aspect: T, z_near: T, z_far: T) -> Transform3D<Scalar, ViewSpace, ClipSpace> {
    let fov_y: f64 = fov_y.into();
    let aspect: f64 = aspect.into();
    let z_near: f64 = z_near.into();
    let z_far: f64 = z_far.into();

    let f = 1.0 / (fov_y / 2.0).tan();
    let a = (z_near + z_far) / (z_near - z_far);
    let b = (2.0 * z_near * z_far) / (z_near - z_far);

    Transform3D::new(
        (f / aspect) as Scalar, 0.0, 0.0, 0.0,
        0.0, f as Scalar, 0.0, 0.0,
        0.0, 0.0, a as Scalar, -1.0,
        0.0, 0.0, b as Scalar, 0.0
    )
}