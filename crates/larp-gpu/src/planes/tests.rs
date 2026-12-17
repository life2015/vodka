//! Headless tests for the exact shaders and draw functions used by the
//! presenter. No game process, desktop capture, swap chain or SDK session.
use super::*;
use crate::host::transition;
use std::mem::ManuallyDrop;
use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
use windows::Win32::Graphics::Dxgi::*;
use windows::core::{Interface, Result};

const SIZE: [u32; 2] = [3840, 2160];
const REGION: [u32; 2] = [192, 96];
const ORIGIN: [u32; 2] = [1780, 1024];
const RT: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_RENDER_TARGET;
const SAMPLE: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE;
const COPY: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_COPY_SOURCE;
const UI: DXGI_FORMAT = DXGI_FORMAT_R8G8B8A8_UNORM;
const PQ: DXGI_FORMAT = DXGI_FORMAT_R10G10B10A2_UNORM;

fn device() -> Result<ID3D12Device> {
    // SAFETY: a live hardware adapter and a standalone D3D12 device.
    unsafe {
        let factory = CreateDXGIFactory2::<IDXGIFactory6>(DXGI_CREATE_FACTORY_FLAGS(0))?;
        for i in 0.. {
            let a = factory.EnumAdapterByGpuPreference::<IDXGIAdapter1>(i, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE)?;
            let desc = a.GetDesc1()?;
            if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0 {
                let name = String::from_utf16_lossy(&desc.Description);
                eprintln!("HUD readback adapter: {}", name.trim_end_matches('\0'));
                let mut out = None;
                D3D12CreateDevice(&a, D3D_FEATURE_LEVEL_12_0, &mut out)?;
                return out.ok_or_else(windows::core::Error::empty);
            }
        }
    }
    unreachable!()
}

fn rect(x: u32, y: u32, w: u32, h: u32) -> RECT {
    let x = x + ORIGIN[0];
    let y = y + ORIGIN[1];
    RECT {
        left: x as i32,
        top: y as i32,
        right: (x + w) as i32,
        bottom: (y + h) as i32,
    }
}

fn texture(device: &ID3D12Device, format: DXGI_FORMAT) -> Result<ID3D12Resource> {
    let mut out = None;
    // SAFETY: a local render target. The test owns it until the fence completes.
    unsafe {
        device.CreateCommittedResource(
            &D3D12_HEAP_PROPERTIES {
                Type: D3D12_HEAP_TYPE_DEFAULT,
                ..Default::default()
            },
            D3D12_HEAP_FLAG_NONE,
            &D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                Width: u64::from(SIZE[0]),
                Height: SIZE[1],
                DepthOrArraySize: 1,
                MipLevels: 1,
                Format: format,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
                ..Default::default()
            },
            RT,
            None,
            &mut out,
        )?;
    }
    Ok(out.unwrap())
}

struct Region {
    buffer: ID3D12Resource,
    pitch: usize,
}

impl Region {
    fn capture(
        device: &ID3D12Device,
        list: &ID3D12GraphicsCommandList,
        target: &ID3D12Resource,
    ) -> Result<Self> {
        // SAFETY: the rectangle fits the target. All resources live through
        // execution. Only the selected subrectangle leaves the GPU.
        unsafe {
            let mut desc = target.GetDesc();
            desc.Width = u64::from(REGION[0]);
            desc.Height = REGION[1];
            let mut footprint = D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default();
            let mut bytes = 0;
            device.GetCopyableFootprints(
                &desc,
                0,
                1,
                0,
                Some(&mut footprint),
                None,
                None,
                Some(&mut bytes),
            );
            let mut readback: Option<ID3D12Resource> = None;
            device.CreateCommittedResource(
                &D3D12_HEAP_PROPERTIES {
                    Type: D3D12_HEAP_TYPE_READBACK,
                    ..Default::default()
                },
                D3D12_HEAP_FLAG_NONE,
                &D3D12_RESOURCE_DESC {
                    Flags: D3D12_RESOURCE_FLAG_NONE,
                    ..crate::poolheap::buffer_desc(bytes)
                },
                D3D12_RESOURCE_STATE_COPY_DEST,
                None,
                &mut readback,
            )?;
            let buffer = readback.unwrap();
            let dst = D3D12_TEXTURE_COPY_LOCATION {
                pResource: ManuallyDrop::new(Some(buffer.clone())),
                Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                    PlacedFootprint: footprint,
                },
            };
            let src = D3D12_TEXTURE_COPY_LOCATION {
                pResource: ManuallyDrop::new(Some(target.clone())),
                Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                    SubresourceIndex: 0,
                },
            };
            let region = D3D12_BOX {
                left: ORIGIN[0],
                right: ORIGIN[0] + REGION[0],
                top: ORIGIN[1],
                bottom: ORIGIN[1] + REGION[1],
                front: 0,
                back: 1,
            };
            list.ResourceBarrier(&[transition(target, RT, COPY)]);
            list.CopyTextureRegion(&dst, 0, 0, 0, &src, Some(&region));
            list.ResourceBarrier(&[transition(target, COPY, RT)]);
            drop(ManuallyDrop::into_inner(dst.pResource));
            drop(ManuallyDrop::into_inner(src.pResource));
            Ok(Self {
                buffer,
                pitch: footprint.Footprint.RowPitch as usize,
            })
        }
    }

    fn bytes(&self, bpp: usize) -> Result<Vec<u8>> {
        // SAFETY: called after the completion fence. Device row pitch is
        // honored and the final row excludes padding.
        unsafe {
            let mut data = std::ptr::null_mut();
            self.buffer.Map(0, None, Some(&mut data))?;
            assert!(!data.is_null());
            let mut output = Vec::new();
            for y in 0..REGION[1] as usize {
                let row = std::slice::from_raw_parts(
                    data.cast::<u8>().add(y * self.pitch),
                    REGION[0] as usize * bpp,
                );
                output.extend_from_slice(row);
            }
            self.buffer.Unmap(0, None);
            Ok(output)
        }
    }
}

