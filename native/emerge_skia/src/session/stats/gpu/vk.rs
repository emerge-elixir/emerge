//! Ganesh owns its command buffers. Put two pre-recorded markers on its exact
//! queue, around flush and submission, not around scene recording or the WSI copy.
//! Ganesh may submit DURING flush, notably for a manual MSAA resolve.
//! Like GL elapsed queries, this interval can include idle gaps between commands.
use super::*;
use crate::vk_window::device::VulkanDevice;
use ash::vk;

struct Vk {
    dev: Arc<VulkanDevice>,
    queue: vk::Queue,
    pool: vk::CommandPool,
    queries: vk::QueryPool,
    commands: Vec<vk::CommandBuffer>,
    fences: [vk::Fence; SLOTS],
    busy: [bool; SLOTS],
    bits: u32,
    period: f32,
}
fn elapsed([a, b]: [u64; 2], bits: u32, period: f32) -> Duration {
    let ticks = b.wrapping_sub(a) & (u64::MAX >> (64 - bits));
    Duration::from_nanos((ticks as f64 * f64::from(period)).round() as u64)
}
impl Vk {
    fn new(dev: &Arc<VulkanDevice>, queue: vk::Queue, family: u32) -> Option<Self> {
        let d = dev.raw();
        let instance = dev.instance().raw();
        let physical = dev.physical_device();
        // SAFETY: queue and family come from this live device, and only its
        // drawing owner records, submits, polls or destroys the bank.
        unsafe {
            let bits = instance
                .get_physical_device_queue_family_properties(physical)
                .get(family as usize)?
                .timestamp_valid_bits;
            let period = instance
                .get_physical_device_properties(physical)
                .limits
                .timestamp_period;
            if !(1..=64).contains(&bits) || !period.is_finite() || period <= 0. {
                return None;
            }
            let pool = d
                .create_command_pool(
                    &vk::CommandPoolCreateInfo::default().queue_family_index(family),
                    None,
                )
                .ok()?;
            let mut q = Self {
                dev: dev.clone(),
                queue,
                pool,
                queries: vk::QueryPool::null(),
                commands: Vec::new(),
                fences: [vk::Fence::null(); SLOTS],
                busy: [false; SLOTS],
                bits,
                period,
            };
            let count = (2 * SLOTS) as u32;
            q.queries = d
                .create_query_pool(
                    &vk::QueryPoolCreateInfo::default()
                        .query_type(vk::QueryType::TIMESTAMP)
                        .query_count(count),
                    None,
                )
                .ok()?;
            q.commands = d
                .allocate_command_buffers(
                    &vk::CommandBufferAllocateInfo::default()
                        .command_pool(pool)
                        .level(vk::CommandBufferLevel::PRIMARY)
                        .command_buffer_count(count),
                )
                .ok()?;
            for (i, pair) in q.commands.as_chunks::<2>().0.iter().enumerate() {
                q.fences[i] = d.create_fence(&vk::FenceCreateInfo::default(), None).ok()?;
                let base = (2 * i) as u32;
                for (offset, &cmd) in pair.iter().enumerate() {
                    d.begin_command_buffer(cmd, &vk::CommandBufferBeginInfo::default())
                        .ok()?;
                    if offset == 0 {
                        d.cmd_reset_query_pool(cmd, q.queries, base, 2);
                    }
                    d.cmd_write_timestamp(
                        cmd,
                        vk::PipelineStageFlags::BOTTOM_OF_PIPE,
                        q.queries,
                        base + offset as u32,
                    );
                    if offset == 0 {
                        // The measured work may not race ahead of the start marker.
                        d.cmd_pipeline_barrier(
                            cmd,
                            vk::PipelineStageFlags::ALL_COMMANDS,
                            vk::PipelineStageFlags::ALL_COMMANDS,
                            vk::DependencyFlags::empty(),
                            &[],
                            &[],
                            &[],
                        );
                    }
                    d.end_command_buffer(cmd).ok()?;
                }
            }
            Some(q)
        }
    }
    fn marker(&self, index: usize, fence: vk::Fence) -> bool {
        let info =
            vk::SubmitInfo::default().command_buffers(std::slice::from_ref(&self.commands[index]));
        unsafe { self.dev.raw().queue_submit(self.queue, &[info], fence) }.is_ok()
    }
}
impl Queries for Vk {
    fn begin(&mut self, i: usize) -> bool {
        self.busy[i] = self.marker(2 * i, vk::Fence::null());
        self.busy[i]
    }
    fn end(&mut self, i: usize) -> bool {
        self.marker(2 * i + 1, self.fences[i])
    }
    fn read(&mut self, i: usize) -> Result<Option<Duration>, ()> {
        let d = self.dev.raw();
        // Availability alone may still describe the previous use, before
        // the GPU executes the reset. A signalled fence retires both buffers.
        unsafe {
            if !d.get_fence_status(self.fences[i]).map_err(|_| ())? {
                return Ok(None);
            }
            self.busy[i] = false;
            let mut values = [0u64; 2];
            d.get_query_pool_results(
                self.queries,
                (2 * i) as u32,
                &mut values,
                vk::QueryResultFlags::TYPE_64,
            )
            .map_err(|_| ())?;
            d.reset_fences(&[self.fences[i]]).map_err(|_| ())?;
            Ok(Some(elapsed(values, self.bits, self.period)))
        }
    }
}
impl Drop for Vk {
    fn drop(&mut self) {
        let d = self.dev.raw();
        // Only on interrupted teardown. Never free a partially submitted
        // pair if retirement cannot be proven. No device-wide wait.
        unsafe {
            if self.busy.contains(&true) && !self.dev.is_device_lost() {
                match d.queue_wait_idle(self.queue) {
                    Ok(()) => {}
                    Err(vk::Result::ERROR_DEVICE_LOST) => self.dev.mark_device_lost(),
                    Err(_) => {
                        std::mem::forget(self.dev.clone());
                        return;
                    }
                }
            }
            d.destroy_command_pool(self.pool, None);
            d.destroy_query_pool(self.queries, None);
            for fence in self.fences {
                d.destroy_fence(fence, None);
            }
        }
    }
}
pub(in crate::session) struct VkTimer(Timer<Vk>);
impl VkTimer {
    pub(in crate::session) fn disabled() -> Self {
        Self(Timer(None))
    }
    pub(in crate::session) fn new(
        stats: &Collector,
        dev: &Arc<VulkanDevice>,
        queue: vk::Queue,
        family: u32,
    ) -> Self {
        Self(Timer::new(stats, || Vk::new(dev, queue, family)))
    }
    pub(in crate::session) fn primary(stats: &Collector, dev: &Arc<VulkanDevice>) -> Self {
        Self::new(stats, dev, dev.queue(), dev.queue_family_index())
    }
    pub(in crate::session) fn poll(&mut self) -> Option<Instant> {
        self.0.poll()
    }
    pub(in crate::session) fn flush<T>(&mut self, work: impl FnOnce(bool) -> T) -> T {
        self.0.measure(work)
    }
}
#[cfg(test)]
#[test]
fn timestamp_delta_uses_only_valid_device_bits_and_the_fractional_period() {
    assert_eq!(elapsed([0xffff_ffff, 3], 32, 2.5), Duration::from_nanos(10));
    assert_eq!(elapsed([u64::MAX, 1], 64, 10.), Duration::from_nanos(20));
    assert_eq!(elapsed([1, 0x100000005], 32, 0.5), Duration::from_nanos(2));
}
