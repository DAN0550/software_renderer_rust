# History

Dates are estimates, based on the files and my memory.

What each version added, oldest first. Versions marked "not included" are not in this repo.

## 2025

- **April: `first_triangle`.** One 2D triangle, filled pixel by pixel, using barycentric coordinates to check which pixels are inside it.

- **May: `software_cube`.** A 3D cube and a camera you can move around. Barycentric coordinates used to interpolate depth across triangles. The pixel closest to the camera is shown using depth tests. Back-face culling skips sides facing away, and triangles completely outside the view are skipped.

  *Note from future me: this has several bugs. A big one is the frustum culling, which is horribly broken. It draws the cube once for every frustum plane it passes, so up to 6 times per frame. It also mixes world space frustum planes with view space bounding spheres. Fixed in rainbow_cube by using clip space.*

- **June: `rainbow_cube`.** Colors blended across each side with perspective-correct barycentric interpolation, and triangles cut off properly at the edges of the view with Sutherland-Hodgman clipping. Frustum culling skips whole objects outside the view, using bounding spheres.

- **1 July: `rainbow_cube_parallel`.** The screen is split into bands of rows, which are drawn on several threads.

- **July: `blinn_phong_teapot`.** Loads the beloved Utah teapot from an obj file. Ambient and directional lighting with Blinn-Phong highlights, calculated per pixel using interpolated normals.

- **July (not included).** Two tries at shadows using shadow volumes and a stencil buffer. One never compiled and the other showed a black window.

- **August (not included).** The first shadows that worked, using shadow mapping: the scene is drawn from the light's point of view first, to find what the light can reach. Also used a depth pre-pass. The shadows were glitchy.

- **16 August (not included).** Clean shadows on two teapots.

- **17 August: `block_teapot_renderer`.** A different way of splitting up the work: each triangle is drawn into its own small image, then merged into the screen with a depth test. It left black lines across the picture, which are now fixed.

- **October: `avx512_triangle_test`.** An attempt at SIMD. Never finished.

- **October (not included).** A fresh start with all the model data in shared flat lists to suit SIMD. It crashed at startup, because it expected texture coordinates and my teapot file has none.

- **November (not included).** An AVX2 version of the shadow renderer. It drew broken white blocks, because of mistakes in the pixel order, the depth check and the shadow lookup.

- **December: `avx2_teapot_renderer`.** Another AVX2 attempt. Black window.

## 2026

- **January: `shadow_teapot_renderer`.** The main version. A tidier version of the one from 16 August with smaller bands.
