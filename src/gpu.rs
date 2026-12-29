//! The ray march on the graphics card (`march.wgsl`), through wgpu: Vulkan,
//! Metal or Direct3D 12. It draws offscreen and hands back the same colours
//! and depths as the processor's pass, so everything after it (rings,
//! gliders, characters) is shared. The offscreen drawing and reading back
//! follow 130R's renderer.
//!
//! Without a graphics card, with `--cpu`, built without the `gpu` feature,
//! or if the card fails in flight, the processor draws.

use crate::camera::Camera;
use crate::render::{Rgb, Scene};
use crate::terrain::Terrain;

#[cfg(not(feature = "gpu"))]
pub struct Gpu;

#[cfg(not(feature = "gpu"))]
impl Gpu {
    pub fn new(_: &Terrain) -> Result<Gpu, String> {
        Err("built without the gpu feature".into())
    }
    pub fn name(&self) -> &str {
        ""
    }
    pub fn pass(&mut self, _: &Scene, _: &Camera, _: (usize, usize), _: u32, _: u32) -> Result<(Vec<Rgb>, Vec<f32>), String> {
        Err("no gpu".into())
    }
}

#[cfg(feature = "gpu")]
pub use card::Gpu;

#[cfg(feature = "gpu")]
mod card {
    use super::*;
    use crate::air::CloudMap;
    use crate::math::Vec3;
    use crate::terrain::N;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{mpsc, Arc};
    use std::time::Duration;

    /// Bytes a pixel comes back in: colour and depth, as floats.
    const PIXEL: u64 = 16;
    const VIEW: u64 = 112;
    /// The noise cube's side.
    const CUBE: usize = 64;
    const CLOUDS: usize = 512;
    const BINS: usize = 16384;

    pub struct Gpu {
        device: wgpu::Device,
        queue: wgpu::Queue,
        name: String,
        pipeline: wgpu::ComputePipeline,
        view: wgpu::Buffer,
        heights: wgpu::TextureView,
        tops: wgpu::Buffer,
        clouds: wgpu::Buffer,
        bins: wgpu::Buffer,
        volume: wgpu::TextureView,
        cover: wgpu::TextureView,
        around: wgpu::Sampler,
        /// Draw what the processor has no time for as well.
        pub rich: bool,
        target: Option<Target>,
        /// Set when the card reports an error nobody was waiting for.
        failed: Arc<AtomicBool>,
    }

    struct Target {
        pixels: u64,
        picture: wgpu::Buffer,
        staging: wgpu::Buffer,
        group: wgpu::BindGroup,
    }

    fn floats(v: impl IntoIterator<Item = f32>) -> Vec<u8> {
        v.into_iter().flat_map(f32::to_ne_bytes).collect()
    }

    /// Noise in a cube that repeats, spread to fill 0 to 1: for the clouds
    /// and the ground's grain.
    fn cube() -> Vec<u8> {
        let layer = |x: usize, y: usize, z: usize, cells: i64, seed: u64| {
            let f = |a: usize| {
                let g = a as f64 * cells as f64 / CUBE as f64;
                let k = g - g.floor();
                (g as i64, k * k * (3.0 - 2.0 * k))
            };
            let ((x, fx), (y, fy), (z, fz)) = (f(x), f(y), f(z));
            let at = |i: i64, j: i64, k: i64| crate::terrain::hash((x + i) % cells + cells * ((y + j) % cells), (z + k) % cells, seed);
            let row = |j, k| at(0, j, k) + (at(1, j, k) - at(0, j, k)) * fx;
            let slab = |k| row(0, k) + (row(1, k) - row(0, k)) * fy;
            slab(0) + (slab(1) - slab(0)) * fz
        };
        let mut v = Vec::with_capacity(CUBE * CUBE * CUBE);
        for z in 0..CUBE {
            for y in 0..CUBE {
                for x in 0..CUBE {
                    let n = 0.55 * layer(x, y, z, 5, 401) + 0.28 * layer(x, y, z, 11, 402) + 0.17 * layer(x, y, z, 23, 403);
                    v.push((((n - 0.5) * 1.75 + 0.5).clamp(0.0, 1.0) * 255.0) as u8);
                }
            }
        }
        v
    }