// Synthetic 1-pixel vertical strokes and translucent edges of an interactive label.
fn opacity(x: u32, y: u32, frame: u32) -> u8 {
    if frame == 2 || !(21..79).contains(&y) {
        return 0;
    }
    match x {
        31 | 142 => 255,
        32..=47 => 64,
        48..=99 => 128,
        100..=141 => 192,
        _ => 0,
    }
}

fn pq_white(nits: f64) -> f64 {
    let p = (nits / 10000.0).powf(2610.0 / 16384.0);
    ((3424.0 / 4096.0 + (2413.0 / 128.0) * p) / (1.0 + (2392.0 / 128.0) * p)).powf(2523.0 / 32.0)
}

#[test]
fn only_pq_with_an_sdr_code_plane_is_a_linear_pair() {
    assert!(pair_formats(PQ, UI));
    assert!(pair_formats(PQ, DXGI_FORMAT_B8G8R8A8_UNORM));
    for (source, overlay) in [
        (UI, UI), (UI, PQ), (PQ, PQ), (PQ, ALPHA_FORMAT),
        (PQ, DXGI_FORMAT_R8G8B8A8_UNORM_SRGB), (DXGI_FORMAT_R16G16B16A16_FLOAT, UI),
    ] {
        assert!(!pair_formats(source, overlay));
    }
}

#[test]
fn plane_shaders_compile_with_the_system_compiler() -> Result<()> {
    use windows::core::s;
    crate::host::compile(SOURCE, s!("corner"), s!("vs_5_1"))?;
    for entry in [s!("texel"), s!("composite"), s!("coverage")] {
        crate::host::compile(SOURCE, entry, s!("ps_5_1"))?;
    }
    Ok(())
}

