//! Native tree boundary for the clean slice. No legacy producer or paint engine
//! is linked into this library. See plans/README.md for the supported wire subset.
#[path = "runtime/backlight.rs"]
#[allow(dead_code)]
mod backlight;
#[cfg(all(target_os = "linux", feature = "drm"))]
mod cursor;
mod display;
#[cfg(all(target_os = "linux", feature = "drm"))]
mod drm_input;
mod frame_interval;
mod gray;
#[cfg(all(target_os = "linux", feature = "drm"))]
mod linux_wait;
#[cfg(all(target_os = "linux", feature = "drm"))]
#[path = "runtime/touch_wake.rs"]
#[allow(dead_code)] // The retained input path does not arm off-state gestures.
mod touch_control;
#[rustler::nif]
fn new_backlight_state() -> rustler::ResourceArc<backlight::BacklightState> {
    rustler::ResourceArc::new(Default::default())
}
#[rustler::nif(schedule = "DirtyIo")]
fn drm_outputs(card_path: String) -> Result<Vec<display::DrmOutput>, String> {
    #[cfg(all(target_os = "linux", feature = "drm"))]
    {
        session::drm::outputs(&card_path)
    }
    #[cfg(not(all(target_os = "linux", feature = "drm")))]
    {
        let _ = card_path;
        Err(
            "DRM backend is not compiled; add :drm to config :emerge, compiled_backends: [...]"
                .into(),
        )
    }
}
pub mod input;
pub mod keys;
#[path = "runtime/lifecycle.rs"]
mod lifecycle;
mod raster_assets;
mod services;
mod session;
pub mod tree;
mod video_frames;
#[cfg(all(
    target_os = "linux",
    any(feature = "wayland", feature = "drm"),
    feature = "vulkan"
))]
#[path = "backend/vulkan/window.rs"]
mod vk_window;
use rustler::{Atom, Binary, Env, NewBinary, ResourceArc, Term};
use std::sync::{Mutex, MutexGuard};
use tree::Tree;

mod atoms {
    rustler::atoms! {ok}
}
#[derive(Default)]
struct TreeResource {
    input_budget: raster_assets::InputBudget,
    detached: Mutex<Detached>,
}
#[derive(Default)]
struct Detached {
    tree: Tree,
    stats: session::TreeStats,
}
#[rustler::resource_impl]
impl rustler::Resource for TreeResource {}
fn lock<T>(m: &Mutex<T>) -> Result<MutexGuard<'_, T>, String> {
    m.lock().map_err(|_| "tree resource unavailable".into())
}
fn binary<'a>(env: Env<'a>, bytes: &[u8]) -> Binary<'a> {
    let mut b = NewBinary::new(env, bytes.len());
    b.as_mut_slice().copy_from_slice(bytes);
    b.into()
}

#[rustler::nif]
fn emrg_version() -> u8 {
    11
}

#[rustler::nif]
fn tree_new() -> ResourceArc<TreeResource> {
    ResourceArc::new(TreeResource::default())
}
#[rustler::nif(schedule = "DirtyCpu")]
fn tree_upload(r: ResourceArc<TreeResource>, data: Binary) -> Result<bool, String> {
    let edit = tree::Staged::new(data.as_slice(), &r.input_budget)?;
    lock(&r.detached)?.tree.patch_staged(&edit)?;
    Ok(true)
}
#[rustler::nif(schedule = "DirtyCpu")]
fn tree_patch(r: ResourceArc<TreeResource>, data: Binary) -> Result<bool, String> {
    let edit = tree::Staged::new(data.as_slice(), &r.input_budget)?;
    lock(&r.detached)?.tree.patch_staged(&edit)?;
    Ok(true)
}
// The regular Elixir TreeRenderer transport expects bare :ok, whereas the
// lower-level tree resource bindings return {:ok, true}. Both edit this tree.
fn submitted(result: Result<(), String>) -> rustler::NifResult<Atom> {
    result
        .map(|_| atoms::ok())
        .map_err(|e| rustler::Error::Term(Box::new(e)))
}
#[rustler::nif(schedule = "DirtyCpu")]
fn tree_roundtrip<'a>(env: Env<'a>, data: Binary) -> Result<Binary<'a>, String> {
    let mut tree = Tree::default();
    tree.upload(data.as_slice())?;
    Ok(binary(env, &tree.encode()))
}
#[rustler::nif(schedule = "DirtyCpu")]
fn tree_upload_roundtrip<'a>(
    env: Env<'a>,
    r: ResourceArc<TreeResource>,
    data: Binary,
) -> Result<Binary<'a>, String> {
    let edit = tree::Staged::new(data.as_slice(), &r.input_budget)?;
    let tree = &mut lock(&r.detached)?.tree;
    tree.patch_staged(&edit)?;
    Ok(binary(env, &tree.encode()))
}
#[rustler::nif(schedule = "DirtyCpu")]
fn tree_patch_roundtrip<'a>(
    env: Env<'a>,
    r: ResourceArc<TreeResource>,
    data: Binary,
) -> Result<Binary<'a>, String> {
    let edit = tree::Staged::new(data.as_slice(), &r.input_budget)?;
    let tree = &mut lock(&r.detached)?.tree;
    tree.patch_staged(&edit)?;
    Ok(binary(env, &tree.encode()))
}

