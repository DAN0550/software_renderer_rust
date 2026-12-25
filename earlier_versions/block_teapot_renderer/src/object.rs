use crate::object::JobType::Depth;
use crate::object::LightType::Ambient;
use crate::pipeline::depth_pass;
use crate::render_parallel::render_tri_in_tile;
use crate::shadow_map::{aabb_tri_light, get_tris_light, ndc_to_screen_custom};
use crate::{BAND_COUNT, BAND_HEIGHT};
use glam::{vec3a, Affine3A, Mat4, Quat, Vec2, Vec3, Vec3A, Vec4, Vec4Swizzles};
use rayon::iter::IntoParallelRefMutIterator;
use rayon::prelude::*;
use std::collections::VecDeque;

pub struct Camera {
    pub eye: Vec3A,
    pub forward: Vec3A,
    pub up: Vec3A,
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
        self.forward = Vec3A::new(
            self.rot_h.sin() * c_v,
            self.rot_v.sin(),
            self.rot_h.cos() * c_v,
        );
    }

    pub fn view(&self) -> Affine3A {
        Affine3A::look_to_lh(self.eye.to_vec3(), self.forward.to_vec3(), self.up.to_vec3())
    }

    pub fn projection(&self) -> Mat4 {
        Mat4::perspective_lh(self.fov_y, self.aspect, self.z_near, self.z_far)
    }
}
#[derive(Eq, PartialEq, Clone)]
pub enum LightType {
    Ambient,
    Point,
    Directional,
}

#[derive(Clone)]
pub struct LightSource {
    pub light_type: LightType,
    pub light_vec: Vec3A,
    pub intensity: f32,
    pub shadow_map: Vec<f32>,
    pub light_mat: Mat4,
    pub sm_width: f32,
    pub sm_height: f32,
}

impl LightSource {
    pub fn generate_shadow_map<'a>(&mut self, objects: &'a Vec<Object3D>) {
        let band_size: usize = BAND_HEIGHT * self.sm_width as usize;
        self.light_mat = match &self.light_type {
            LightType::Directional => {
                Mat4::orthographic_lh(-100.0, 100.0, -100.0, 100.0, 0.1, 200.0)
                    * Mat4::look_to_lh((-self.light_vec * 100.0).to_vec3(), self.light_vec.to_vec3(), Vec3::Y)
            }
            _ => Mat4::IDENTITY,
        };
        self.shadow_map = vec![f32::INFINITY; (self.sm_width * self.sm_height) as usize];

        let mut buffer_bands: Vec<BufferBand> = Vec::new();
        self.shadow_map.chunks_exact_mut(band_size).for_each(|zb| {
            buffer_bands.push(BufferBand {
                frame_buf: Default::default(),
                z_buf: zb,
                job_queue: Default::default(),
            })
        });
        for buf in &mut buffer_bands {
            buf.job_queue.clear();
            buf.clear_buffers();
        }
        let mut tris: Vec<[Vec4; 3]> = Vec::new();

        for obj in objects {
            tris.extend(get_tris_light(obj, self.light_mat));
        }

        let jobs: Vec<(usize, (usize, usize, usize, usize), Vec<usize>)> = tris
            .par_iter_mut()
            .enumerate()
            .map(|(i, tri)| {
                tri[0] = ndc_to_screen_custom(tri[0], self.sm_width, self.sm_height);
                tri[1] = ndc_to_screen_custom(tri[1], self.sm_width, self.sm_height);
                tri[2] = ndc_to_screen_custom(tri[2], self.sm_width, self.sm_height);

                let [x0, y0, x1, y1] = aabb_tri_light(tri);
                let (b_min, b_max) = (
                    (y0 / BAND_HEIGHT).min(BAND_COUNT - 1),
                    (y1 / BAND_HEIGHT).min(BAND_COUNT - 1),
                );
                (i, (x0, y0, x1, y1), (b_min..=b_max).collect())
            })
            .collect();

        for (i, (x0, y0, x1, y1), tiles) in &jobs {
            for &tile in tiles {
                let t = tile * BAND_HEIGHT;
                let tri = tris[*i];
                let aabb = [*x0, *y0.max(&t), *x1, *(y1.min(&(t + BAND_HEIGHT - 1)))];
                buffer_bands[tile].job_queue.push_back(RenderJob {
                    job_type: Depth([tri[0], tri[1], tri[2]], aabb, self.sm_width as usize, band_size),
                });
            }
        }
        buffer_bands.par_iter_mut().for_each(move |band| {
            band.process_jobs(None, None);
        });
    }
}

