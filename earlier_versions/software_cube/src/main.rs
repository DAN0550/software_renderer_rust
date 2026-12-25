use mimalloc::MiMalloc;
#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;
use glam::{vec3, vec4, Mat4, Vec2, Vec3, Vec3Swizzles, Vec4, Vec4Swizzles};
use minifb::{Key, Window, WindowOptions};

const WIDTH: usize = 1280;
const HEIGHT: usize = 720;
const TURN_SENS: f32 = 1.0_f32.to_radians();
const VEC_F: Vec3 = vec3(0.5 * WIDTH as f32, 0.5 * HEIGHT as f32, 1.0);
const MIN_VEC: Vec3 = vec3(0.0, 0.0, 0.0);
const MAX_VEC: Vec3 = vec3(WIDTH as f32 - 1.0, HEIGHT as f32 - 1.0, 0.0);


fn main() {
    let mut camera = Camera {
        position: vec3(0.0,0.0,0.0),
        direction: vec3(0.0,0.0,1.0),
        up: vec3(0.0,1.0,0.0),
        fov_y: 45.0f32.to_radians(),
        aspect: WIDTH as f32 / HEIGHT as f32,
        z_near: 0.1f32,
        z_far: 10.0f32,
        rot_vertical: 0.0f32,
        rot_horizontal: 0.0f32,
    };

    let mut cube = Shape3D {
        vertices: vec![
            vec3(-1.0, -1.0, 1.0),  //back-bottom-left 0
            vec3( 1.0, -1.0, 1.0),  //back-bottom-right 1

            vec3( 1.0,  1.0, 1.0),  //back-top-right 2
            vec3(-1.0,  1.0, 1.0),  //back-top-left 3

            vec3(-1.0, -1.0, -1.0), //front-bottom-left 4
            vec3( 1.0, -1.0, -1.0), //front-bottom-right 5

            vec3( 1.0,  1.0, -1.0), //front-top-right 6
            vec3(-1.0,  1.0, -1.0), //front-top-left 7
        ],
        indices: {
            let r = from_u8_rgb(200, 0, 0); //red
            let g = from_u8_rgb(0,200,0); //green
            let b = from_u8_rgb(0,0,200); //blue
            let y = from_u8_rgb(200, 200, 0); //skyle-
            let c = from_u8_rgb(0,200,100); //cyan
            let m = from_u8_rgb(200,0,200); //magenta
            vec![
                (1, 0, 2, r), (0, 3, 2, r), //back
                (4, 5, 6, g), (4, 6, 7, g), //front
                (6, 2, 3, b), (7, 6, 3, b), //top
                (4, 0, 5, y), (5, 0, 1, y), //bottom
                (1, 2, 6, c), (5, 1, 6, c), //right
                (0, 7, 3, m), (0, 4, 7, m), //left
            ]
        },
        position: {
            vec3(0.1,0.1,3.0)
        },
        rotation: 0.0,
        b_sphere: vec4(0.0,0.0,0.0, 1.0),
    };
    cube.gen_b_sphere();

    let mut buffer: Vec<u32> = vec![0; WIDTH * HEIGHT];
    let mut z_buffer: Vec<f32> = vec![f32::INFINITY; WIDTH * HEIGHT];
    let mut proj_mat = camera.proj_mat();
    let mut view_mat = camera.view_mat();
    let mut frustum = camera.frustum();


    let mut window = Window::new(
        "English or Spanish?",
        WIDTH,
        HEIGHT,
        WindowOptions::default(),
    )
        .unwrap_or_else(|e| {
            panic!("{}", e);
        });

    window.set_target_fps(60);

    while window.is_open() && !window.is_key_down(Key::Escape) {

        if !window.get_keys().is_empty() {
            let mut move_x = 0.0f32;
            let mut move_y = 0.0f32;
            let mut move_z = 0.0f32;
            let mut cam_rotated = false;
            window.get_keys().iter().for_each(|key|
                match key {
                    Key::W => move_z+=0.1,
                    Key::A => move_x+=0.1,
                    Key::S => move_z-=0.1,
                    Key::D => move_x-=0.1,
                    Key::Q => move_y-=0.1,
                    Key::E => move_y+=0.1,
                    Key::I => { camera.rot_vertical-=TURN_SENS; cam_rotated = true },
                    Key::K => { camera.rot_vertical+=TURN_SENS; cam_rotated = true },
                    Key::J => { camera.rot_horizontal-=TURN_SENS; cam_rotated = true },
                    Key::L => { camera.rot_horizontal+=TURN_SENS; cam_rotated = true },
                    Key::Y => cube.rotation+=0.2,
                    Key::T => cube.rotation-=0.2,
                    _ => (),
                }
            );
            if cam_rotated { camera.rotate(); }
            let cam_moved = move_x != 0.0 || move_y != 0.0 || move_z != 0.0;
            if cam_moved {
                camera.position +=
                    move_x * camera.direction.cross(camera.up).normalize()
                        + move_z * camera.direction.with_y(0.0).normalize()
                        + move_y * camera.up;
            }
            if cam_rotated || cam_moved {
                view_mat = camera.view_mat();
                frustum = camera.frustum();
            }
        }


        buffer.fill(0);
        z_buffer.fill(f32::INFINITY);

        let mv = view_mat
            * Mat4::from_translation(cube.position)
            * Mat4::from_rotation_y(cube.rotation);
        let b_sphere_view = mv.transform_point3(cube.b_sphere.xyz());
        let b_sphere_radius = cube.b_sphere.w;
        for &(p, n) in frustum.iter() {
            if (b_sphere_view - p).dot(n) >= -b_sphere_radius {
                cube.draw_fill(&mut buffer, &mut z_buffer, view_mat, proj_mat);
            }
        }
        window
            .update_with_buffer(&buffer, WIDTH, HEIGHT)
            .unwrap();
    }
}



