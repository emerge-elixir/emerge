use std::{
    os::fd::{AsRawFd, FromRawFd, OwnedFd},
    sync::Arc,
};

use ash::vk;
use video_interop::dmabuf_allocation_size;

use super::{GANESH_TARGET_IMAGE_USAGE, VulkanDevice};

pub const DRM_FORMAT_MOD_LINEAR: u64 = 0;
pub const PRIME_RGBA_FORMAT: vk::Format = vk::Format::R8G8B8A8_UNORM;
pub const EXPORTED_PRIME_IMAGE_USAGE: vk::ImageUsageFlags = vk::ImageUsageFlags::from_raw(
    GANESH_TARGET_IMAGE_USAGE.as_raw() | vk::ImageUsageFlags::SAMPLED.as_raw(),
);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExportedPlane {
    pub offset: u64,
    pub pitch: u32,
}

/// One Vulkan-owned, DMA-BUF-exportable image allocation. The caller must drop every borrowed
/// Ganesh surface wrapping `image()` before this owner is dropped.
pub struct ExportedDmaBufImage {
    device: Arc<VulkanDevice>,
    image: vk::Image,
    memory: vk::DeviceMemory,
    fd: OwnedFd,
    fd_allocation_size: u64,
    plane: ExportedPlane,
    dimensions: (u32, u32),
}

impl ExportedDmaBufImage {
    pub(crate) fn new_rgba(
        device: Arc<VulkanDevice>,
        layout: ExportLayout,
    ) -> Result<Self, String> {
        let ExportLayout {
            dimensions,
            modifier,
        } = layout;
        let modifiers = [modifier];
        let mut modifier_info =
            vk::ImageDrmFormatModifierListCreateInfoEXT::default().drm_format_modifiers(&modifiers);
        let mut external_info = vk::ExternalMemoryImageCreateInfo::default()
            .handle_types(vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT);
        let create_info = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(PRIME_RGBA_FORMAT)
            .extent(vk::Extent3D {
                width: dimensions.0,
                height: dimensions.1,
                depth: 1,
            })
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::DRM_FORMAT_MODIFIER_EXT)
            .usage(EXPORTED_PRIME_IMAGE_USAGE)
            .sharing_mode(vk::SharingMode::EXCLUSIVE)
            .initial_layout(vk::ImageLayout::UNDEFINED)
            .push_next(&mut modifier_info)
            .push_next(&mut external_info);

        // SAFETY: all create-info storage remains valid for the call. The returned image is
        // destroyed by this owner on every success and error path.
        let image = unsafe { device.raw().create_image(&create_info, None) }
            .map_err(|result| format!("failed to create Vulkan PRIME image: {result:?}"))?;
        let mut memory = vk::DeviceMemory::null();