type Frames<'a> = Vec<(Binary<'a>, f32, f32, f32, f32)>;
#[rustler::nif(schedule = "DirtyCpu")]
fn tree_layout<'a>(
    env: Env<'a>,
    r: ResourceArc<TreeResource>,
    width: f64,
    height: f64,
    scale: f64,
) -> Result<Frames<'a>, String> {
    let Detached { tree: t, stats } = &mut *lock(&r.detached)?;
    stats.layout(t, width as f32, height as f32, scale as f32)?;
    t.collect_output();
    Ok(t.frames()
        .map(|(id, f)| (binary(env, &id.to_be_bytes()), f.x, f.y, f.width, f.height))
        .collect())
}
#[rustler::nif(schedule = "DirtyCpu")]
fn measure_text(text: &str, size: f64) -> (f32, f32, f32, f32) {
    tree::TextMeasurer::dimensions(text, size as f32)
}
#[derive(rustler::NifMap)]
struct Offscreen<'a> {
    width: u32,
    height: u32,
    scale: f64,
    fonts: Term<'a>,
    asset_mode: &'a str,
    asset_timeout_ms: u64,
}
#[derive(rustler::NifMap)]
struct FontAsset<'a> {
    family: &'a str,
    path: &'a str,
    weight: u32,
    italic: bool,
}
fn offscreen_fonts(opts: &Offscreen, assets: Term) -> Result<tree::Catalog, String> {
    use std::{io::Read, path::Path};
    let mut fonts = tree::Catalog::default();
    let count = opts
        .fonts
        .list_length()
        .map_err(|_| "invalid font asset list")?;
    if count == 0 {
        return Ok(fonts);
    }
    if count > tree::MAX_VARIANTS {
        return Err("font registration exceeds storage limit".into());
    }
    let settings = assets
        .decode::<raster_assets::Settings>()
        .map_err(|_| "invalid asset options")?;
    let files = raster_assets::files::Files::new(&settings)?;
    let quota = tree::storage::Quota::detached_inline();
    for spec in opts
        .fonts
        .into_list_iterator()
        .map_err(|_| "invalid font asset list")?
    {
        let f = spec
            .decode::<FontAsset>()
            .map_err(|_| "invalid font asset")?;
        let rel = Path::new(f.path)
            .strip_prefix(&settings.sources[0])
            .ok()
            .and_then(Path::to_str)
            .ok_or("invalid logical font path")?;
        let file = files
            .font(rel)
            .ok_or_else(|| format!("cannot open font asset {rel}"))?;
        let meta = file.metadata().map_err(|e| e.to_string())?;
        if !meta.is_file() || meta.len() > tree::MAX_FILE as u64 {
            return Err("invalid font asset size".into());
        }
        let _scratch = quota.reserve(meta.len() as usize)?;
        let mut bytes = vec![0; meta.len() as usize];
        file.take(meta.len())
            .read_exact(&mut bytes)
            .map_err(|e| e.to_string())?;
        fonts.register(f.family, f.weight, f.italic, &bytes, &quota)?;
    }
    Ok(fonts)
}
fn offscreen(data: Binary, opts: &Offscreen, assets: Term) -> Result<Vec<u8>, String> {
    if !matches!(opts.asset_mode, "snapshot" | "await") {
        return Err(format!("unsupported asset mode: {}", opts.asset_mode));
    }
    let fonts = offscreen_fonts(opts, assets)?;
    services::render_tree_offscreen(
        data.as_slice(),
        opts.width,
        opts.height,
        opts.scale as f32,
        fonts,
        || {
            let config = assets
                .decode::<raster_assets::Settings>()
                .map_err(|_| "invalid asset options")?;
            Ok((
                config,
                opts.asset_mode == "await",
                std::time::Duration::from_millis(opts.asset_timeout_ms),
            ))
        },
    )
}
#[rustler::nif(schedule = "DirtyCpu")]
fn render_tree_to_pixels_nif<'a>(
    env: Env<'a>,
    data: Binary,
    options: Term,
) -> Result<Binary<'a>, String> {
    let opts = options.decode().map_err(|_| "invalid raster options")?;
    Ok(binary(env, &offscreen(data, &opts, options)?))
}
#[rustler::nif(schedule = "DirtyCpu")]
fn render_tree_to_png_nif<'a>(
    env: Env<'a>,
    data: Binary,
    options: Term,
) -> Result<Binary<'a>, String> {
    let opts = options.decode().map_err(|_| "invalid raster options")?;
    let mut pixels = offscreen(data, &opts, options)?;
    let png = services::png(opts.width, opts.height, &mut pixels)?;
    Ok(binary(env, &png))
}
rustler::init!("Elixir.EmergeSkia.Native");