struct Camera {
    //Angles are radians!!
    position: Vec3,
    direction: Vec3,
    up: Vec3,
    fov_y: f32,
    aspect: f32,
    z_near: f32,
    z_far: f32,
    rot_vertical: f32,
    rot_horizontal: f32,
}
impl Camera {
    fn proj_mat(&self) -> Mat4 {
        Mat4::perspective_lh(self.fov_y, self.aspect, self.z_near, self.z_far)
    }
    fn view_mat(&self) -> Mat4 {
        Mat4::look_to_lh(self.position, self.direction, self.up)
    }
    fn rotate(&mut self) {
        let c_v = self.rot_vertical.cos();
        self.direction = vec3(self.rot_horizontal.sin() * c_v, self.rot_vertical.sin(), self.rot_horizontal.cos() * c_v);
    }
    fn frustum(&mut self) -> [(Vec3, Vec3); 6] {
        let cam_right = self.direction.cross(self.up).normalize();
        let half_v_plane = self.z_near * (self.fov_y * 0.5).tan();
        let half_h_plane = half_v_plane * self.aspect;
        let front_far = self.z_far * self.direction;
        [
            (self.position + self.z_near * self.direction, self.direction),
            (self.position + front_far, -self.direction),
            (self.position, (front_far - cam_right * half_h_plane).cross(self.up)),
            (self.position, self.up.cross(front_far + cam_right * half_h_plane)),
            (cam_right, cam_right.cross(front_far - self.up * half_v_plane)),
            (self.position, (front_far + self.up * half_v_plane).cross(cam_right)),
        ]

    }
}
struct Shape3D {
    vertices: Vec<Vec3>,
    indices: Vec<(usize,usize,usize,u32)>,
    position: Vec3,
    rotation: f32,
    b_sphere: Vec4,
}

impl Shape3D {
    fn gen_b_sphere(&mut self) {
        let mut center = Vec3::ZERO;
        for v in &self.vertices { center += *v; }
        center /= self.vertices.len() as f32;

        let mut radius = 0.0f32;
        for v in &self.vertices {
            radius = radius.max((*v).distance(center));
        }

        self.b_sphere = center.extend(radius);
    }

    fn draw_fill(&self, buffer: &mut [u32], z_buffer: &mut [f32], view_mat: Mat4, proj_mat: Mat4) {
        let mvp_mat =
            proj_mat
                * view_mat
                * Mat4::from_translation(self.position)
                * Mat4::from_rotation_y(self.rotation);

        let ndc_pts: Vec<Vec3> = self
            .vertices
            .iter()
            .map(|&v| mvp_mat.project_point3(v))
            .collect();

        const FRUSTUM_MIN: Vec3 = Vec3::new(-1.0, -1.0,  0.0);
        const FRUSTUM_MAX: Vec3 = Vec3::new( 1.0,  1.0,  1.0);
        for &(i0, i1, i2, color) in &self.indices {
            let n0 = ndc_pts[i0];
            let n1 = ndc_pts[i1];
            let n2 = ndc_pts[i2];

            let min_n = n0.min(n1).min(n2);
            let max_n = n0.max(n1).max(n2);

            if max_n.cmplt(FRUSTUM_MIN).any() || min_n.cmpgt(FRUSTUM_MAX).any() {
                continue;
            }

            let p0 = (n0.xy() + Vec2::ONE) * VEC_F.xy();
            let p1 = (n1.xy() + Vec2::ONE) * VEC_F.xy();
            let p2 = (n2.xy() + Vec2::ONE) * VEC_F.xy();

            if (p1 - p0).perp_dot(p2 - p0) <= 0.0 {
                continue;
            }

            fill3d(
                vec3(p0.x, p0.y, n0.z),
                vec3(p1.x, p1.y, n1.z),
                vec3(p2.x, p2.y, n2.z),
                color,
                buffer,
                z_buffer,
            );
        }
    }
}
fn fill3d(v0: Vec3, v1: Vec3, v2: Vec3, color: u32, framebuffer: &mut [u32], z_buffer: &mut [f32]) {
    //I know there is .clamp() but don't know if it will ALWAYS be inline, I'll check later
    let v_min = v0.min(v1).min(v2)
        .min(MAX_VEC).max(MIN_VEC)
        .floor().as_usizevec3();
    let v_max = v0.max(v1).max(v2)
        .min(MAX_VEC).max(MIN_VEC)
        .ceil().as_usizevec3();

    let mut inv_area2 = edge(v0,v1,v2);

    if inv_area2 == 0.0 {return;} else { inv_area2=1.0/inv_area2 }
    let (x0, x1) = (v_min.x, v_max.x);
    for y in v_min.y..=v_max.y {
        for x in x0..=x1 {
            let p: Vec3 = vec3(x as f32 + 0.5, y as f32 + 0.5,0.0);

            let u = edge(v1,v2,p)*inv_area2;
            let v = edge(v2, v0, p)*inv_area2;
            let w = edge(v0,v1,p)*inv_area2;

            if 0.0 <= u && 0.0 <= v && 0.0 <= w {
                let v_z = u*v0.z + v*v1.z + w*v2.z;
                let coord = x + WIDTH * y;
                if z_buffer[coord] > v_z {
                    z_buffer[coord] = v_z;
                    framebuffer[coord] = color;
                }
            }
        }
    }
}


#[inline(always)]
fn edge(a: Vec3, b: Vec3, c: Vec3) -> f32 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

fn from_u8_rgb(r: u8, g: u8, b: u8) -> u32 {
    let (r, g, b) = (r as u32, g as u32, b as u32);
    (r << 16) | (g << 8) | b
}