        let result = (|| {
            let mut dedicated_requirements = vk::MemoryDedicatedRequirements::default();
            let mut requirements2 =
                vk::MemoryRequirements2::default().push_next(&mut dedicated_requirements);
            let image_requirements = vk::ImageMemoryRequirementsInfo2::default().image(image);
            // SAFETY: `image` is live and belongs to this exact device.
            unsafe {
                device
                    .raw()
                    .get_image_memory_requirements2(&image_requirements, &mut requirements2)
            };
            let requirements = requirements2.memory_requirements;
            let memory_type_index =
                select_memory_type(&device, requirements.memory_type_bits, layout.linear())?;

            let mut export_info = vk::ExportMemoryAllocateInfo::default()
                .handle_types(vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT);
            let mut dedicated_info = vk::MemoryDedicatedAllocateInfo::default().image(image);
            let allocation_info = vk::MemoryAllocateInfo::default()
                .allocation_size(requirements.size)
                .memory_type_index(memory_type_index)
                .push_next(&mut export_info)
                .push_next(&mut dedicated_info);
            // SAFETY: the selected memory type is advertised for this image and the pNext chain
            // requests a dedicated exportable allocation owned by this exact device.
            memory = unsafe { device.raw().allocate_memory(&allocation_info, None) }.map_err(
                |result| format!("failed to allocate Vulkan PRIME image memory: {result:?}"),
            )?;
            let bind = vk::BindImageMemoryInfo::default()
                .image(image)
                .memory(memory)
                .memory_offset(0);
            // SAFETY: image and memory are live, compatible, and dedicated to one another.
            unsafe { device.raw().bind_image_memory2(&[bind]) }.map_err(|result| {
                format!("failed to bind Vulkan PRIME image memory: {result:?}")
            })?;

            let modifier_loader = ash::ext::image_drm_format_modifier::Device::new(
                device.instance().raw(),
                device.raw(),
            );
            let mut modifier_properties = vk::ImageDrmFormatModifierPropertiesEXT::default();
            // SAFETY: the extension was required at logical-device creation and `image` is live.
            unsafe {
                modifier_loader
                    .get_image_drm_format_modifier_properties(image, &mut modifier_properties)
            }
            .map_err(|result| format!("failed to query Vulkan PRIME image modifier: {result:?}"))?;
            if modifier_properties.drm_format_modifier != modifier {
                return Err("Vulkan PRIME image changed negotiated modifier".into());
            }

            // DRM-modifier images permit vkGetImageSubresourceLayout for one memory plane.
            let layout = unsafe {
                device.raw().get_image_subresource_layout(
                    image,
                    vk::ImageSubresource::default()
                        .aspect_mask(vk::ImageAspectFlags::MEMORY_PLANE_0_EXT)
                        .mip_level(0)
                        .array_layer(0),
                )
            };
            let pitch = u32::try_from(layout.row_pitch)
                .map_err(|_| "Vulkan PRIME row pitch exceeds u32".to_string())?;
            if pitch == 0 {
                return Err("Vulkan PRIME image reported a zero row pitch".to_string());
            }

            let memory_fd_loader =
                ash::khr::external_memory_fd::Device::new(device.instance().raw(), device.raw());
            let fd_info = vk::MemoryGetFdInfoKHR::default()
                .memory(memory)
                .handle_type(vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT);
            // SAFETY: this exports one new owned descriptor for the live exportable allocation.
            let raw_fd = unsafe { memory_fd_loader.get_memory_fd(&fd_info) }.map_err(|result| {
                format!("failed to export Vulkan PRIME DMA-BUF fd: {result:?}")
            })?;
            if raw_fd < 0 {
                return Err("Vulkan returned an invalid PRIME DMA-BUF fd".to_string());
            }
            // SAFETY: successful vkGetMemoryFdKHR transfers one new owned descriptor to us.
            let fd = unsafe { OwnedFd::from_raw_fd(raw_fd) };
            let fd_allocation_size = dmabuf_allocation_size(fd.as_raw_fd()).map_err(|error| {
                format!("failed to query exported Vulkan PRIME DMA-BUF allocation size: {error}")
            })?;
            validate_exported_allocation_size(requirements.size, fd_allocation_size)?;

            Ok(Self {
                device: Arc::clone(&device),
                image,
                memory,
                fd,
                fd_allocation_size,
                plane: ExportedPlane {
                    offset: layout.offset,
                    pitch,
                },
                dimensions,
            })
        })();

        if result.is_err() {
            // SAFETY: no borrowed surface exists yet. Destroy the image before its bound memory.
            unsafe {
                device.raw().destroy_image(image, None);
                if memory != vk::DeviceMemory::null() {
                    device.raw().free_memory(memory, None);
                }
            }
        }
        result
    }

    pub fn image(&self) -> vk::Image {
        self.image
    }

    pub fn fd(&self) -> i32 {
        self.fd.as_raw_fd()
    }

    pub fn fd_allocation_size(&self) -> u64 {
        self.fd_allocation_size
    }

    pub fn plane(&self) -> ExportedPlane {
        self.plane
    }

    pub fn dimensions(&self) -> (u32, u32) {
        self.dimensions
    }
}

impl Drop for ExportedDmaBufImage {
    fn drop(&mut self) {
        // SAFETY: callers drop borrowed Ganesh surfaces before this allocation owner. Vulkan
        // requires image destruction before freeing its bound memory.
        unsafe {
            self.device.raw().destroy_image(self.image, None);
            self.device.raw().free_memory(self.memory, None);
        }
    }
}

/// One layout per producer, not a new negotiation per frame.
#[derive(Clone, Copy)]
pub(crate) struct ExportLayout {
    dimensions: (u32, u32),
    pub modifier: u64,
}
impl ExportLayout {
    pub fn linear(self) -> bool {
        self.modifier == DRM_FORMAT_MOD_LINEAR
    }
}

