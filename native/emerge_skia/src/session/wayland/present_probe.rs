//! Opt-in measurement build only. A receipt labels one actual wl_shm commit;
//! it never drives the selector, install, endpoint acknowledgement or cadence.
use super::*;
use wayland_client::{Dispatch, globals::GlobalList};
use wayland_protocols::wp::presentation_time::client::{
    wp_presentation::WpPresentation,
    wp_presentation_feedback::{Event, WpPresentationFeedback},
};

pub(super) struct Probe(Option<WpPresentation>);
impl Probe {
    pub(super) fn bind(globals: &GlobalList, q: &QueueHandle<WindowApp>) -> Result<Self, String> {
        if std::env::var_os("EMERGE_PRESENTATION_PROBE").is_none() {
            return Ok(Self(None));
        }
        Ok(Self(Some(globals.bind(q, 1..=1, ()).map_err(err)?)))
    }
    pub(super) fn commit(
        &self,
        q: &QueueHandle<WindowApp>,
        surface: &wl_surface::WlSurface,
        b: &tree_actor::Bundle,
    ) {
        if let Some(p) = &self.0 {
            eprintln!(
                "PRESENT commit {} {} {} {} {} {}",
                b.id.serial,
                b.id.generation,
                b.revision,
                b.sample.map_or(0, |t| t.opportunity_id),
                b.view.size.0,
                b.view.size.1
            );
            p.feedback(surface, q, b.id.serial);
        }
    }
}
wayland_client::delegate_noop!(WindowApp: ignore WpPresentation);
impl Dispatch<WpPresentationFeedback, u64> for WindowApp {
    fn event(
        _: &mut Self,
        _: &WpPresentationFeedback,
        event: Event,
        id: &u64,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            Event::SyncOutput { output } => {
                eprintln!("PRESENT output {id} {}", output.id().protocol_id())
            }
            Event::Presented {
                tv_sec_hi,
                tv_sec_lo,
                tv_nsec,
                refresh,
                seq_hi,
                seq_lo,
                flags,
            } => {
                let join = |hi, lo| u64::from(hi) << 32 | u64::from(lo);
                eprintln!(
                    "PRESENT shown {id} {} {tv_nsec} {refresh} {} {}",
                    join(tv_sec_hi, tv_sec_lo),
                    join(seq_hi, seq_lo),
                    u32::from(flags)
                );
            }
            Event::Discarded => eprintln!("PRESENT discarded {id}"),
            _ => (),
        }
    }
}
