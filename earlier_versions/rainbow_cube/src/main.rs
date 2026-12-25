mod object;
mod render;
use crate::object::{Object3D, Vertex, Camera};
use minifb::{Key, Window, WindowOptions};
use crate::render::render_object;

const WIDTH: usize = 1280;
const HEIGHT: usize = 720;
const FPS: usize = 120;
const TURN_SENS: f32 = 3.0 / FPS as f32;
fn main() {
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

    let vertices = vec![
        // bottom (y = -0.5)
        Vertex { pos: glam::Vec4::new(-0.5, -0.5, -0.5, 1.0), color: glam::Vec3::new(1.0, 0.0, 0.0) },
        Vertex { pos: glam::Vec4::new( 0.5, -0.5, -0.5, 1.0), color: glam::Vec3::new(0.0, 1.0, 0.0) },
        Vertex { pos: glam::Vec4::new( 0.5, -0.5,  0.5, 1.0), color: glam::Vec3::new(0.0, 0.0, 1.0) },
        Vertex { pos: glam::Vec4::new(-0.5, -0.5,  0.5, 1.0), color: glam::Vec3::new(1.0, 1.0, 0.0) },
        // top (y = +0.5)
        Vertex { pos: glam::Vec4::new(-0.5,  0.5, -0.5, 1.0), color: glam::Vec3::new(1.0, 0.0, 1.0) },
        Vertex { pos: glam::Vec4::new( 0.5,  0.5, -0.5, 1.0), color: glam::Vec3::new(0.0, 1.0, 1.0) },
        Vertex { pos: glam::Vec4::new( 0.5,  0.5,  0.5, 1.0), color: glam::Vec3::new(1.0, 1.0, 1.0) },
        Vertex { pos: glam::Vec4::new(-0.5,  0.5,  0.5, 1.0), color: glam::Vec3::new(0.0, 0.0, 0.0) },
    ];
    let indices = vec![
        // bottom face
        0, 1, 2,  2, 3, 0,
        // top face
        4, 6, 5,  6, 4, 7,
        // back face
        0, 4, 5,  5, 1, 0,
        // front face
        3, 2, 6,  6, 7, 3,
        // left face
        0, 3, 7,  7, 4, 0,
        // right face
        1, 5, 6,  6, 2, 1,
    ];

    let mut cube = Object3D {
        vertices,
        indices,
        position: glam::Vec3::ZERO,
        rotation: glam::Quat::IDENTITY,
        scale: glam::Vec3::ONE,
    };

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
                    Key::I => { camera.rot_v -= TURN_SENS; cam_rotated = true; },
                    Key::K => { camera.rot_v += TURN_SENS; cam_rotated = true; },
                    Key::J => { camera.rot_h -= TURN_SENS; cam_rotated = true; },
                    Key::L => { camera.rot_h += TURN_SENS; cam_rotated = true; },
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

        cube.rotation *= glam::Quat::from_rotation_y(0.01);


        render_object(
            &cube,
            vp_mat,
            &mut frame_buffer,
            &mut z_buffer,
        );
        window
            .update_with_buffer(&frame_buffer, WIDTH, HEIGHT)
            .unwrap();
        }

}