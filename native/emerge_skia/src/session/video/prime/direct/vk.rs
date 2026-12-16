use super::super::{layout::NV12, packed, va};
use super::*;
use crate::vk_window::device::VulkanDevice;
fn probe(
    dev: &Arc<VulkanDevice>,
    ctx: &mut gpu::DirectContext,
    p: Acquired,
) -> Result<(contract::Recipe, Vec<u8>), String> {
    let recipe = contract::Recipe::query(dev, &p)?;
    let s = image::bind(dev, ctx, &p, recipe)?;
    let result = super::probe_pixels(ctx, &s.picture, p.len);
    if !s.return_ownership(ctx) || !ctx.submit(gpu::SyncCpu::Yes) || ctx.abandoned() {
        std::mem::forget(s);
        dev.mark_device_lost();
        return Err("GPU probe completion unproven".into());
    }
    result.map(|pixels| (recipe, pixels))
}
impl Reader {
    pub fn new(
        dev: Arc<VulkanDevice>,
        ctx: &mut gpu::DirectContext,
        owner: &Owner,
    ) -> Option<Self> {
        if !dev
            .enabled_extensions()
            .iter()
            .any(|e| e == "VK_EXT_external_memory_dma_buf")
        {
            return None;
        }
        let node = dev.identity().render_node?;
        let qualify =
            |p: Acquired, slot: &mut Option<contract::Recipe>, ctx: &mut gpu::DirectContext| {
                let (recipe, pixels) = probe(&dev, ctx, p)?;
                *slot = Some(recipe);
                Ok(pixels)
            };
        let packed = [true, false].map(|tiled| {
            if dev.is_device_lost() {
                return None;
            }
            let mut slot = None;
            packed::probe(node, tiled, |p| qualify(p, &mut slot, ctx)).ok()?;
            slot
        });
        let mut nv12 = None;
        if dev.is_device_lost()
            || !dev.ycbcr_enabled
            || va::qualify_node(node, |p| qualify(p, &mut nv12, ctx)).is_err()
        {
            nv12 = None;
        }
        if dev.is_device_lost() {
            owner
                .lifecycle
                .quarantine("unproven direct video qualification");
            return None;
        }
        Reader::attach(
            owner,
            Backend::Vk(dev, Default::default()),
            [(AB24, packed[0]), (AB24, packed[1]), (NV12, nv12)]
                .into_iter()
                .filter_map(|(f, r)| Some((f, Recipe::Vk(r?))))
                .collect(),
            None,
        )
    }
}
#[cfg(test)]
fn consumer() -> Arc<VulkanDevice> {
    use crate::vk_window::{
        device::ExactDeviceRequirements, instance::VulkanInstance,
        selection_node::open_selection_node,
    };
    let (_, _, node) =
        open_selection_node(Some(&std::env::var("EMERGE_DRM_TEST_RENDER_NODE").unwrap())).unwrap();
    VulkanDevice::new_for_drm_node(
        VulkanInstance::new(&[]).unwrap(),
        ExactDeviceRequirements {
            required_extensions: &[
                ash::khr::external_memory_fd::NAME,
                ash::ext::external_memory_dma_buf::NAME,
                ash::ext::image_drm_format_modifier::NAME,
                ash::ext::queue_family_foreign::NAME,
                ash::khr::sampler_ycbcr_conversion::NAME,
            ],
            require_timestamps: false,
            selection_node: node,
        },
    )
    .unwrap()
}

#[cfg(test)]
#[test]
#[ignore = "requires explicit VA and Vulkan render node; no modeset"]
fn render_node_direct_video_pixels() {
    let dev = consumer();
    let node = dev.identity().render_node.unwrap();
    let mut ganesh = crate::vk_window::ganesh::GaneshContext::new(&dev).unwrap();
    let ctx = ganesh.direct_context_mut().unwrap();
    packed::probe(node, false, |p| {
        probe(&dev, ctx, p).map(|(_, pixels)| pixels)
    })
    .unwrap();
    va::qualify_node(node, |p| probe(&dev, ctx, p).map(|(_, pixels)| pixels)).unwrap();
}

