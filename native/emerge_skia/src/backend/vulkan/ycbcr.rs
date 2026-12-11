use ash::vk;
use skia_safe::gpu::vk as sk_vk;
use video_interop::vulkan::{Nv12Conversion, YcbcrModel, YcbcrOffset, YcbcrRange};
pub(crate) fn skia_ycbcr_info(
    conversion: Nv12Conversion,
    features: vk::FormatFeatureFlags,
) -> sk_vk::YcbcrConversionInfo {
    let model = match conversion.model {
        YcbcrModel::Bt601 => sk_vk::SamplerYcbcrModelConversion::YCBCR_601,
        YcbcrModel::Bt709 => sk_vk::SamplerYcbcrModelConversion::YCBCR_709,
        YcbcrModel::Bt2020 => sk_vk::SamplerYcbcrModelConversion::YCBCR_2020,
    };
    let range = match conversion.range {
        YcbcrRange::Narrow => sk_vk::SamplerYcbcrRange::ITU_NARROW,
        YcbcrRange::Full => sk_vk::SamplerYcbcrRange::ITU_FULL,
    };
    let offset = |offset| match offset {
        YcbcrOffset::CositedEven => sk_vk::ChromaLocation::COSITED_EVEN,
        YcbcrOffset::Midpoint => sk_vk::ChromaLocation::MIDPOINT,
    };
    let identity = sk_vk::ComponentSwizzle::VK_COMPONENT_SWIZZLE_IDENTITY;
    sk_vk::YcbcrConversionInfo::new_with_format(
        sk_vk::Format::G8_B8R8_2PLANE_420_UNORM,
        model,
        range,
        offset(conversion.x_offset),
        offset(conversion.y_offset),
        sk_vk::Filter::LINEAR,
        0,
        sk_vk::ComponentMapping {
            r: identity,
            g: identity,
            b: identity,
            a: identity,
        },
        features.as_raw(),
    )
}
