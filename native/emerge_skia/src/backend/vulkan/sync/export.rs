use super::VulkanDevice;
use ash::vk;
use std::{
    os::fd::{FromRawFd, OwnedFd},
    sync::Arc,
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ExportPayloadState {
    ReadyForSignal,
    SignalPendingExport,
}

fn begin_export_payload_signal(
    state: ExportPayloadState,
) -> Result<ExportPayloadState, &'static str> {
    match state {
        ExportPayloadState::ReadyForSignal => Ok(ExportPayloadState::SignalPendingExport),
        ExportPayloadState::SignalPendingExport => {
            Err("Vulkan SYNC_FD semaphore payload was not exported before reuse")
        }
    }
}

fn finish_export_payload(state: ExportPayloadState) -> Result<ExportPayloadState, &'static str> {
    match state {
        ExportPayloadState::SignalPendingExport => Ok(ExportPayloadState::ReadyForSignal),
        ExportPayloadState::ReadyForSignal => {
            Err("Vulkan semaphore has no submitted payload to export")
        }
    }
}

pub struct ExportableSyncFdSemaphore {
    device: Arc<VulkanDevice>,
    semaphore: vk::Semaphore,
    state: ExportPayloadState,
}

impl ExportableSyncFdSemaphore {
    pub fn new(device: Arc<VulkanDevice>) -> Result<Self, String> {
        validate_sync_fd_export(&device)?;
        let mut export_info = vk::ExportSemaphoreCreateInfo::default()
            .handle_types(vk::ExternalSemaphoreHandleTypeFlags::SYNC_FD);
        let create_info = vk::SemaphoreCreateInfo::default().push_next(&mut export_info);
        // SAFETY: the export create-info remains live for the call and the returned semaphore is
        // destroyed by this owner.
        let semaphore =
            unsafe { device.raw().create_semaphore(&create_info, None) }.map_err(|result| {
                format!("failed to create exportable Vulkan semaphore: {result:?}")
            })?;
        Ok(Self {
            device,
            semaphore,
            state: ExportPayloadState::ReadyForSignal,
        })
    }

    /// Reserves the semaphore's next binary payload for exactly one queue submission.
    pub fn begin_signal(&mut self) -> Result<vk::Semaphore, String> {
        self.state = begin_export_payload_signal(self.state).map_err(str::to_string)?;
        Ok(self.semaphore)
    }

    /// Exports and consumes the submitted binary payload exactly once. Successful SYNC_FD export
    /// resets the semaphore to its reusable unsignaled state.
    pub fn export_submitted_sync_fd(&mut self) -> Result<OwnedFd, String> {
        let next_state = finish_export_payload(self.state).map_err(str::to_string)?;
        let loader = ash::khr::external_semaphore_fd::Device::new(
            self.device.instance().raw(),
            self.device.raw(),
        );
        let info = vk::SemaphoreGetFdInfoKHR::default()
            .semaphore(self.semaphore)
            .handle_type(vk::ExternalSemaphoreHandleTypeFlags::SYNC_FD);
        // SAFETY: this semaphore was created exportable and has one pending signal operation. A
        // successful SYNC_FD export transfers a new owned descriptor and consumes the payload.
        let raw_fd = match unsafe { loader.get_semaphore_fd(&info) } {
            Ok(fd) => fd,
            Err(vk::Result::ERROR_DEVICE_LOST) => {
                self.device.mark_device_lost();
                return Err("Vulkan device lost while exporting render SYNC_FD".to_string());
            }
            Err(result) => {
                return Err(format!(
                    "failed to export Vulkan render SYNC_FD: {result:?}"
                ));
            }
        };
        if raw_fd < 0 {
            return Err("Vulkan returned an invalid render SYNC_FD".to_string());
        }
        self.state = next_state;
        // SAFETY: successful vkGetSemaphoreFdKHR transfers one new owned descriptor to us.
        Ok(unsafe { OwnedFd::from_raw_fd(raw_fd) })
    }
}

impl Drop for ExportableSyncFdSemaphore {
    fn drop(&mut self) {
        // SAFETY: the containing presenter waits for or abandons device work before dropping slot
        // semaphores. Lost-device destruction is explicitly allowed by Vulkan.
        unsafe { self.device.raw().destroy_semaphore(self.semaphore, None) };
    }
}

pub(crate) fn validate_sync_fd_export(device: &Arc<VulkanDevice>) -> Result<(), String> {
    let info = vk::PhysicalDeviceExternalSemaphoreInfo::default()
        .handle_type(vk::ExternalSemaphoreHandleTypeFlags::SYNC_FD);
    let mut properties = vk::ExternalSemaphoreProperties::default();
    // SAFETY: query input and output storage remain valid for the call.
    unsafe {
        device
            .instance()
            .raw()
            .get_physical_device_external_semaphore_properties(
                device.physical_device(),
                &info,
                &mut properties,
            )
    };
    if !properties
        .external_semaphore_features
        .contains(vk::ExternalSemaphoreFeatureFlags::EXPORTABLE)
        || !properties
            .compatible_handle_types
            .contains(vk::ExternalSemaphoreHandleTypeFlags::SYNC_FD)
    {
        return Err("Vulkan device cannot export binary semaphores as SYNC_FD".to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn export_payload_state_requires_one_export_per_signal() {
        let pending =
            begin_export_payload_signal(ExportPayloadState::ReadyForSignal).expect("first signal");
        assert!(begin_export_payload_signal(pending).is_err());
        let ready = finish_export_payload(pending).expect("one export");
        assert!(finish_export_payload(ready).is_err());
        assert_eq!(
            begin_export_payload_signal(ready).expect("next signal"),
            ExportPayloadState::SignalPendingExport
        );
    }
}
