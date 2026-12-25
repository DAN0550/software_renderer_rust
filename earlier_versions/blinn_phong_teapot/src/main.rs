extern crate core;

mod object;
mod render_parallel;
mod clip;
mod pipeline;

use std::f32::consts::PI;
use crate::object::{Camera, LightSource, Material, load_obj, Vertex, Object3D};
use crate::render_parallel::render_objects_parallel;
use crate::object::LightType::*;

use glam::{FloatExt, Vec3, Vec4Swizzles};
use minifb::{Key, Window, WindowOptions};
use rayon::prelude::*;
use std::time::Instant;


const WIDTH: usize = 1920;
const HEIGHT: usize = 1080;

const TILES_H: usize = 270;
const TILE_COUNT: usize = HEIGHT/TILES_H;
const BAND_SIZE: usize = WIDTH * TILES_H;
const FPS: usize = 60;
const TURN_SENS: f32 = 3.0 / FPS as f32;

const POT_PATH: &str = "teapot.obj";


const FR: usize = 600;
fn main() {

    // let mut tim = 0.0;
    // let mut c = 0;





    let mut window = Window::new(
        "| MOVE: WASD | UP: E | DOWN: Q | ROTATE: IJKL |",
        WIDTH,
        HEIGHT,
        WindowOptions::default(),
    )
        .unwrap_or_else(|e| {
            panic!("{}", e);
        });

    let mut frame_buffer: Vec<u32> = vec![0; WIDTH * HEIGHT];
    let mut z_buffer: Vec<f32> = vec![f32::INFINITY; WIDTH * HEIGHT];

    let materials = vec![
        // Gold (warm metal)
        Material {
            color: glam::vec3(1.0, 0.843, 0.0),  // gold yellow
            shine: 50.0,                   // very tight specular
            diffuse: 0.7,                  // fairly reflective
            specular: 1.0,                 // strong specular highlight
        },
        // Jade (green gemstone)
        Material {
            color: glam::vec3(0.0, 0.7, 0.0),    // rich green
            shine: 10.0,                   // broader highlight
            diffuse: 0.8,                  // more diffuse glassy look
            specular: 0.2,                 // subtle specular
        },
        // Ruby (red gemstone)
        Material {
            color: glam::vec3(0.6, 0.0, 0.0),    // deep red
            shine: 30.0,                   // fairly tight
            diffuse: 0.5,                  // balanced
            specular: 0.8,                 // pronounced sparkle
        },
        // Sapphire (blue gemstone)
        Material {
            color: glam::vec3(0.0, 0.2, 0.8),    // vivid blue
            shine: 80.0,                   // very crisp
            diffuse: 0.4,                  // darker base
            specular: 0.9,                 // strong specular
        },
        // Obsidian (dark volcanic glass)
        Material {
            color: glam::vec3(0.053, 0.05, 0.066),// near-black purple‐gray
            shine: 10.0,                   // soft highlight
            diffuse: 0.6,                  // moderate
            specular: 0.3,                 // low specular
        },
        // White Plastic (matte)
        Material {
            color: glam::vec3(0.9, 0.9, 0.9),    // bright white
            shine: 5.0,                    // very broad
            diffuse: 0.9,                  // almost all diffuse
            specular: 0.1,                 // tiny specular
        },
        Material {
            color: glam::vec3(0.7, 0.7, 0.7),
            shine: 50.0,
            diffuse: 1.0,
            specular: 0.6
        }
    ];


    
    
    let t_vertices = vec![
        glam::vec3(-0.5, -0.5, -0.5),
        glam::vec3(-0.5, 0.5, -0.5),
        glam::vec3(0.5, 0.5, -0.5),
        glam::vec3(0.5, -0.5, -0.5),
        glam::vec3(-0.5, -0.5, 0.5),
        glam::vec3(-0.5, 0.5, 0.5),
        glam::vec3(0.5, 0.5, 0.5),
        glam::vec3(0.5, -0.5, 0.5),
    ];
    
    let indices = vec![
        // front
        0, 1, 2, 0,    0, 2, 3, 0,
        // back
        7, 6, 4, 1,    6, 5, 4, 1,
        // right
        6, 7, 3, 2,    2, 6, 3, 2,
        // left
        5, 1, 0, 3,    4, 5, 0, 3,
        // bottom
        2, 1, 5, 4,    6, 2, 5, 4,
        // top
        3, 4, 0, 5,    7, 4, 3, 5,
    ];
    
    let t_normals = vec![
        glam::Vec3::Z,
        glam::Vec3::NEG_Z,
        glam::Vec3::NEG_X,
        glam::Vec3::X,
        glam::Vec3::Y,
        glam::Vec3::NEG_Y,
    ];
    
    let mut normals = [glam::Vec3::ZERO; 8];
    let mut t_i = 0;
    for i in indices.chunks_exact(8) {
            normals[i[0]] += t_normals[t_i] / 6.0;
            normals[i[1]] += t_normals[t_i] / 6.0;
            normals[i[2]] += t_normals[t_i] / 6.0;
            normals[i[4]] += t_normals[t_i] / 6.0;
            normals[i[5]] += t_normals[t_i] / 6.0;
            normals[i[6]] += t_normals[t_i] / 6.0;
        t_i += 1;
    }
    let mut vertices: Vec<Vertex> = Vec::new();
    for (i, v) in t_vertices.iter().enumerate() {
        vertices.push(
            Vertex {
                pos: v.extend(1.0),
                norm: normals[i],
            }
        )
    }
    
    let mut cube = Object3D {
        vertices: vertices.clone(),
        indices: indices.clone(),
        materials: materials.clone(),
        position: glam::Vec3::ZERO,
        rotation: glam::Quat::IDENTITY,
        scale: glam::Vec3::ONE,
    };
    let lights = vec![
        LightSource {
            light_type: Ambient,
            light_vec: glam::Vec3::ZERO,
            intensity: 0.2,
        },
        LightSource {
            light_type: Directional,
            light_vec: glam::Vec3::Z,
            intensity: 0.8,
        },
        // LightSource {
        //     light_type: Point,
        //     light_vec: glam::vec3(1.0, 3.0, 0.0),
        //     intensity: 0.7,
        // },
    ];


    let mut camera = Camera {
        eye: glam::Vec3::new(0.0, 0.0, -3.0),
        forward: glam::Vec3::new(0.0, 0.0, 1.0),
        up: glam::Vec3::Y,
        fov_y: 90f32.to_radians(),
        aspect: WIDTH as f32 / HEIGHT as f32,
        z_near: 0.1,
        z_far: 100.0,
        rot_h: 0.0,
        rot_v: 0.0,
    };

    let mut view_mat = camera.view();
    let proj_mat = camera.projection();
    let mut vp_mat = proj_mat * view_mat;

    window.set_target_fps(FPS);
    // let objects = [cube];
    let mut pot = load_obj(
        POT_PATH,
        materials[0].clone(),
        glam::Vec3::ZERO,
        glam::Vec3::ONE,
        glam::Quat::from_rotation_x(PI),
    );
    let mut objs = vec![pot];

    while window.is_open() && !window.is_key_down(Key::Escape) {
        if !window.get_keys().is_empty() {
            let mut move_x = 0.0f32;
            let mut move_y = 0.0f32;
            let mut move_z = 0.0f32;
            let mut cam_rotated = false;
            window.get_keys().iter().for_each(|key|
                match key {
                    Key::W => move_z += 0.1,
                    Key::A => move_x += 0.1,
                    Key::S => move_z -= 0.1,
                    Key::D => move_x -= 0.1,
                    Key::Q => move_y += 0.1,
                    Key::E => move_y -= 0.1,
                    Key::I => {
                        camera.rot_v -= TURN_SENS;
                        cam_rotated = true;
                    },
                    Key::K => {
                        camera.rot_v += TURN_SENS;
                        cam_rotated = true;
                    },
                    Key::J => {
                        camera.rot_h -= TURN_SENS;
                        cam_rotated = true;
                    },
                    Key::L => {
                        camera.rot_h += TURN_SENS;
                        cam_rotated = true;
                    },
                    _ => (),
                }
            );
            if cam_rotated { camera.rotate(); }
            let cam_moved = move_x != 0.0 || move_y != 0.0 || move_z != 0.0;
            if cam_moved {
                camera.eye +=
                    move_x * camera.forward.cross(camera.up).normalize()
                        + move_y * camera.up
                        + move_z * camera.forward.with_y(0.0).normalize();
            }
            if cam_rotated || cam_moved {
                view_mat = camera.view();
                vp_mat = proj_mat * view_mat;

            }
        }
        frame_buffer.fill(0);
        z_buffer.fill(f32::INFINITY);
        objs[0].rotation *= glam::Quat::from_rotation_y(0.01);


        // let start = Instant::now();
        let view_lights: Vec<LightSource> = lights.iter()
            .map(|l| {
                let mut l2 = l.clone();
                l2.light_vec = (proj_mat * view_mat).transform_vector3(l.light_vec).normalize();
                l2
            })
            .collect();
        
        render_objects_parallel(&objs, &view_lights, view_mat, proj_mat, &mut frame_buffer, &mut z_buffer);

        // tim+=start.elapsed().as_millis_f32();


//note, look into recursive with par split on buffers?



        window
            .update_with_buffer(&frame_buffer, WIDTH, HEIGHT)
            .unwrap();

        // c+=1;
        // if c == FR {
        //     break;
        // }
        }
    // println!("{}",tim/(FR as f32));

    }


//deal with already screen transformed fact later, good optimization possible here