    fn vec4(v: Vec3, w: f64) -> [f32; 4] {
        [v.x as f32, v.y as f32, v.z as f32, w as f32]
    }

    fn block_on<F: std::future::Future>(f: F) -> F::Output {
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        let mut f = std::pin::pin!(f);
        loop {
            match f.as_mut().poll(&mut cx) {
                std::task::Poll::Ready(v) => return v,
                std::task::Poll::Pending => std::thread::yield_now(),
            }
        }
    }

    impl Gpu {
        /// The fastest graphics card, with the land loaded on it.
        pub fn new(terrain: &Terrain) -> Result<Gpu, String> {
            let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends: wgpu::Backends::PRIMARY, ..wgpu::InstanceDescriptor::new_without_display_handle() });
            let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                force_fallback_adapter: false,
                compatible_surface: None,
                apply_limit_buckets: false,
            }))
            .map_err(|e| e.to_string())?;
            let info = adapter.get_info();
            if info.device_type == wgpu::DeviceType::Cpu {
                // our own threads are quicker than a card played in software
                return Err(format!("{} is not a graphics card", info.name));
            }
            let (device, queue) = block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).map_err(|e| e.to_string())?;
            let failed = Arc::new(AtomicBool::new(false));
            let flag = failed.clone();
            device.on_uncaptured_error(Arc::new(move |e: wgpu::Error| {
                log::warn!("graphics card: {e}");
                flag.store(true, Ordering::SeqCst);
            }));

            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("march"), source: wgpu::ShaderSource::Wgsl(include_str!("march.wgsl").into()) });
            let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("march"),
                layout: None,
                module: &module,
                entry_point: Some("main"),
                compilation_options: Default::default(),
                cache: None,
            });

            let size = wgpu::Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: 1 };
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("heights"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R32Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let bytes = |label, dimension, size: wgpu::Extent3d, format, channels: u32, data: &[u8]| {
                let t = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension,
                    format,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                });
                queue.write_texture(t.as_image_copy(), data, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size.width * channels), rows_per_image: Some(size.height) }, size);
                t.create_view(&Default::default())
            };
            let side = CUBE as u32;
            let volume = bytes("noise", wgpu::TextureDimension::D3, wgpu::Extent3d { width: side, height: side, depth_or_array_layers: side }, wgpu::TextureFormat::R8Unorm, 1, &cube());
            let cover = bytes("cover", wgpu::TextureDimension::D2, size, wgpu::TextureFormat::Rg8Unorm, 2, &terrain.cover());
            let around = device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("around"),
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v: wgpu::AddressMode::Repeat,
                address_mode_w: wgpu::AddressMode::Repeat,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            });
            let (heights, tops) = terrain.samples();
            queue.write_texture(
                texture.as_image_copy(),
                &floats(heights.iter().copied()),
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(N as u32 * 4), rows_per_image: Some(N as u32) },
                size,
            );
            let buffer = |label, size, usage| device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            let top_data = floats(tops.iter().copied());
            let tops = buffer("block tops", top_data.len() as u64, wgpu::BufferUsages::STORAGE);
            queue.write_buffer(&tops, 0, &top_data);
            let view = buffer("view", VIEW, wgpu::BufferUsages::UNIFORM);
            let clouds = buffer("clouds", CLOUDS as u64 * 16, wgpu::BufferUsages::STORAGE);
            let bins = buffer("cloud bins", BINS as u64 * 4, wgpu::BufferUsages::STORAGE);
            if failed.load(Ordering::SeqCst) {
                return Err("it could not be set up".into());
            }
            Ok(Gpu {
                name: format!("{} ({:?})", info.name, info.backend),
                heights: texture.create_view(&Default::default()),
                device,
                queue,
                pipeline,
                view,
                tops,
                clouds,
                bins,
                volume,
                cover,
                around,
                rich: true,
                target: None,
                failed,
            })
        }

        pub fn name(&self) -> &str {
            &self.name
        }

        fn target(&self, pixels: u64) -> Target {
            let buffer = |label, usage| self.device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: pixels * PIXEL, usage, mapped_at_creation: false });
            let picture = buffer("picture", wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC);
            let staging = buffer("staging", wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST);
            let bind = |binding, resource| wgpu::BindGroupEntry { binding, resource };
            let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("march"),
                layout: &self.pipeline.get_bind_group_layout(0),
                entries: &[
                    bind(0, self.view.as_entire_binding()),
                    bind(1, wgpu::BindingResource::TextureView(&self.heights)),
                    bind(2, self.tops.as_entire_binding()),
                    bind(3, self.clouds.as_entire_binding()),
                    bind(4, self.bins.as_entire_binding()),
                    bind(5, picture.as_entire_binding()),
                    bind(6, wgpu::BindingResource::TextureView(&self.volume)),
                    bind(7, wgpu::BindingResource::TextureView(&self.cover)),
                    bind(8, wgpu::BindingResource::Sampler(&self.around)),
                ],
            });
            Target { pixels, picture, staging, group }
        }

        fn load_clouds(&self, map: &CloudMap) {
            let list = &map.list[..map.list.len().min(CLOUDS)];
            self.queue.write_buffer(&self.clouds, 0, &floats(list.iter().flatten().map(|&x| x as f32)));
            // one array: where each bin starts, then the clouds in the bins
            let base = map.start.len();
            let room = BINS - base;
            let start = map.start.iter().map(|&s| (base + (s as usize).min(room)) as u32);
            let items = map.items.iter().take(room).map(|&i| i.min(CLOUDS as u32 - 1));
            let data: Vec<u8> = start.chain(items).flat_map(u32::to_ne_bytes).collect();
            self.queue.write_buffer(&self.bins, 0, &data);
        }

        /// The scene at w x h, `count` samples a pixel from the `first` on:
        /// their mean colour, and the depth of the first.
        pub fn pass(&mut self, scene: &Scene, cam: &Camera, (w, h): (usize, usize), first: u32, count: u32) -> Result<(Vec<Rgb>, Vec<f32>), String> {
            let pixels = (w * h) as u64;
            if self.target.as_ref().is_none_or(|t| t.pixels != pixels) {
                self.target = Some(self.target(pixels));
            }
            let mut data = floats(
                [
                    vec4(cam.pos, if self.rich { 1.0 } else { 0.0 }),
                    vec4(cam.fwd, cam.tan_y),
                    vec4(cam.right, cam.aspect),
                    vec4(cam.up, 2.0 * cam.tan_y / h as f64),
                    vec4(scene.sun, scene.terrain.max_h),
                ]
                .into_iter()
                .flatten(),
            );
            data.extend([w as u32, h as u32, first, count].into_iter().flat_map(u32::to_ne_bytes));
            data.extend(floats([scene.drift.0 as f32, scene.drift.1 as f32, 0.0, 0.0]));
            self.queue.write_buffer(&self.view, 0, &data);
            self.load_clouds(&scene.clouds);

            let t = self.target.as_ref().ok_or("no target")?;
            let mut enc = self.device.create_command_encoder(&Default::default());
            {
                let mut p = enc.begin_compute_pass(&Default::default());
                p.set_pipeline(&self.pipeline);
                p.set_bind_group(0, &t.group, &[]);
                p.dispatch_workgroups((w as u32).div_ceil(8), (h as u32).div_ceil(8), 1);
            }
            enc.copy_buffer_to_buffer(&t.picture, 0, &t.staging, 0, pixels * PIXEL);
            self.queue.submit(Some(enc.finish()));
            let (tx, rx) = mpsc::channel();
            t.staging.slice(..).map_async(wgpu::MapMode::Read, move |r| {
                let _ = tx.send(r);
            });
            self.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: Some(Duration::from_secs(5)) }).map_err(|e| e.to_string())?;
            rx.recv_timeout(Duration::from_secs(1)).map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;
            let mut img = Vec::with_capacity(w * h);
            let mut depth = Vec::with_capacity(w * h);
            {
                let bytes = t.staging.slice(..).get_mapped_range().map_err(|e| e.to_string())?;
                for p in bytes.chunks_exact(PIXEL as usize) {
                    let f = |i: usize| f32::from_ne_bytes([p[i], p[i + 1], p[i + 2], p[i + 3]]);
                    img.push([f(0), f(4), f(8)]);
                    let d = f(12);
                    depth.push(if d >= 1e29 { f32::INFINITY } else { d });
                }
            }
            t.staging.unmap();
            if self.failed.load(Ordering::SeqCst) {
                return Err("it reported an error".into());
            }
            Ok((img, depth))
        }
    }
}