#[derive(Clone)]
#[derive(Debug)]
pub struct Material {
    pub color: Vec3A,
    pub shine: f32,
    pub diffuse: f32,
    pub specular: f32,
}

#[derive(Copy, Clone)]
pub struct Vertex {
    pub pos: Vec3A,
    pub norm: Vec3A,
}

#[derive(Copy, Clone)]
#[derive(Debug)]
pub struct VertexProc {
    pub pos: Vec4,
    pub view: Vec3A,
    pub norm: Vec3A,
    pub world: Vec4
}
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub materials: Vec<Material>,
    pub indices: Vec<usize>,
}

#[derive(Clone)]
pub struct Object3D<'a> {
    pub mesh: &'a Mesh,

    pub position: Vec3A,
    pub rotation: Quat,
    pub scale: Vec3A,

    pub model_mat: Affine3A,
    pub b_sphere: (Vec3A, f32),

    pub updated: bool,
}

impl Object3D<'_> {
    pub fn model_matrix(&mut self) {
        self.model_mat =
            Affine3A::from_scale_rotation_translation(self.scale.into(), self.rotation, self.position.into());
    }

    pub fn b_sphere(&mut self) {
        // Translation -> Center update
        // Scale -> Center and Radius update
        let mut center = Vec3A::ZERO;
        for vertex in &self.mesh.vertices {
            center += vertex.pos;
        }
        center /= self.mesh.vertices.len() as f32;
        let mut radius = 0.0f32;
        center = self.model_mat.transform_vector3a(center);
        for vertex in &self.mesh.vertices {
            radius = radius.max(center.distance(self.model_mat.transform_point3a(vertex.pos)));
        }
        self.b_sphere = (center, radius);
    }
}

#[derive(Debug)]
pub struct Triangle<'a> {
    pub v0: VertexProc,
    pub v1: VertexProc,
    pub v2: VertexProc,
    pub aabb: [usize; 4],
    pub inv_area: f32,
    pub material: &'a Material,
    pub light_space: Vec<[Vec4; 3]>
}

impl Triangle<'_> {
    pub fn aabb_tri(&mut self) {
        let [sv0, sv1, sv2] = [self.v0.pos.xy(), self.v1.pos.xy(), self.v2.pos.xy()];
        let aabb_min = sv0.min(sv1).min(sv2).as_usizevec2();
        let aabb_max = sv0.max(sv1).max(sv2).as_usizevec2();

        self.aabb = [aabb_min.x, aabb_min.y, aabb_max.x, aabb_max.y];
    }
    pub fn compute_area(&self) -> Option<f32> {
        let a = self.v0.pos.xy();
        let inv_area = (self.v1.pos.xy() - a).perp_dot(self.v2.pos.xy() - a);
        if inv_area >= 0.0 {
            return None;
        }
        Some(1.0 / inv_area)
    }
    pub fn gen_light_pts(&mut self, lights: &Vec<LightSource>) {
        self.light_space.clear();
        let (p0, p1, p2) = (self.v0.world, self.v1.world, self.v2.world);
        for light in lights {
            if light.light_type == Ambient {
                // self.light_space.push([Vec4::NAN; 3]);
                continue;
            }
            //directional only rn
            self.light_space.push([
                ndc_to_screen_custom(light.light_mat.mul_vec4(p0), light.sm_width, light.sm_height),
                ndc_to_screen_custom(light.light_mat.mul_vec4(p1), light.sm_width, light.sm_height),
                ndc_to_screen_custom(light.light_mat.mul_vec4(p2), light.sm_width, light.sm_height),
            ])
        }
    }
    pub fn tri_block(
        &self,
        lights: &[LightSource]
    ) -> TriBlock {
        let [x0, y0, x1, y1] = self.aabb;
        let width = x1 - x0+1;
        let height = y1 - y0+1;
        let mut frame_buf = vec![0u32; width * height];
        let mut z_buf = vec![f32::INFINITY; width * height];

        let [sv0, sv1, sv2] = [self.v0.pos, self.v1.pos, self.v2.pos];
        let (sv0_2, sv1_2, sv2_2) = (sv0.xy(), sv1.xy(), sv2.xy());
        let inv_area = self.inv_area;

        let [v0, v1, v2] = [self.v0.view, self.v1.view, self.v2.view];
        let [n0, n1, n2] = [self.v0.norm, self.v1.norm, self.v2.norm];

        let [w0, w1, w2] = [1.0 / sv0.w, 1.0 / sv1.w, 1.0 / sv2.w];

        let (shine, diffuse, specular, m_color) = (
            self.material.shine,
            self.material.diffuse,
            self.material.specular,
            self.material.color,
        );

        let light_depths = &self.light_space;

        for y in 0..height {
            for x in 0..width {
                let idx = y * width + x;

                let frag_coord = Vec2::new((x0+x) as f32 + 0.5, (y0 + y) as f32 + 0.5);

                let b0 = crate::render_parallel::area(frag_coord, sv1_2, sv2_2) * inv_area;
                let b1 = crate::render_parallel::area(sv0_2, frag_coord, sv2_2) * inv_area;
                let b2 = crate::render_parallel::area(sv0_2, sv1_2, frag_coord) * inv_area;

                if b0 < 0.0 || b1 < 0.0 || b2 < 0.0 {
                    continue;
                }

                let inv_w = 1.0 / (b0 * w0 + b1 * w1 + b2 * w2);

                z_buf[idx] = (b0 * sv0.z * w0 + b1 * sv1.z * w1 + b2 * sv2.z * w2) * inv_w;

                let v_p = b0 * v0 + b1 * v1 + b2 * v2;
                let normal = (b0 * n0 + b1 * n1 + b2 * n2).normalize();

                let intensity = crate::render_parallel::compute_lighting(
                    lights,
                    v_p,
                    normal,
                    shine,
                    diffuse,
                    specular,
                    light_depths,
                    b0,
                    b1,
                    b2,
                    x0,
                    y0
                );

                let color_vec = ((intensity * m_color).clamp(Vec3A::ZERO, Vec3A::ONE) * 255.0).as_uvec3();
                frame_buf[idx] = (color_vec.x << 16) | (color_vec.y << 8) | color_vec.z;

            }
        }
        TriBlock {
            color: frame_buf,
            depth: z_buf,
            sx: x0,
            sy: y0,
            width,
            height,
        }
    }

}

