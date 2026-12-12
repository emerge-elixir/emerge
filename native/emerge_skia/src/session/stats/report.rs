use super::*;
use std::fmt::Write;

fn line(out: &mut String, label: &str, t: DurationStatsNif) {
    if t.count == 0 {
        writeln!(out, "    {label}: no samples (count=0)").unwrap();
    } else {
        writeln!(
            out,
            "    {label}: avg={:.3} ms min={:.3} ms max={:.3} ms count={}",
            t.avg_ms, t.min_ms, t.max_ms, t.count
        )
        .unwrap();
    }
}
pub(super) fn format(owner: &Owner, r: &Reading) -> String {
    let api = owner.selected.get().unwrap_or(&Selected::Raster).name();
    let requested = &owner.api;
    let api_label = if api == requested {
        api.to_string()
    } else {
        format!("{api} (requested {requested})")
    };
    let label = if owner.backend == "headless" {
        "target cadence"
    } else {
        "display mode"
    };
    let f = r.frames();
    let mut out = format!(
        "renderer stats\n  window\n    backend: {}\n    rendering_api: {api_label}\n    duration: {} ms\n    frames: {}\n    fps: {:.1}\n",
        owner.backend,
        r.elapsed.as_millis(),
        f.frame_count,
        f.fps
    );
    if r.interval.is_some() {
        writeln!(
            out,
            "    {label}: {:.1} fps ({:.3} ms/frame)",
            f.display_fps, f.display_frame_ms
        )
        .unwrap();
    } else {
        writeln!(out, "    {label}: unknown").unwrap();
    }
    out.push_str("\n  timings\n");
    for (metric, name, value) in r.counts.timings.rows() {
        let unavailable = match metric {
            Metric::Flush | Metric::GpuFlush | Metric::Submit if api == "raster" => {
                Some("raster output")
            }
            Metric::CallbackTotal | Metric::CallbackWait if owner.backend != "wayland" => {
                Some("no Wayland frame callback")
            }
            _ => None,
        };
        if let Some(why) = unavailable {
            writeln!(out, "    {name}: unavailable ({why})").unwrap();
        } else {
            line(&mut out, name, value);
        }
    }
    let g = r.counts.gpu;
    if g.available || g.render_elapsed.count != 0 {
        line(&mut out, "GPU render elapsed", g.render_elapsed);
    } else {
        out.push_str("    GPU render elapsed: unavailable\n");
    }
    if g.available || g.failed_samples != 0 {
        writeln!(
            out,
            "    GPU queries: pending={} disjoint={} saturated={} failed={} stale={}",
            g.pending_samples,
            g.disjoint_discarded_samples,
            g.pool_saturated_sample_skips,
            g.failed_samples,
            g.stale_epoch_samples
        )
        .unwrap();
    }
    for (label, sample) in ["edit decode", "edit prepare", "edit apply"]
        .into_iter()
        .zip(r.counts.edits)
    {
        line(&mut out, label, sample);
    }
    let [frames, runs, parts] = r.layout;
    let [commands, glyphs, hits] = r.packed;
    let p = r.counts.pipeline;
    writeln!(out, "\n  layout cache\n    retained entries at last seal: frames={frames} glyph_runs={runs} compositions={parts} (not hit/miss counts)").unwrap();
    writeln!(out, "\n  scene pipeline\n    constructed={} queue_overwrites={}\n    last sealed: commands={commands} glyphs={glyphs} hits={hits}", p.scenes_constructed, p.render_queue_overwrites).unwrap();
    let v = r.counts.media;
    let formats = owner.videos.formats();
    let direct = v.direct_gpu_imports;
    let copies = v.gpu_retention_copies;
    writeln!(out,"\n  video pipeline\n    submitted: binary={} DMA-BUF={}\n    published={} inactive_dropped={} stale={} rejected={} (reader_busy={}) leases_released={}\n    media-only handoffs={}",v.binary_submitted,v.dmabuf_submitted,v.published,v.inactive,v.stale,v.rejected,r.counts.reader_busy,v.leases_released,v.media_only_handoffs).unwrap();
    writeln!(
        out,
        "    direct GPU imports={direct} GPU retention copies={copies}\n    recorded video draws: external={} retained GPU={}",v.direct_gpu_draws,v.retained_gpu_draws
    )
    .unwrap();
    writeln!(
        out,
        "    DMA-BUF input formats: {}",
        if formats.is_empty() {
            "none".into()
        } else {
            formats.join(", ")
        }
    )
    .unwrap();
    if owner.backend == "headless" && api == "vulkan" {
        writeln!(
            out,
            "    PRIME output: exports={} allocation bytes sent={}",
            v.prime_exports, v.prime_export_bytes
        )
        .unwrap();
    }
    line(&mut out, "binary copy", v.binary_copy);
    line(
        &mut out,
        "DMA-BUF direct import (host, includes wait)",
        v.direct_gpu_import,
    );
    line(
        &mut out,
        "DMA-BUF snapshot (host, includes wait)",
        v.dmabuf_snapshot,
    );
    writeln!(
        out,
        "\n  renderer cache\n    paint_layer: unavailable; reused installed drawing targets={}",
        r.counts.reused
    )
    .unwrap();
    out.push_str("\n  asset memory\n    ");
    if let Some(usage) = owner
        .stats
        .0
        .as_ref()
        .and_then(|s| s.assets.try_lock().ok())
        && let Some(assets) = usage.as_ref()
    {
        write!(out, "{assets}").unwrap();
    } else {
        out.push_str("asset loader not configured");
    }
    out
}
