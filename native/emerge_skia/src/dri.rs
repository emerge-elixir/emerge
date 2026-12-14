//! Discover one accessible GPU, preferring its render node over its primary node.
use std::{collections::HashMap, fs::OpenOptions, os::unix::fs::MetadataExt};
struct DeviceId {
    major: u32,
    minor: u32,
}
pub(crate) fn automatic() -> Result<Option<String>, String> {
    let candidates = discovered_dri_device_paths()
        .into_iter()
        .filter_map(|path| {
            let file = OpenOptions::new().read(true).write(true).open(&path).ok()?;
            let metadata = file.metadata().ok()?;
            let rdev = metadata.rdev();
            let node = DeviceId {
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
            HashMap::<String, Vec<(String, DeviceId)>>::new(),
            |mut groups, (device, path, node)| {
                groups.entry(device).or_default().push((path, node));
                groups
            },
        );
    if candidates.is_empty() {
        return Ok(None);
    }
    if candidates.len() != 1 {
        return Err(format!(
            "headless DRM node selection is ambiguous across {} devices; configure a device explicitly",
            candidates.len()
        ));
    }
    let mut nodes = candidates.into_values().next().unwrap_or_default();
    nodes.sort_by_key(|(_path, node)| (node.minor < 128, node.minor));
    nodes
        .into_iter()
        .next()
        .map(|(path, _node)| Some(path))
        .ok_or_else(|| "headless found no usable DRM node".to_string())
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
