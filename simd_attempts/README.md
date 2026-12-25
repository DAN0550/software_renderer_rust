# SIMD attempts

SIMD instructions work on several pixels at once, so they should make drawing triangles faster.

I vividly remember spending hours reading through the Intel intrinsics guide and trying to find an optimal sequence of SIMD instructions for my barycentric test/interpolate/draw loop. I also remember being confused that my first attempt didn't work, because I didn't know that most laptops don't support AVX512.

I'm certain I had a working instance without any missed pixels and a big performance gain, I just can't find it.

Here are two of those past attempts. Neither of these work. I'd rather not read through this mess, so I had Claude check them instead. This is what it said:

| Folder | What happens | Why |
|---|---|---|
| `avx512_triangle_test` | Prints four numbers and draws nothing | The drawing calls in `main` are commented out. The code also seems to put each group of 16 pixels in reverse order. It needs a CPU with AVX-512 |
| `avx2_teapot_renderer` | Opens a black window | Mainly because it ignores where each triangle starts. It also puts rows in the wrong place, skips leftover pixels and has no lighting |

`avx512_triangle_test` builds on stable Rust. `avx2_teapot_renderer` needs nightly Rust and a CPU with AVX2:

```bash
cargo +nightly run --release
```

Two more attempts are not included, but are described in [HISTORY.md](../HISTORY.md).