pub struct TriBlock {
    pub color: Vec<u32>,
    pub depth: Vec<f32>,
    pub sx: usize,
    pub sy: usize,
    pub width: usize,
    pub height: usize,
}
pub enum JobType {
    Color(usize),
    Depth([Vec4; 3], [usize; 4], usize, usize),
}

pub struct RenderJob {
    pub job_type: JobType,
}

pub struct BufferBand<'a> {
    pub frame_buf: &'a mut [u32],
    pub z_buf: &'a mut [f32],

    pub job_queue: VecDeque<RenderJob>,
}

impl<'a> BufferBand<'a> {
    pub fn process_jobs(&mut self, tris: Option<&[Triangle]>, lights: Option<&[LightSource]>) {
        while let Some(job) = self.job_queue.pop_front() {
            match job.job_type {
                JobType::Color(index) => unsafe {
                    let tri = &tris.unwrap_unchecked()[index];
                    render_tri_in_tile(tri, lights.unwrap_unchecked(), self.frame_buf, self.z_buf);
                }
                Depth(verts, aabb, width, band_size) => depth_pass(verts, aabb, self.z_buf, width, band_size),
            }
        }
    }

    pub fn clear_buffers(&mut self) {
        self.frame_buf.fill(0);
        self.z_buf.fill(f32::INFINITY);
    }
}

pub fn load_meshes(path: &str, material: Material) -> Vec<Mesh> {
    use tobj::*;
    let load_ops = LoadOptions::default();
    let obj_file = load_obj(path, &load_ops).unwrap().0;

    let mut meshes: Vec<self::Mesh> = Vec::new();
    for model in obj_file {
        let mut vertices: Vec<Vertex> = Vec::new();
        let mesh = model.mesh;
        for i in (0..mesh.positions.len()).step_by(3) {
            vertices.push(Vertex {
                pos: vec3a(
                    mesh.positions[i],
                    mesh.positions[i + 1],
                    mesh.positions[i + 2],
                ),
                norm: vec3a(mesh.normals[i], mesh.normals[i + 1], mesh.normals[i + 2]),
            });
        }
        let indices = mesh
            .indices
            .chunks_exact(3)
            .flat_map(|c| [c[0] as usize, c[1] as usize, c[2] as usize, 0])
            .collect();
        let mut mesh = self::Mesh {
            vertices,
            indices,
            materials: vec![material.clone()],
        };
        meshes.push(mesh);
    }
    meshes
}
