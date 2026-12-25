extern crate core;

mod clip;
mod object;
mod pipeline;
mod render_parallel;
mod shadow_map;

use crate::clip::{F_HEIGHT, F_WIDTH};
use crate::object::LightType::*;
use crate::object::{
    load_meshes, Camera, LightSource, Material, Object3D,
};
use crate::render_parallel::render_objects_parallel;
use glam::{Quat, Vec3A};
use minifb::{Key, Window, WindowOptions};
use std::f32::consts::PI;
use std::time::Instant;
const WIDTH: usize = 1920;
const HEIGHT: usize = 1080;
// const WIDTH: usize = 720;
// const HEIGHT: usize = 720;

const BAND_HEIGHT: usize = 10;
const BAND_COUNT: usize = HEIGHT / BAND_HEIGHT;
const BAND_SIZE: usize = WIDTH * BAND_HEIGHT;
const FPS: usize = 60;

const TURN_SENS: f32 = 3.0 / FPS as f32;
const POT_PATH: &str = "teapot.obj";

const FR: usize = 1200;

fn main() {
    // rayon::ThreadPoolBuilder::new().num_threads(1).build_global().unwrap();

    let mut avg0 = 0.0;
    let mut avg1 = 0.0;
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

    let pot_mesh = load_meshes(
        POT_PATH,
        Material {
            color: glam::vec3a(1.0, 0.843, 0.0), // gold yellow
            shine: 50.0,                        // very tight specular
            diffuse: 0.7,                       // fairly reflective
            specular: 1.0,                      // strong specular highlight
        },
    )
    .pop()
    .unwrap();

    let pot = Object3D {
        mesh: &pot_mesh,
        position: Default::default(),
        scale: Vec3A::splat(1.0),
        rotation: Quat::from_rotation_x(PI),

        model_mat: glam::Affine3A::IDENTITY,
        b_sphere: (Default::default(), 0.0),
        updated: false,
    };

    let mut poto = pot.clone();
    poto.position = glam::vec3a(0.0, 0.0, 20.0);
    poto.scale = Vec3A::splat(4.0);
    let mut objs: Vec<Object3D> = vec![pot, poto];

    let lights = vec![
        LightSource {
            light_type: Directional,
            light_vec: glam::vec3a(0.0, 0.0, 1.0),
            intensity: 0.8,
            shadow_map: vec![],
            light_mat: Default::default(),
            sm_width: F_WIDTH,
            sm_height: F_HEIGHT,
        },
        LightSource {
            light_type: Ambient,
            light_vec: Vec3A::ZERO,
            intensity: 0.2,
            shadow_map: vec![],
            light_mat: Default::default(),
            sm_width: F_WIDTH,
            sm_height: F_HEIGHT,
        },
    ];

    let mut camera = Camera {
        eye: Vec3A::new(-5.0, 0.0, -3.0),
        forward: Vec3A::new(0.0, 0.0, 1.0),
        up: Vec3A::Y,
        fov_y: 90f32.to_radians(),
        aspect: WIDTH as f32 / HEIGHT as f32,
        z_near: 0.1,
        z_far: 500.0,
        rot_h: std::f32::consts::FRAC_PI_4,
        rot_v: 0.0,
    };
    camera.rotate();
    let mut view_mat = camera.view();
    let proj_mat = camera.projection();

    let mut view_lights: Vec<LightSource> = Vec::with_capacity(lights.len());
    v_lights(&mut view_lights, &lights, view_mat, &objs);

    let mut rot_pot = true;

    while window.is_open() && !window.is_key_down(Key::Escape) {
    // for _ in 0..FR {
        if !window.get_keys().is_empty() {
            let mut move_x = 0.0f32;
            let mut move_y = 0.0f32;
            let mut move_z = 0.0f32;
            let mut cam_rotated = false;
            window.get_keys().iter().for_each(|key| match key {
                Key::W => move_z += 0.1,
                Key::A => move_x += 0.1,
                Key::S => move_z -= 0.1,
                Key::D => move_x -= 0.1,
                Key::Q => move_y += 0.1,
                Key::E => move_y -= 0.1,
                Key::I => {
                    camera.rot_v -= TURN_SENS;
                    cam_rotated = true;
                }
                Key::K => {
                    camera.rot_v += TURN_SENS;
                    cam_rotated = true;
                }
                Key::J => {
                    camera.rot_h -= TURN_SENS;
                    cam_rotated = true;
                }
                Key::L => {
                    camera.rot_h += TURN_SENS;
                    cam_rotated = true;
                }
                Key::G => {
                    rot_pot = !rot_pot;
                }
                _ => (),
            });
            if cam_rotated {
                camera.rotate();
            }
            let cam_moved = move_x != 0.0 || move_y != 0.0 || move_z != 0.0;
            if cam_moved {
                camera.eye += move_x * camera.forward.cross(camera.up).normalize()
                    + move_y * camera.up
                    + move_z * camera.forward.with_y(0.0).normalize();
            }
            if cam_rotated || cam_moved {
                view_mat = camera.view();
                v_lights(&mut view_lights, &lights, view_mat, &objs);
            }
        }
        if rot_pot {
            objs[0].rotation *= Quat::from_rotation_y(0.01);
            objs[0].updated = false;
        }
        for obj in &mut objs {
            if obj.updated {
                continue;
            }
            obj.model_matrix();
            obj.b_sphere();
            obj.updated = true;
        }
        let tim = Instant::now();
        // let mut buffer_bands: Vec<BufferBand> = Vec::new();
        v_lights(&mut view_lights, &lights, view_mat, &objs);
        // avg1 += tim.elapsed().as_millis_f32();
        // let tim = Instant::now();
        // frame_buffer
        //     .chunks_exact_mut(BAND_SIZE)
        //     .zip(z_buffer.chunks_exact_mut(BAND_SIZE))
        //     .for_each(|(fb, zb)| {
        //         buffer_bands.push(BufferBand {
        //             frame_buf: fb,
        //             z_buf: zb,
        //             job_queue: Default::default(),
        //         })
        //     });
        // for buf in &mut buffer_bands {
        //     buf.job_queue.clear();
        //     buf.clear_buffers();
        // }
        frame_buffer = vec![0; WIDTH * HEIGHT];
        z_buffer = vec![f32::INFINITY; WIDTH * HEIGHT];
        render_objects_parallel(&objs, &view_lights, view_mat, proj_mat, &mut frame_buffer, &mut z_buffer);

        window
            .update_with_buffer(&frame_buffer, WIDTH, HEIGHT)
            .unwrap();

        avg0 += tim.elapsed().as_secs_f32() * 1000.0;
    }
    // println!("Avg: {}", avg0 /FR as f32);
    // println!("Avg: {}", avg1 /FR as f32);
}

fn v_lights(
    view_lights: &mut Vec<LightSource>,
    lights: &Vec<LightSource>,
    view_mat: glam::Affine3A,
    objs: &Vec<Object3D>,
) {
    view_lights.clear();
    for l in lights {
        let mut light = l.clone();
        light.generate_shadow_map(objs);
        light.light_vec = view_mat.transform_vector3a(light.light_vec).normalize();
        view_lights.push(light);
    }
}
