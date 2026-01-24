# Gaussian Splatting Demo

This is a sample Bevy project that displays a gaussian splat using the `bevy_gaussian_splatting` plugin.

## Running the project

```bash
cargo run --release
```

## Using local gaussian cloud files

To use a local `.gcloud` or `.ply` file:

1. Place your file in `assets/scenes/` (e.g., `assets/scenes/my_splat.ply`)
2. Update the asset path in `src/main.rs`:
   ```rust
   PlanarGaussian3dHandle(asset_server.load("scenes/my_splat.ply"))
   ```

## Using remote files

The current setup loads a gaussian splat from a URL:
```rust
PlanarGaussian3dHandle(asset_server.load("https://mitchell.mosure.me/go_trimmed.ply"))
```

## Creating gaussian clouds

Compatible tools:
- [gsplat](https://docs.gsplat.studio/main/) (2D/3D)
- [brush](https://github.com/ArthurBrussee/brush) (3D)
- [gaussian-splatting](https://github.com/graphdeco-inria/gaussian-splatting) (3D)