#[cfg(all(test, feature = "bench-diagnostics"))]
#[test]
#[ignore = "requires explicit render node with a single-plane tiled AB24 modifier"]
fn tiled_prime_counter_after_handoff() {
    use crate::{
        session::prime_output::{device::Device, export::Export},
        tree::{
            GeometryPainter,
            renderer_bench::{CachedReplay, Frame},
            storage::Storage,
        },
        vk_window::ganesh::GaneshContext,
    };
    let dev = consumer();
    let node = dev.identity().render_node.unwrap();
    let mut ganesh = GaneshContext::new(&dev).unwrap();
    let ctx = ganesh.direct_context_mut().unwrap();
    let modifier = packed::probe(node, true, |p| {
        probe(&dev, ctx, p).map(|(_, pixels)| pixels)
    })
    .unwrap();
    assert_ne!(modifier, 0);
    eprintln!("qualified tiled AB24 modifier {modifier:#018x}");
    let path = std::env::var("EMERGE_DRM_TEST_RENDER_NODE").unwrap();
    let size = (1200, 960);
    let quota = Storage::with_limits(0, 0, 0).media;
    let (mut native, _) = Device::probe(Some(&path), size, false, Some(&quota), |m| {
        [0, modifier].contains(&m)
    })
    .unwrap()
    .unwrap();
    assert_eq!(quota.bytes(), (0, 0));
    let (mut linear, _) = Device::probe(Some(&path), size, false, None, |m| m == 0)
        .unwrap()
        .unwrap();
    let mut read = |export: &Export, expected| {
        let rect = video_interop::Rect {
            x: 0,
            y: 0,
            width: size.0,
            height: size.1,
        };
        let p = packed::acquire(export, size, rect).unwrap();
        assert_eq!(p.modifier, expected);
        probe(&dev, ctx, p).unwrap().1
    };
    let load = |name: &str| std::fs::read(format!("../../bench/renderer/{name}")).unwrap();
    let frames = Frame::sequence([&load("panel.emrg"), &load("counter.patch")]);
    let mut painter = GeometryPainter::default();
    let reference = frames.each_ref().map(|f| {
        read(
            &linear
                .draw(false, |s| painter.record(s.canvas(), &f.0))
                .unwrap(),
            0,
        )
    });
    assert!(reference[0] != reference[1]);
    let pinned = frames.each_ref().map(|f| {
        native
            .draw(false, |s| painter.record(s.canvas(), &f.0))
            .unwrap()
    });
    let mut cache = CachedReplay::default();
    cache.0.disjoint_prefix = true;
    for i in 0..512 {
        let index = i % 2;
        let export = native
            .draw(false, |s| {
                painter.record_probe(s.canvas(), &frames[index].0, &mut cache.0)
            })
            .unwrap();
        assert!(
            read(&export, modifier) == reference[index],
            "different tiled pixels at frame {i}"
        );
    }
    assert_eq!(cache.hits(), 510);
    drop(cache);
    drop(native);
    for (export, expected) in pinned.iter().zip(reference) {
        assert!(read(export, modifier) == expected);
    }
}

#[cfg(all(test, feature = "bench-diagnostics"))]
#[test]
#[ignore = "requires CARDS_WIRE and an explicit Vulkan render node with tiled AB24"]
fn prime_port_after_handoff() {
    after_handoff(false);
}

#[cfg(all(test, feature = "bench-diagnostics"))]
#[test]
#[ignore = "requires an explicit Vulkan render node with tiled AB24"]
fn prime_panel_after_handoff() {
    after_handoff(true);
}

#[cfg(all(test, feature = "bench-diagnostics"))]
fn after_handoff(panel: bool) {
    use crate::{
        session::prime_output::{export::Export, scroll_test},
        vk_window::ganesh::GaneshContext,
    };
    let dev = consumer();
    let node = dev.identity().render_node.unwrap();
    let mut ganesh = GaneshContext::new(&dev).unwrap();
    let ctx = ganesh.direct_context_mut().unwrap();
    let modifier = packed::probe(node, true, |p| {
        probe(&dev, ctx, p).map(|(_, pixels)| pixels)
    })
    .unwrap();
    assert_ne!(modifier, 0);
    let path = std::env::var("EMERGE_DRM_TEST_RENDER_NODE").unwrap();
    let size = if panel {
        (1200, 960)
    } else {
        scroll_test::SIZE
    };
    let read = |export: &Export, expected| {
        let rect = video_interop::Rect {
            x: 0,
            y: 0,
            width: size.0,
            height: size.1,
        };
        let p = packed::acquire(export, size, rect).unwrap();
        assert_eq!(p.modifier, expected);
        probe(&dev, ctx, p).unwrap().1
    };
    if panel {
        scroll_test::panels(&path, modifier, read);
    } else {
        scroll_test::verify(&path, modifier, read);
    }
}
