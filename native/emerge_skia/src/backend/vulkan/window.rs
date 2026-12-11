//! The retained window needs WSI and Ganesh only, not the scene/video engine.
// These source modules also contain entry points for the reference DRM renderer.
#[allow(dead_code)]
#[path = "capabilities.rs"]
pub(crate) mod capabilities;
#[allow(dead_code)]
#[path = "device.rs"]
pub(crate) mod device;
#[allow(dead_code)]
#[path = "ganesh.rs"]
pub(crate) mod ganesh;
#[allow(dead_code)]
#[path = "instance.rs"]
pub(crate) mod instance;
#[cfg_attr(not(feature = "wayland"), allow(dead_code))]
#[path = "raw.rs"]
pub(crate) mod raw;

use device::VulkanDevice;
#[path = "sync/export.rs"]
pub(crate) mod export;
use ganesh::GANESH_TARGET_IMAGE_USAGE;
#[path = "external_image.rs"]
pub(crate) mod external_image;

#[path = "selection_node.rs"]
pub(crate) mod selection_node;
#[cfg(feature = "wayland")]
#[path = "ycbcr.rs"]
pub(crate) mod ycbcr;