pub(crate) fn negotiate(
    device: &VulkanDevice,
    dimensions: (u32, u32),
    accepts: impl Fn(u64) -> bool,
) -> Result<Option<ExportLayout>, String> {
    if dimensions.0 == 0 || dimensions.1 == 0 {
        return Err("Vulkan PRIME dimensions must be non-zero".into());
    }
    let layouts = modifier_properties(device, PRIME_RGBA_FORMAT)?;
    let selected = select(&layouts, accepts, |m| exportable(device, dimensions, m))?;
    Ok(selected.map(|modifier| ExportLayout {
        dimensions,
        modifier,
    }))
}

pub(crate) fn modifier_properties(
    device: &VulkanDevice,
    format: vk::Format,
) -> Result<Vec<vk::DrmFormatModifierPropertiesEXT>, String> {
    let mut count = vk::DrmFormatModifierPropertiesListEXT::default();
    let mut properties = vk::FormatProperties2::default().push_next(&mut count);
    // SAFETY: output storage and pNext chain remain valid for the call.
    unsafe {
        device
            .instance()
            .raw()
            .get_physical_device_format_properties2(
                device.physical_device(),
                format,
                &mut properties,
            )
    };
    if count.drm_format_modifier_count > 4096 {
        return Err("invalid Vulkan modifier count".into());
    }
    let mut modifiers = vec![
        vk::DrmFormatModifierPropertiesEXT::default();
        count.drm_format_modifier_count as usize
    ];
    let mut list = vk::DrmFormatModifierPropertiesListEXT::default()
        .drm_format_modifier_properties(&mut modifiers);
    let mut properties = vk::FormatProperties2::default().push_next(&mut list);
    // SAFETY: the allocated modifier slice remains valid for the call.
    unsafe {
        device
            .instance()
            .raw()
            .get_physical_device_format_properties2(
                device.physical_device(),
                format,
                &mut properties,
            )
    };
    let written = list.drm_format_modifier_count as usize;
    modifiers.truncate(written);
    Ok(modifiers)
}

fn required_features() -> vk::FormatFeatureFlags {
    vk::FormatFeatureFlags::COLOR_ATTACHMENT
        | vk::FormatFeatureFlags::COLOR_ATTACHMENT_BLEND
        | vk::FormatFeatureFlags::TRANSFER_SRC
        | vk::FormatFeatureFlags::TRANSFER_DST
        | vk::FormatFeatureFlags::SAMPLED_IMAGE
}

fn select(
    layouts: &[vk::DrmFormatModifierPropertiesEXT],
    accepts: impl Fn(u64) -> bool,
    exportable: impl Fn(u64) -> Result<bool, String>,
) -> Result<Option<u64>, String> {
    // Never discard an auxiliary compression plane. Prefer a shared native
    // layout in driver order before considering explicitly accepted linear.
    for linear in [false, true] {
        for p in layouts {
            let m = p.drm_format_modifier;
            if (m == DRM_FORMAT_MOD_LINEAR) == linear
                && p.drm_format_modifier_plane_count == 1
                && p.drm_format_modifier_tiling_features
                    .contains(required_features())
                && accepts(m)
                && exportable(m)?
            {
                return Ok(Some(m));
            }
        }
    }
    Ok(None)
}

