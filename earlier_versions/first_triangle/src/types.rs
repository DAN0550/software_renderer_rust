use euclid::{Point3D, Vector3D, Transform3D};

#[derive(Clone, Copy, Debug)]
pub struct WorldSpace;
#[derive(Clone, Copy, Debug)]
pub struct ViewSpace;
#[derive(Clone, Copy, Debug)]
pub struct ClipSpace;
#[derive(Clone, Copy, Debug)]
pub struct ScreenSpace;
pub type Scalar = f64;

pub type Point3World = Point3D<Scalar, WorldSpace>;
pub type Vector3World = Vector3D<Scalar, WorldSpace>;

pub type Point3View = Point3D<Scalar, ViewSpace>;
pub type Vector3View = Vector3D<Scalar, ViewSpace>;

pub type Point3Clip = Point3D<Scalar, ClipSpace>;
pub type Vector3Clip = Vector3D<Scalar, ClipSpace>;

pub type Point2Screen = Point3D<Scalar, ScreenSpace>;

pub type TransformWorldToWorld = Transform3D<Scalar, WorldSpace, WorldSpace>;

pub type TransformWorldToView = Transform3D<Scalar, WorldSpace, ViewSpace>;
pub type TransformViewToClip = Transform3D<Scalar, ViewSpace, ClipSpace>;
pub type TransformClipToScreen = Transform3D<Scalar, ClipSpace, ScreenSpace>;