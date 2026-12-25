use std::os::unix::raw::off_t;
use glam::{Quat, Vec3, Vec4Swizzles};

pub struct Camera {
    pub eye: glam::Vec3,
    pub forward: glam::Vec3,
    pub up: glam::Vec3,
    pub fov_y: f32,
    pub aspect: f32,
    pub z_near: f32,
    pub z_far: f32,

    pub rot_h: f32,
    pub rot_v: f32,
}

impl Camera {
    pub fn rotate(&mut self) {
        let c_v = self.rot_v.cos();
        self.forward = glam::Vec3::new(self.rot_h.sin() * c_v, self.rot_v.sin(), self.rot_h.cos() * c_v );
    }

    pub fn view(&self) -> glam::Mat4 {
        glam::Mat4::look_to_lh(self.eye, self.forward, self.up)
    }

    pub fn projection(&self) -> glam::Mat4 {
        glam::Mat4::perspective_lh(self.fov_y, self.aspect, self.z_near, self.z_far)
    }
}
#[derive(Eq, PartialEq, Clone)]
pub enum LightType {
    Ambient,
    Point,
    Directional
}

#[derive(Clone)]
pub struct LightSource {
    pub light_type: LightType,
    pub light_vec: glam::Vec3,
    pub intensity: f32
}

#[derive(Clone)]
pub struct Material {
    pub color: glam::Vec3,
    pub shine: f32,
    pub diffuse: f32,
    pub specular: f32,
}

#[derive(Copy, Clone)]
pub struct Vertex {
    pub pos: glam::Vec4,
    pub norm: glam::Vec3,
}

#[derive(Copy, Clone)]
pub struct VertexProc {
    pub pos: glam::Vec4,
    pub view: glam::Vec3,
    pub norm: glam::Vec3,
}

#[derive(Clone)]
pub struct Object3D {
    pub vertices: Vec<Vertex>,
    pub materials: Vec<Material>,
    pub indices: Vec<usize>, //v0, v1, v2, material

    pub position: glam::Vec3,
    pub rotation: glam::Quat,
    pub scale: glam::Vec3,
}

impl Object3D {
    pub fn model_matrix(&self) -> glam::Mat4 {
        glam::Mat4::from_scale_rotation_translation(self.scale, self.rotation, self.position)
    }
    //types to add: sphere, aabb, obb?
    pub fn bounding_sphere(&self) -> (glam::Vec3, f32) {
        let mut center = glam::Vec3::ZERO;
        for vertex in &self.vertices {
            center += vertex.pos.xyz();
        }
        center /= self.vertices.len() as f32;
        let mut radius = 0.0f32;
        for vertex in &self.vertices {
            radius = radius.max(center.distance(vertex.pos.xyz()));
        }
        (center, radius)
    }
}

pub fn load_obj(path: &str, material: Material, position: Vec3, scale: Vec3, rotation: Quat) -> Object3D {
    use std::fs::File;
    use std::io::BufReader;
    use tobj::*;
    let load_ops = LoadOptions::default();
    let obj_file = load_obj(path, &load_ops).unwrap().0;

        


    let mut objs: Vec<Object3D> = Vec::new();
    for model in obj_file {
        let mut verts: Vec<Vertex> = Vec::new();
        let mesh = model.mesh;
        for i in (0..mesh.positions.len()).step_by(3) {
            verts.push(
                Vertex{
                    pos: glam::vec4(mesh.positions[i], mesh.positions[i+1], mesh.positions[i+2], 1.0),
                    norm: glam::vec3(mesh.normals[i], mesh.normals[i+1], mesh.normals[i+2]),
                }
            );
        }
        let inds = mesh.indices.chunks_exact(3).flat_map(|c| [c[0] as usize, c[1] as usize, c[2] as usize, 0]).collect();
        objs.push(Object3D {
            vertices: verts,
            indices: inds,
            materials: vec![material.clone()],

            position,
            scale,
            rotation
        });
    };
    objs[0].clone()


    
}