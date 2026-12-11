//! Cache exact format/modifier facts, not an extension-based promise. The
//! crop pixel probe must also pass before a recipe reaches the submit port.
use super::super::layout::{Input, NV12};
use crate::vk_window::device::VulkanDevice;
use ash::vk;
use video_interop::vulkan::{Nv12Conversion, YcbcrModel, YcbcrOffset, YcbcrRange};
// Ganesh validates both transfer bits on wrapped Vulkan textures. Request
// those capabilities truthfully; the ordinary draw does not issue a blit.
pub(super) const USAGE: vk::ImageUsageFlags = vk::ImageUsageFlags::from_raw(
    vk::ImageUsageFlags::SAMPLED.as_raw()
        | vk::ImageUsageFlags::TRANSFER_SRC.as_raw()
        | vk::ImageUsageFlags::TRANSFER_DST.as_raw(),
);
#[derive(Copy, Clone)]
pub(super) struct Recipe {
    pub format: vk::Format,
    pub features: vk::FormatFeatureFlags,
    modifier: u64,
    extent: vk::Extent3D,
    fourcc: u32,
}
impl Recipe {
    pub fn query(dev: &VulkanDevice, p: &Input) -> Result<Self, String> {
        let pd = dev.physical_device();
        let i = dev.instance().raw();
        let nv = p.fourcc == NV12;
        let format = if nv {
            vk::Format::G8_B8R8_2PLANE_420_UNORM
        } else {
            vk::Format::R8G8B8A8_UNORM
        };
        let mut list = vk::DrmFormatModifierPropertiesListEXT::default();
        unsafe {
            i.get_physical_device_format_properties2(
                pd,
                format,
                &mut vk::FormatProperties2::default().push_next(&mut list),
            )
        };
        if list.drm_format_modifier_count > 4096 {
            return Err("invalid Vulkan modifier count".into());
        }
        let mut mods = vec![
            vk::DrmFormatModifierPropertiesEXT::default();
            list.drm_format_modifier_count as usize
        ];
        list.p_drm_format_modifier_properties = mods.as_mut_ptr();
        unsafe {
            i.get_physical_device_format_properties2(
                pd,
                format,
                &mut vk::FormatProperties2::default().push_next(&mut list),
            )
        };
        let features = mods
            .iter()
            .find(|m| {
                m.drm_format_modifier == p.modifier
                    && m.drm_format_modifier_plane_count == 1 + u32::from(nv)
            })
            .ok_or("unsupported sampled modifier topology")?
            .drm_format_modifier_tiling_features;
        let handle = vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT;
        let mut src = vk::PhysicalDeviceExternalImageFormatInfo::default().handle_type(handle);
        let mut modifier = vk::PhysicalDeviceImageDrmFormatModifierInfoEXT::default()
            .drm_format_modifier(p.modifier)
            .sharing_mode(vk::SharingMode::EXCLUSIVE);
        let inp = vk::PhysicalDeviceImageFormatInfo2::default()
            .format(format)
            .ty(vk::ImageType::TYPE_2D)
            .tiling(vk::ImageTiling::DRM_FORMAT_MODIFIER_EXT)
            .usage(USAGE)
            .push_next(&mut src)
            .push_next(&mut modifier);
        let mut ext = vk::ExternalImageFormatProperties::default();
        let mut props = vk::ImageFormatProperties2::default().push_next(&mut ext);
        unsafe { i.get_physical_device_image_format_properties2(pd, &inp, &mut props) }
            .map_err(|e| format!("DMA-BUF sampled format: {e:?}"))?;
        let extent = props.image_format_properties.max_extent;
        let e = ext.external_memory_properties;
        if !e.compatible_handle_types.contains(handle)
            || !e
                .external_memory_features
                .contains(vk::ExternalMemoryFeatureFlags::IMPORTABLE)
        {
            return Err("sampled DMA-BUF image not importable".into());
        }
        let r = Self {
            format,
            features,
            modifier: p.modifier,
            extent,
            fourcc: p.fourcc,
        };
        if !r.accepts(p) {
            return Err("unsupported sampled image features".into());
        }
        Ok(r)
    }
    pub fn conversion(p: &Input) -> Option<Nv12Conversion> {
        p.chroma.map(|c| Nv12Conversion {
            model: YcbcrModel::Bt709,
            range: if c.limited {
                YcbcrRange::Narrow
            } else {
                YcbcrRange::Full
            },
            x_offset: if c.left {
                YcbcrOffset::CositedEven
            } else {
                YcbcrOffset::Midpoint
            },
            y_offset: YcbcrOffset::Midpoint,
        })
    }
    pub fn accepts(self, p: &Input) -> bool {
        let required = Self::conversion(p).map_or(
            vk::FormatFeatureFlags::SAMPLED_IMAGE
                | vk::FormatFeatureFlags::SAMPLED_IMAGE_FILTER_LINEAR,
            |c| c.required_direct_features(),
        );
        matches!(
            p.alpha,
            video_interop::AlphaMode::Opaque | video_interop::AlphaMode::Premultiplied
        ) && self.modifier == p.modifier
            && self.fourcc == p.fourcc
            && p.width as u32 <= self.extent.width
            && p.height as u32 <= self.extent.height
            && self.features.contains(
                required
                    | vk::FormatFeatureFlags::TRANSFER_SRC
                    | vk::FormatFeatureFlags::TRANSFER_DST,
            )
    }
}

/// The exact single-level, single-sample RGBA8 retention surface used by
/// Ganesh. Price its driver memory requirement rather than assuming a tight
/// CPU row stride. Cache a bounded number of crop sizes on the draw thread.
#[derive(Default)]
pub(super) struct RetentionSizes(std::collections::VecDeque<((u32, u32), usize)>);
impl RetentionSizes {
    pub fn bytes(&mut self, dev: &VulkanDevice, size: (u32, u32)) -> Result<usize, String> {
        if let Some((_, n)) = self.0.iter().find(|(s, _)| *s == size) {
            return Ok(*n);
        }
        let ci = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(vk::Format::R8G8B8A8_UNORM)
            .extent(vk::Extent3D {
                width: size.0,
                height: size.1,
                depth: 1,
            })
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(
                USAGE
                    | vk::ImageUsageFlags::COLOR_ATTACHMENT
                    | vk::ImageUsageFlags::INPUT_ATTACHMENT,
            );
        let d = dev.raw();
        let bytes = unsafe {
            let i = d
                .create_image(&ci, None)
                .map_err(|e| format!("cannot price retained GPU image: {e:?}"))?;
            let n = d.get_image_memory_requirements(i).size;
            d.destroy_image(i, None);
            n
        };
        let charge = usize::try_from(bytes)
            .ok()
            .and_then(|n| n.checked_add(256))
            .ok_or("GPU retention too large")?;
        if self.0.len() == 8 {
            self.0.pop_front();
        }
        self.0.push_back((size, charge));
        Ok(charge)
    }
}
