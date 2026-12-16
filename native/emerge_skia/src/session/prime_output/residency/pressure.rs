//! VK_EXT_memory_budget is a veto, not permission to increase the cap.
//! Even the entire shared pool must fit within 1/16 of spare headroom.
//! This deliberately overcounts pending growth rather than giving each
//! renderer a separate allowance based on the same heap sample.
use super::{MIB, SHARED};
use crate::vk_window::device::VulkanDevice;
use ash::vk;
use std::time::{Duration, Instant};

#[derive(Default, Debug)]
struct Gate {
    stopped: bool,
    recovery: u8,
}
impl Gate {
    fn update(&mut self, spare: Option<usize>) {
        match spare {
            Some(n) if n < 16 * SHARED => self.stopped = true,
            Some(n) if n >= 32 * SHARED && self.stopped => {
                self.recovery += 1;
                if self.recovery < 3 {
                    return;
                }
                self.stopped = false;
            }
            _ => {}
        }
        // Missing and marginal samples never reopen a closed gate.
        self.recovery = 0;
    }
}
#[derive(Debug)]
pub(super) struct Monitor {
    heap: usize,
    reserve: usize,
    last: Option<Instant>,
    samples: usize,
    spare: Option<usize>,
    gate: Gate,
}
impl Monitor {
    pub fn new(dev: &VulkanDevice, target: usize) -> Option<Self> {
        let instance = dev.instance();
        if instance.api_version() < vk::API_VERSION_1_1
            || dev.physical_device_api() < vk::API_VERSION_1_1
        {
            return None;
        }
        let pd = dev.physical_device();
        // SAFETY: this is the live physical device selected by this instance.
        // Only query support; do not require or enable a new device extension.
        let exts = unsafe { instance.raw().enumerate_device_extension_properties(pd) }.ok()?;
        if !exts
            .iter()
            .any(|e| e.extension_name_as_c_str().ok() == Some(ash::ext::memory_budget::NAME))
        {
            return None;
        }
        // SAFETY: same selected physical device and instance as above.
        let props = unsafe { instance.raw().get_physical_device_memory_properties(pd) };
        let mut local = props
            .memory_heaps_as_slice()
            .iter()
            .enumerate()
            .filter(|(_, h)| h.flags.contains(vk::MemoryHeapFlags::DEVICE_LOCAL));
        let heap = local.next()?.0;
        if local.next().is_some() {
            return None;
        }
        Some(Self {
            heap,
            reserve: (64 * MIB).max(target.saturating_mul(4)),
            last: None,
            samples: 0,
            spare: None,
            gate: Gate::default(),
        })
    }
    pub fn blocked(&mut self, dev: &VulkanDevice) -> bool {
        let now = Instant::now();
        if self
            .last
            .is_none_or(|t| now.duration_since(t) >= Duration::from_millis(100))
        {
            let mut budget = vk::PhysicalDeviceMemoryBudgetPropertiesEXT::default();
            let mut props = vk::PhysicalDeviceMemoryProperties2::default().push_next(&mut budget);
            // SAFETY: Monitor belongs to this producer, checked properties2
            // and extension availability, and owns the chained output here.
            unsafe {
                dev.instance()
                    .raw()
                    .get_physical_device_memory_properties2(dev.physical_device(), &mut props)
            };
            self.samples += 1;
            self.last = Some(now);
            self.spare = usize::try_from(
                budget.heap_budget[self.heap].saturating_sub(budget.heap_usage[self.heap]),
            )
            .ok()
            .map(|n| n.saturating_sub(self.reserve));
            self.gate.update(self.spare);
        }
        self.gate.stopped
    }
}

#[test]
fn pressure_needs_three_consecutive_high_samples_to_reopen() {
    let mut g = Gate::default();
    g.update(None);
    assert!(!g.stopped);
    for n in [
        Some(0),
        Some(32 * SHARED),
        None,
        Some(40 * SHARED),
        Some(17 * SHARED),
        Some(32 * SHARED),
        Some(32 * SHARED),
    ] {
        g.update(n);
        assert!(g.stopped);
    }
    g.update(Some(32 * SHARED));
    assert!(!g.stopped);
}
