use std::collections::HashSet;

pub(super) fn parse_in_formats_modifiers(
    blob: &[u8],
    required_format: u32,
) -> Result<Vec<u64>, String> {
    const HEADER_SIZE: usize = 24;
    const MODIFIER_SIZE: usize = 24;
    if blob.len() < HEADER_SIZE {
        return Err("KMS IN_FORMATS blob is shorter than its header".to_string());
    }
    let read_u32 = |offset: usize| -> Result<u32, String> {
        let bytes = blob
            .get(offset..offset + 4)
            .ok_or_else(|| "KMS IN_FORMATS u32 is out of bounds".to_string())?;
        Ok(u32::from_ne_bytes(
            bytes.try_into().expect("four-byte slice"),
        ))
    };
    let read_u64 = |offset: usize| -> Result<u64, String> {
        let bytes = blob
            .get(offset..offset + 8)
            .ok_or_else(|| "KMS IN_FORMATS u64 is out of bounds".to_string())?;
        Ok(u64::from_ne_bytes(
            bytes.try_into().expect("eight-byte slice"),
        ))
    };
    let version = read_u32(0)?;
    let flags = read_u32(4)?;
    if version != 1 || flags != 0 {
        return Err(format!(
            "unsupported KMS IN_FORMATS header version={version} flags={flags:#x}"
        ));
    }
    let format_count =
        usize::try_from(read_u32(8)?).map_err(|_| "KMS format count exceeds usize".to_string())?;
    let formats_offset = usize::try_from(read_u32(12)?)
        .map_err(|_| "KMS formats offset exceeds usize".to_string())?;
    let modifier_count = usize::try_from(read_u32(16)?)
        .map_err(|_| "KMS modifier count exceeds usize".to_string())?;
    let modifiers_offset = usize::try_from(read_u32(20)?)
        .map_err(|_| "KMS modifiers offset exceeds usize".to_string())?;
    let formats_size = format_count
        .checked_mul(4)
        .ok_or_else(|| "KMS formats array size overflow".to_string())?;
    let modifiers_size = modifier_count
        .checked_mul(MODIFIER_SIZE)
        .ok_or_else(|| "KMS modifiers array size overflow".to_string())?;
    if formats_offset
        .checked_add(formats_size)
        .is_none_or(|end| end > blob.len())
        || modifiers_offset
            .checked_add(modifiers_size)
            .is_none_or(|end| end > blob.len())
    {
        return Err("KMS IN_FORMATS arrays are out of bounds".to_string());
    }
    let format_index = (0..format_count)
        .find(|index| read_u32(formats_offset + index * 4).ok() == Some(required_format))
        .ok_or_else(|| "KMS IN_FORMATS does not contain XRGB8888".to_string())?;
    let modifiers = (0..modifier_count)
        .filter_map(|index| {
            let base = modifiers_offset + index * MODIFIER_SIZE;
            let mask = read_u64(base).ok()?;
            let offset = usize::try_from(read_u32(base + 8).ok()?).ok()?;
            let relative = format_index.checked_sub(offset)?;
            (relative < 64 && (mask & (1_u64 << relative)) != 0)
                .then(|| read_u64(base + 16).ok())
                .flatten()
        })
        .collect::<HashSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    if modifiers.is_empty() {
        return Err("KMS IN_FORMATS exposes no explicit modifier for XRGB8888".to_string());
    }
    let mut modifiers = modifiers;
    modifiers.sort_unstable();
    Ok(modifiers)
}

#[cfg(test)]
mod tests {
    use super::*;
    const DRM_FORMAT_XRGB8888: u32 = u32::from_le_bytes(*b"XR24");
    #[test]
    fn parses_only_modifiers_whose_masks_cover_xrgb8888() {
        let mut blob = Vec::new();
        for value in [1_u32, 0, 2, 24, 2, 32] {
            blob.extend_from_slice(&value.to_ne_bytes());
        }
        blob.extend_from_slice(&DRM_FORMAT_XRGB8888.to_ne_bytes());
        blob.extend_from_slice(&0x3432_5258_u32.to_ne_bytes());
        // First modifier covers format index 0. Second starts at index 1 and does not.
        blob.extend_from_slice(&1_u64.to_ne_bytes());
        blob.extend_from_slice(&0_u32.to_ne_bytes());
        blob.extend_from_slice(&0_u32.to_ne_bytes());
        blob.extend_from_slice(&0x0102_0304_0506_0708_u64.to_ne_bytes());
        blob.extend_from_slice(&1_u64.to_ne_bytes());
        blob.extend_from_slice(&1_u32.to_ne_bytes());
        blob.extend_from_slice(&0_u32.to_ne_bytes());
        blob.extend_from_slice(&0x1112_1314_1516_1718_u64.to_ne_bytes());

        assert_eq!(
            parse_in_formats_modifiers(&blob, DRM_FORMAT_XRGB8888).unwrap(),
            vec![0x0102_0304_0506_0708]
        );
    }

    #[test]
    fn rejects_malformed_in_formats_bounds() {
        let mut blob = Vec::new();
        for value in [1_u32, 0, 1, 24, 1, u32::MAX] {
            blob.extend_from_slice(&value.to_ne_bytes());
        }
        blob.extend_from_slice(&DRM_FORMAT_XRGB8888.to_ne_bytes());
        assert!(
            parse_in_formats_modifiers(&blob, DRM_FORMAT_XRGB8888)
                .unwrap_err()
                .contains("out of bounds")
        );
    }
}
