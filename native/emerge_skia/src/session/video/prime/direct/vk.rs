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
        let mut packed = None;
        if packed::probe(node, |p| qualify(p, &mut packed, ctx)).is_err() {
            packed = None;
        }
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
        if packed.is_none() && nv12.is_none() {
            return None;
        }
        Reader::attach(
            owner,
            Backend::Vk(dev, Default::default()),
            [(AB24, packed), (NV12, nv12)]
                .into_iter()
                .filter_map(|(f, r)| Some((f, Recipe::Vk(r?))))
                .collect(),
            None,
        )
    }
}
#[cfg(test)]
#[test]
#[ignore = "requires explicit VA and Vulkan render node; no modeset"]
fn render_node_direct_video_pixels() {
    use crate::vk_window::{
        device::ExactDeviceRequirements, ganesh::GaneshContext, instance::VulkanInstance,
        selection_node::open_selection_node,
    };
    let (_, _, node) =
        open_selection_node(Some(&std::env::var("EMERGE_DRM_TEST_RENDER_NODE").unwrap())).unwrap();
    let dev = VulkanDevice::new_for_drm_node(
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
    .unwrap();
    let mut ganesh = GaneshContext::new(&dev).unwrap();
    let ctx = ganesh.direct_context_mut().unwrap();
    packed::probe(node.node, |p| probe(&dev, ctx, p).map(|(_, pixels)| pixels)).unwrap();
    va::qualify_node(node.node, |p| probe(&dev, ctx, p).map(|(_, pixels)| pixels)).unwrap();
}
