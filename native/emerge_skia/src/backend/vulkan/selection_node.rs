use super::capabilities::{DrmMatchField, DrmNodeId, SelectionNode};
use std::{
    collections::HashMap,
    fs::{File, OpenOptions},
    os::unix::fs::{FileTypeExt, MetadataExt},
};
pub(crate) fn open_selection_node(
    configured_path: Option<&str>,
) -> Result<(File, String, SelectionNode), String> {
    let path = match configured_path {
        Some(path) => path.to_string(),
        None => automatically_select_drm_node()?,
    };
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .open(&path)
        .map_err(|error| format!("failed to open headless Vulkan DRM node {path}: {error}"))?;
    let selection = identify(&file, &path)?;
    Ok((file, path, selection))
}

/// Pin the identity during WSI selection without opening a primary node as a
/// DRM client. The Vulkan driver, not the window, owns device access.
#[cfg(feature = "wayland")]
pub(crate) fn wayland_node(path: &str) -> Result<(File, SelectionNode), String> {
    use std::os::unix::fs::OpenOptionsExt;
    if !std::path::Path::new(path).is_absolute() {
        return Err("expected an absolute DRM device path".into());
    }
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_PATH)
        .open(path)
        .map_err(|e| format!("cannot resolve DRM node: {e}"))?;
    let selection = identify(&file, path)?;
    Ok((file, selection))
}

fn identify(file: &File, path: &str) -> Result<SelectionNode, String> {
    let metadata = file
        .metadata()
        .map_err(|error| format!("failed to stat Vulkan DRM node {path}: {error}"))?;
    if !metadata.file_type().is_char_device() {
        return Err(format!("Vulkan DRM node {path} is not a character device"));
    }
    let rdev = metadata.rdev();
    let node = DrmNodeId {
        major: libc::major(rdev),
        minor: libc::minor(rdev),
    };
    let sysfs_node = std::fs::canonicalize(format!("/sys/dev/char/{}:{}", node.major, node.minor))
        .map_err(|error| format!("failed to resolve DRM identity for {path}: {error}"))?;
    let name = sysfs_node
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| format!("Vulkan DRM node {path} has no sysfs name"))?;
    let field = if name.starts_with("renderD") {
        DrmMatchField::Render
    } else if name.starts_with("card") {
        DrmMatchField::Primary
    } else {
        return Err(format!(
            "Vulkan DRM node {path} must be a primary or render node, got {name}"
        ));
    };
    Ok(SelectionNode { node, field })
}

fn automatically_select_drm_node() -> Result<String, String> {
    let candidates = discovered_dri_device_paths()
        .into_iter()
        .filter_map(|path| {
            let file = OpenOptions::new().read(true).write(true).open(&path).ok()?;
            let metadata = file.metadata().ok()?;
            let rdev = metadata.rdev();
            let node = DrmNodeId {
                major: libc::major(rdev),
                minor: libc::minor(rdev),
            };
            let device = std::fs::canonicalize(format!(
                "/sys/dev/char/{}:{}/device",
                node.major, node.minor
            ))
            .ok()?;
            Some((device.to_string_lossy().into_owned(), path, node))
        })
        .fold(
            HashMap::<String, Vec<(String, DrmNodeId)>>::new(),
            |mut groups, (device, path, node)| {
                groups.entry(device).or_default().push((path, node));
                groups
            },
        );
    if candidates.len() != 1 {
        return Err(format!(
            "headless Vulkan DRM node selection is ambiguous across {} devices; configure :headless.prime.drm_node explicitly",
            candidates.len()
        ));
    }
    let mut nodes = candidates.into_values().next().unwrap_or_default();
    nodes.sort_by_key(|(_path, node)| (node.minor < 128, node.minor));
    nodes
        .into_iter()
        .next()
        .map(|(path, _node)| path)
        .ok_or_else(|| "headless Vulkan found no usable DRM node".to_string())
}

fn discovered_dri_device_paths() -> Vec<String> {
    let mut paths = std::fs::read_dir("/dev/dri")
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name();
            let name = name.to_str()?;
            let suffix = name
                .strip_prefix("renderD")
                .or_else(|| name.strip_prefix("card"))?;
            suffix
                .chars()
                .all(|character| character.is_ascii_digit())
                .then(|| entry.path().to_string_lossy().into_owned())
        })
        .collect::<Vec<_>>();
    paths.sort();
    paths
}
