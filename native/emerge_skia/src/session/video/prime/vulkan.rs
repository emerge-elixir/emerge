//! Input, host-visible Vulkan external-memory import. No VkQueue is shared
//! with the presenter and no GPU samples producer memory. Only the snapshot
//! is retained. Non-mappable allocations do not fall back to another device.
#[cfg(feature = "drm")]
use super::Worker;
use super::layout::Acquired;
use crate::vk_window::device::VulkanDevice;
use ash::vk;
use std::os::fd::{AsRawFd, IntoRawFd, OwnedFd};
const HANDLE: vk::ExternalMemoryHandleTypeFlags = vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT;
const USAGE: vk::BufferUsageFlags = vk::BufferUsageFlags::TRANSFER_SRC;
#[cfg(feature = "drm")]
use std::{path::PathBuf, sync::Arc};
#[cfg(feature = "drm")]
impl Worker {
    pub fn vk(dev: Arc<VulkanDevice>, node: PathBuf) -> Option<Self> {
        let query = vk::PhysicalDeviceExternalBufferInfo::default()
            .usage(USAGE)
            .handle_type(HANDLE);
        let mut props = vk::ExternalBufferProperties::default();
        unsafe {
            dev.instance()
                .raw()
                .get_physical_device_external_buffer_properties(
                    dev.physical_device(),
                    &query,
                    &mut props,
                )
        };
        if !props
            .external_memory_properties
            .external_memory_features
            .contains(vk::ExternalMemoryFeatureFlags::IMPORTABLE)
        {
            return None;
        }
        Self::start(move |lane| lane.run(&node, |pixels| read(&dev, pixels)))
    }
}
struct Buffer<'a> {
    device: &'a ash::Device,
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    mapped: bool,
}
impl Drop for Buffer<'_> {
    fn drop(&mut self) {
        unsafe {
            if self.mapped {
                self.device.unmap_memory(self.memory)
            }
            self.device.destroy_buffer(self.buffer, None);
            self.device.free_memory(self.memory, None);
        }
    }
}
fn sync(fd: &OwnedFd, flags: u64) -> Result<(), String> {
    loop {
        if unsafe { libc::ioctl(fd.as_raw_fd(), libc::_IOW::<u64>(b'b'.into(), 0), &flags) } == 0 {
            return Ok(());
        }
        let e = std::io::Error::last_os_error();
        if e.kind() != std::io::ErrorKind::Interrupted {
            return Err(format!("DMA_BUF_IOCTL_SYNC: {e}"));
        }
    }
}
fn vkerr(e: vk::Result) -> String {
    format!("Vulkan DMA-BUF import: {e:?}")
}
pub(super) fn read(dev: &VulkanDevice, p: Acquired) -> Result<Vec<u8>, String> {
    let size = p.source_size as u64;
    let span = if let Some(uv) = p.chroma {
        uv.offset as u64 + (p.height as u64 / 2 - 1) * uv.pitch as u64 + p.width as u64
    } else {
        p.offset as u64 + (p.height as u64 - 1) * p.pitch as u64 + p.width as u64 * 4
    };
    sync(&p.fd, 1)?;
    sync(&p.fd, 5)?; // Reject non-DMA-BUF FDs before passing them to Vulkan.
    let device = dev.raw();
    let instance = dev.instance().raw();
    let mut ext = vk::ExternalMemoryBufferCreateInfo::default().handle_types(HANDLE);
    let info = vk::BufferCreateInfo::default()
        .size(span)
        .usage(USAGE)
        .sharing_mode(vk::SharingMode::EXCLUSIVE)
        .push_next(&mut ext);
    // All Vulkan children are private to this read. No queue work, destruction
    // or host mapping is concurrent on the imported VkDeviceMemory handle.
    let buffer = unsafe { device.create_buffer(&info, None) }.map_err(vkerr)?;
    let mut owner = Buffer {
        device,
        buffer,
        memory: vk::DeviceMemory::null(),
        mapped: false,
    };
    let req = unsafe { device.get_buffer_memory_requirements(buffer) };
    if req.size > size {
        return Err("allocation smaller than Vulkan buffer requirement".into());
    }
    let loader = ash::khr::external_memory_fd::Device::new(instance, device);
    let mut fd_props = vk::MemoryFdPropertiesKHR::default();
    unsafe { loader.get_memory_fd_properties(HANDLE, p.fd.as_raw_fd(), &mut fd_props) }
        .map_err(vkerr)?;
    let props = unsafe { instance.get_physical_device_memory_properties(dev.physical_device()) };
    let bits = req.memory_type_bits & fd_props.memory_type_bits;
    let index = (0..props.memory_type_count)
        .find(|i| {
            bits & (1 << i) != 0
                && props.memory_types[*i as usize].property_flags.contains(
                    vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
                )
        })
        .ok_or("DMA-BUF has no coherent host-visible Vulkan memory type")?;
    let fd = p.fd.try_clone().map_err(|e| e.to_string())?;
    let mut import = vk::ImportMemoryFdInfoKHR::default()
        .handle_type(HANDLE)
        .fd(fd.as_raw_fd());
    let mut dedicated = vk::MemoryDedicatedAllocateInfo::default().buffer(buffer);
    let alloc = vk::MemoryAllocateInfo::default()
        .allocation_size(size)
        .memory_type_index(index)
        .push_next(&mut import)
        .push_next(&mut dedicated);
    owner.memory = unsafe { device.allocate_memory(&alloc, None) }.map_err(vkerr)?;
    let _ = fd.into_raw_fd(); // consumed only by successful Vulkan import
    unsafe { device.bind_buffer_memory(buffer, owner.memory, 0) }.map_err(vkerr)?;
    let map = unsafe { device.map_memory(owner.memory, 0, size, vk::MemoryMapFlags::empty()) }
        .map_err(vkerr)?
        .cast::<u8>();
    owner.mapped = true;
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(p.len)
        .map_err(|_| "cannot allocate video crop")?;
    sync(&p.fd, 1)?; // DMA_BUF_SYNC_START | READ
    let r = &p.crop;
    let bgra = p.fourcc.to_le_bytes()[1] == b'R';
    for y in r.y..r.y + r.height {
        if let Some(uv) = p.chroma {
            for x in r.x..r.x + r.width {
                let yi = p.offset as usize + y as usize * p.pitch as usize + x as usize;
                let ci = uv.offset as usize
                    + (y as usize / 2) * uv.pitch as usize
                    + (x as usize / 2) * 2;
                unsafe {
                    bytes.extend_from_slice(&uv.rgba(*map.add(yi), *map.add(ci), *map.add(ci + 1)));
                }
            }
            continue;
        }
        let start = p.offset as usize + y as usize * p.pitch as usize + r.x as usize * 4;
        // Input::new proves the full coded plane against the probed backing,
        // not just this crop. Do not construct a slice over alignment padding.
        let row = unsafe { std::slice::from_raw_parts(map.add(start), r.width as usize * 4) };
        bytes.extend_from_slice(row);
    }
    sync(&p.fd, 5)?; // DMA_BUF_SYNC_END | READ; last source access has completed
    if p.chroma.is_none() {
        p.finish_rgb(&mut bytes, bgra)
    }
    Ok(bytes)
}
