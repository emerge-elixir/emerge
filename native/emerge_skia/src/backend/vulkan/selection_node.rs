use super::capabilities::{DrmMatchField, DrmNodeId, SelectionNode};
use std::{
    fs::{File, OpenOptions},
    os::unix::fs::{FileTypeExt, MetadataExt},
};
pub(crate) fn open_selection_node(
    configured_path: Option<&str>,
) -> Result<(File, String, SelectionNode), String> {
    let path = match configured_path {
        Some(path) => path.to_string(),
        None => crate::dri::automatic()?.ok_or("headless Vulkan found no usable DRM node")?,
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