#[test]
#[ignore = "requires an NVIDIA D3D12 adapter"]
fn gpu_uhd_hud_alpha_and_pq_composite_survive_motion_and_disappearance() -> Result<()> {
    let device = device()?;
    let pass = Pass::new(&device)?;
    let ui = texture(&device, UI)?;
    let mask = texture(&device, ALPHA_FORMAT)?;
    let scene = texture(&device, PQ)?;
    let paired = texture(&device, PQ)?;
    let pair = HdrPair {
        pass: &pass, scene: &scene, ui: &ui, viewed: UI,
        pipeline: pass.pipeline(&device, PQ, Op::Composite).expect("linear HDR pipeline"),
    };
    // SAFETY: descriptors, resources and lists are local to this test and
    // remain live until the GPU's signal and the final readback.
    unsafe {
        let heap: ID3D12DescriptorHeap =
            device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV,
                NumDescriptors: 4,
                ..Default::default()
            })?;
        let start = heap.GetCPUDescriptorHandleForHeapStart();
        let step = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV) as usize;
        let rtv = |i: usize| D3D12_CPU_DESCRIPTOR_HANDLE {
            ptr: start.ptr + step * i,
        };
        for (i, tex) in [&ui, &mask, &scene, &paired].into_iter().enumerate() {
            device.CreateRenderTargetView(tex, None, rtv(i));
        }
        let kind = D3D12_COMMAND_LIST_TYPE_DIRECT;
        let queue: ID3D12CommandQueue = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC {
            Type: kind,
            ..Default::default()
        })?;
        let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(kind)?;
        let list: ID3D12GraphicsCommandList =
            device.CreateCommandList(0, kind, &allocator, None)?;
        let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE)?;
        let mut copies = Vec::new();
        for frame in 0..3 {
            // Change the scene without changing the UI. Drop the entire UI in
            // the final frame, reusing both textures to test stale coverage.
            list.ClearRenderTargetView(rtv(0), &[0.0; 4], None);
            if frame != 2 {
                for (x, w, a) in [
                    (31, 1, 255),
                    (32, 16, 64),
                    (48, 52, 128),
                    (100, 42, 192),
                    (142, 1, 255),
                ] {
                    list.ClearRenderTargetView(
                        rtv(0),
                        &[a as f32 / 255.0; 4],
                        Some(&[rect(x, 21, w, 58)]),
                    );
                }
            }
            let edge = [47, 115, 77][frame as usize];
            list.ClearRenderTargetView(rtv(2), &[0.0, 0.0, 0.0, 1.0], None);
            list.ClearRenderTargetView(rtv(2), &[1.0; 4], Some(&[rect(0, 0, edge, REGION[1])]));
            list.ResourceBarrier(&[transition(&ui, RT, SAMPLE)]);
            let panel = (frame == 0).then(|| rect(10, 2, 21, 9));
            assert!(draw_alpha(
                &device,
                &pass,
                &list,
                rtv(1),
                SIZE,
                &ui,
                UI,
                panel.into_iter()
            ));
            list.ResourceBarrier(&[transition(&scene, RT, SAMPLE)]);
            let paper_white = [150.0, 203.0, 250.0][frame as usize];
            pair.record(&device, &list, rtv(3), SIZE, paper_white);
            list.ResourceBarrier(&[transition(&scene, SAMPLE, RT)]);
            assert!(draw(
                &device,
                &pass,
                &list,
                rtv(2),
                SIZE,
                PQ,
                &ui,
                UI,
                true,
                true,
                150.0
            ));
            if let Some(panel) = panel {
                list.ClearRenderTargetView(rtv(2), &[0.0, 0.0, 0.0, 1.0], Some(&[panel]));
            }
            list.ResourceBarrier(&[transition(&ui, SAMPLE, RT)]);
            copies.push((
                frame,
                edge,
                Region::capture(&device, &list, &mask)?,
                Region::capture(&device, &list, &scene)?,
                Region::capture(&device, &list, &paired)?,
                f64::from(paper_white),
            ));
        }
        list.Close()?;
        queue.ExecuteCommandLists(&[Some(list.cast()?)]);
        queue.Signal(&fence, 1)?;
        fence.SetEventOnCompletion(1, Default::default())?;
        assert_eq!(fence.GetCompletedValue(), 1);
        let mut worst = 0;
        let mut linear_worst = 0;
        for (frame, edge, alpha, color, hdr, white) in copies {
            let a = alpha.bytes(1)?;
            let pixels = color.bytes(4)?;
            let linear = hdr.bytes(4)?;
            for y in 0..REGION[1] {
                for x in 0..REGION[0] {
                    let i = (y * REGION[0] + x) as usize;
                    let panel = frame == 0 && (10..31).contains(&x) && (2..11).contains(&y);
                    let reference = if panel { 255 } else { opacity(x, y, frame) };
                    assert_eq!(a[i], reference, "mask frame {frame} at {x},{y}");
                    let pixel = u32::from_le_bytes(pixels[4 * i..4 * i + 4].try_into().unwrap());
                    let out = u32::from_le_bytes(linear[4 * i..4 * i + 4].try_into().unwrap());
                    let opacity = f64::from(reference) / 255.0;
                    let bg = if x < edge { 1.0 } else { 0.0 };
                    // Opaque F9/F10 panels follow the title's UI. Their alpha
                    // belongs in the DLSS mask but not in the paired draw.
                    let coverage = if panel { 0.0 } else { opacity };
                    let nits = white * coverage + bg * 10000.0 * (1.0 - coverage);
                    let expected_linear = (pq_white(nits) * 1023.0).round() as u32;
                    let expected = if panel {
                        0
                    } else {
                        ((pq_white(150.0) * opacity + bg * (1.0 - opacity)) * 1023.0).round() as u32
                    };
                    for offset in [0, 10, 20] {
                        let linear_error = ((out >> offset) & 1023).abs_diff(expected_linear);
                        linear_worst = linear_worst.max(linear_error);
                        let tolerance = if coverage == 0.0 { 0 } else { 2 };
                        assert!(linear_error <= tolerance,
                            "linear PQ frame {frame} at {x},{y}: {linear_error} codes away from {expected_linear}");
                        let component = (pixel >> offset) & 1023;
                        let error = component.abs_diff(expected);
                        worst = worst.max(error);
                        assert!(
                            error <= 2,
                            "PQ frame {frame} at {x},{y}: got {component}, expected {expected}"
                        );
                    }
                }
            }
        }
        eprintln!(
            "3840x2160 R8 + RGB10A2, 3 frames, {} pixels checked, alpha exact, worst PQ error {worst}/1023, linear {linear_worst}/1023",
            REGION[0] * REGION[1] * 3
        );
    }
    Ok(())
}
