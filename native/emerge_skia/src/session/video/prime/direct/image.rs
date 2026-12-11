//! Borrow the producer allocation as a borrowed sampled texture. Ganesh's mutable
//! texture state carries external ownership into the first sampling barrier.
use super::super::layout::{Acquired, NV12};
use super::contract::{Recipe, USAGE};
use crate::vk_window::{device::VulkanDevice, raw, ycbcr::skia_ycbcr_info};
use ash::vk;
use skia_safe::{
    AlphaType, ColorSpace, ColorType, Image,
    gpu::{self, vk as sk},
};
use std::{
    os::fd::{AsRawFd, IntoRawFd},
    sync::Arc,
};

pub(super) struct Allocation {
    dev: Arc<VulkanDevice>,
    image: vk::Image,
    mem: vk::DeviceMemory,
}
impl Drop for Allocation {
    fn drop(&mut self) {
        unsafe {
            self.dev.raw().destroy_image(self.image, None);
            self.dev.raw().free_memory(self.mem, None)
        }
    }
}
pub(super) struct Source {
    pub texture: gpu::BackendTexture,
    pub image: Image,
    pub crop: skia_safe::Rect,
    pub filter: Option<skia_safe::ColorFilter>,
    pub external: u32,
    _alloc: Allocation,
}
impl Source {
    pub fn bind(
        dev: &Arc<VulkanDevice>,
        ctx: &mut gpu::DirectContext,
        p: &Acquired,
        recipe: Recipe,
    ) -> Result<Self, String> {
        let err = |e| format!("DMA-BUF sampled image: {e:?}");
        let nv = p.fourcc == NV12;
        let sf = if nv {
            sk::Format::G8_B8R8_2PLANE_420_UNORM
        } else {
            sk::Format::R8G8B8A8_UNORM
        };
        let inst = dev.instance().raw();
        let handle = vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT;
        let planes = |off: i32, pitch: i32| {
            vk::SubresourceLayout::default()
                .offset(off as u64)
                .row_pitch(pitch as u64)
        };
        let layouts = [
            planes(p.offset, p.pitch),
            p.chroma
                .map(|c| planes(c.offset, c.pitch))
                .unwrap_or_default(),
        ];
        let layouts = &layouts[..1 + usize::from(nv)];
        let mut modifier = vk::ImageDrmFormatModifierExplicitCreateInfoEXT::default()
            .drm_format_modifier(p.modifier)
            .plane_layouts(layouts);
        let mut ext = vk::ExternalMemoryImageCreateInfo::default().handle_types(handle);
        let ci = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(recipe.format)
            .extent(vk::Extent3D {
                width: p.width as u32,
                height: p.height as u32,
                depth: 1,
            })
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::DRM_FORMAT_MODIFIER_EXT)
            .usage(USAGE)
            .push_next(&mut modifier)
            .push_next(&mut ext);
        let device = dev.raw();
        let mut alloc = Allocation {
            dev: dev.clone(),
            image: unsafe { device.create_image(&ci, None) }.map_err(err)?,
            mem: vk::DeviceMemory::null(),
        };
        let req = unsafe { device.get_image_memory_requirements(alloc.image) };
        if req.size > p.source_size as u64 {
            return Err("DMA-BUF too small for sampled image".into());
        }
        let mut prop = vk::MemoryFdPropertiesKHR::default();
        unsafe {
            ash::khr::external_memory_fd::Device::new(inst, device).get_memory_fd_properties(
                handle,
                p.fd.as_raw_fd(),
                &mut prop,
            )
        }
        .map_err(err)?;
        let types = req.memory_type_bits & prop.memory_type_bits;
        if types == 0 {
            return Err("no compatible sampled DMA-BUF memory".into());
        }
        let fd = p.fd.try_clone().map_err(|e| e.to_string())?;
        let mut import = vk::ImportMemoryFdInfoKHR::default()
            .handle_type(handle)
            .fd(fd.as_raw_fd());
        let mut ded = vk::MemoryDedicatedAllocateInfo::default().image(alloc.image);
        alloc.mem = unsafe {
            device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(p.source_size as u64)
                    .memory_type_index(types.trailing_zeros())
                    .push_next(&mut import)
                    .push_next(&mut ded),
                None,
            )
        }
        .map_err(err)?;
        let _ = fd.into_raw_fd();
        unsafe { device.bind_image_memory(alloc.image, alloc.mem, 0) }.map_err(err)?;
        let yc = Recipe::conversion(p).map(|c| skia_ycbcr_info(c, recipe.features));
        let external = if nv {
            vk::QUEUE_FAMILY_FOREIGN_EXT
        } else {
            vk::QUEUE_FAMILY_EXTERNAL
        };
        let mut info = unsafe {
            sk::ImageInfo::new(
                raw::image_to_skia(alloc.image),
                sk::Alloc::default(),
                sk::ImageTiling::DRM_FORMAT_MODIFIER_EXT,
                sk::ImageLayout::GENERAL,
                sf,
                1,
                Some(external),
                yc,
                Some(gpu::Protected::No),
                Some(sk::SharingMode::EXCLUSIVE),
            )
        };
        info.image_usage_flags = USAGE.as_raw();
        info.sample_count = 1;
        let texture =
            unsafe { gpu::backend_textures::make_vk((p.width, p.height), &info, "video DMA-BUF") };
        static TRANSFER: std::sync::OnceLock<Option<skia_safe::ColorFilter>> =
            std::sync::OnceLock::new();
        let filter = if nv {
            let f = TRANSFER.get_or_init(|| {
                let lut =
                    std::array::from_fn(|i| super::super::layout::bt709_to_srgb(i as f32 / 255.));
                skia_safe::color_filters::table_argb(None, &lut, &lut, &lut)
            });
            Some(f.clone().ok_or("GPU video transfer filter unavailable")?)
        } else {
            None
        };
        let alpha = match p.alpha {
            video_interop::AlphaMode::Opaque => AlphaType::Opaque,
            video_interop::AlphaMode::Premultiplied => AlphaType::Premul,
            _ => return Err("unsupported sampled alpha mode".into()),
        };
        let image = gpu::images::borrow_texture_from(
            ctx,
            &texture,
            gpu::SurfaceOrigin::TopLeft,
            if nv {
                ColorType::RGB888x
            } else {
                ColorType::RGBA8888
            },
            alpha,
            None,
        )
        .ok_or("cannot wrap sampled DMA-BUF for Ganesh")?;
        let r = &p.crop;
        Ok(Self {
            texture,
            filter,
            image,
            crop: skia_safe::Rect::from_xywh(
                r.x as f32,
                r.y as f32,
                r.width as f32,
                r.height as f32,
            ),
            external,
            _alloc: alloc,
        })
    }
    pub fn retain(&self, ctx: &mut gpu::DirectContext) -> Result<skia_safe::Surface, String> {
        let size = (self.crop.width() as i32, self.crop.height() as i32);
        let mut s = gpu::surfaces::render_target(
            ctx,
            gpu::Budgeted::No,
            &skia_safe::ImageInfo::new(
                size,
                ColorType::RGBA8888,
                AlphaType::Premul,
                ColorSpace::new_srgb(),
            ),
            None,
            gpu::SurfaceOrigin::TopLeft,
            None,
            false,
            None,
        )
        .ok_or("cannot reserve GPU video retention target")?;
        let mut paint = skia_safe::Paint::default();
        paint
            .set_blend_mode(skia_safe::BlendMode::Src)
            .set_color_filter(self.filter.clone());
        s.canvas().draw_image_rect_with_sampling_options(
            &self.image,
            Some((&self.crop, skia_safe::canvas::SrcRectConstraint::Strict)),
            skia_safe::Rect::from_wh(self.crop.width(), self.crop.height()),
            skia_safe::SamplingOptions::from(skia_safe::FilterMode::Linear),
            &paint,
        );
        ctx.flush_surface(&mut s)
            .map_err(|e| format!("GPU retention flush: {e:?}"))?;
        Ok(s)
    }
    pub fn return_ownership(&self, ctx: &mut gpu::DirectContext) -> bool {
        let state = sk::mutable_texture_states::new_vulkan(sk::ImageLayout::GENERAL, self.external);
        ctx.set_backend_texture_state(&self.texture, &state)
    }
}