fn exportable(
    device: &VulkanDevice,
    dimensions: (u32, u32),
    modifier: u64,
) -> Result<bool, String> {
    let mut modifier_info = vk::PhysicalDeviceImageDrmFormatModifierInfoEXT::default()
        .drm_format_modifier(modifier)
        .sharing_mode(vk::SharingMode::EXCLUSIVE);
    let mut external_info = vk::PhysicalDeviceExternalImageFormatInfo::default()
        .handle_type(vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT);
    let format_info = vk::PhysicalDeviceImageFormatInfo2::default()
        .format(PRIME_RGBA_FORMAT)
        .ty(vk::ImageType::TYPE_2D)
        .tiling(vk::ImageTiling::DRM_FORMAT_MODIFIER_EXT)
        .usage(EXPORTED_PRIME_IMAGE_USAGE)
        .flags(vk::ImageCreateFlags::empty())
        .push_next(&mut modifier_info)
        .push_next(&mut external_info);
    let mut external_properties = vk::ExternalImageFormatProperties::default();
    let mut image_properties =
        vk::ImageFormatProperties2::default().push_next(&mut external_properties);
    // SAFETY: all input and output pNext storage remains valid for the query.
    match unsafe {
        device
            .instance()
            .raw()
            .get_physical_device_image_format_properties2(
                device.physical_device(),
                &format_info,
                &mut image_properties,
            )
    } {
        Ok(()) => (),
        Err(vk::Result::ERROR_FORMAT_NOT_SUPPORTED) => return Ok(false),
        Err(e) => return Err(format!("DMA-BUF query failed: {e:?}")),
    }
    let props = image_properties.image_format_properties;
    if dimensions.0 > props.max_extent.width
        || dimensions.1 > props.max_extent.height
        || !props.sample_counts.contains(vk::SampleCountFlags::TYPE_1)
    {
        return Ok(false);
    }
    let external = external_properties.external_memory_properties;
    Ok(external
        .external_memory_features
        .contains(vk::ExternalMemoryFeatureFlags::EXPORTABLE)
        && external
            .compatible_handle_types
            .contains(vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT))
}

fn validate_exported_allocation_size(
    vulkan_requirement: u64,
    fd_allocation_size: u64,
) -> Result<(), String> {
    if fd_allocation_size < vulkan_requirement {
        return Err(format!(
            "exported Vulkan PRIME DMA-BUF allocation size {fd_allocation_size} is smaller than Vulkan image requirement {vulkan_requirement}"
        ));
    }
    Ok(())
}

fn select_memory_type(device: &Arc<VulkanDevice>, bits: u32, linear: bool) -> Result<u32, String> {
    let properties = unsafe {
        device
            .instance()
            .raw()
            .get_physical_device_memory_properties(device.physical_device())
    };
    let host = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
    properties.memory_types[..usize::try_from(properties.memory_type_count).unwrap_or(0)]
        .iter()
        .enumerate()
        .filter(|(index, _)| bits & (1_u32 << index) != 0)
        .min_by_key(|(_, m)| {
            (
                linear && !m.property_flags.contains(host),
                !m.property_flags
                    .contains(vk::MemoryPropertyFlags::DEVICE_LOCAL),
            )
        })
        .map(|(index, _)| index as u32)
        .ok_or_else(|| "Vulkan PRIME image has no compatible memory type".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefer_shared_single_plane_native_layout_and_never_infer_linear() {
        let layout = |m, planes, features| vk::DrmFormatModifierPropertiesEXT {
            drm_format_modifier: m,
            drm_format_modifier_plane_count: planes,
            drm_format_modifier_tiling_features: features,
        };
        let features = required_features();
        let native = 0x8200_0000_28a0_1f04;
        let layouts = [
            layout(0, 1, features),
            layout(1, 2, features),
            layout(
                2,
                1,
                features & !vk::FormatFeatureFlags::COLOR_ATTACHMENT_BLEND,
            ),
            layout(3, 1, features),
            layout(native, 1, features),
        ];
        let choose =
            |accepted: &[u64]| select(&layouts, |m| accepted.contains(&m), |m| Ok(m != 3)).unwrap();
        assert_eq!(choose(&[0, 1, 2, 3, native]), Some(native));
        assert_eq!(choose(&[native]), Some(native));
        assert_eq!(choose(&[0]), Some(0));
        assert_eq!(choose(&[1, 2, 3, 4, 0]), Some(0));
        assert_eq!(choose(&[1, 2, 3, 4]), None);
        assert_eq!(choose(&[]), None);
        assert!(select(&layouts, |_| true, |_| Err("device lost".into())).is_err());
    }

    #[test]
    fn exported_fd_allocation_may_include_alignment_tail() {
        validate_exported_allocation_size(1_075_200, 1_075_200)
            .expect("an exact fd-backed allocation is valid");
        validate_exported_allocation_size(1_075_200, 1_077_248)
            .expect("an fd-backed alignment tail is valid");
    }

    #[test]
    fn exported_fd_allocation_cannot_be_shorter_than_vulkan_requirement() {
        assert!(validate_exported_allocation_size(1_075_200, 0).is_err());
        assert!(validate_exported_allocation_size(1_075_200, 1_075_199).is_err());
    }
}
