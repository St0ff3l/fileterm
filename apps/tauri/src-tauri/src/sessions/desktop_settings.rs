pub(crate) fn valid_resolution_size(width: u16, height: u16) -> bool {
    (320..=8192).contains(&width)
        && (200..=4320).contains(&height)
        && u64::from(width) * u64::from(height) <= 8192 * 4320
}

pub(crate) fn parse_resolution(value: &str) -> Option<(u16, u16)> {
    let (width, height) = value.split_once('x')?;
    let (width, height) = (width.parse().ok()?, height.parse().ok()?);
    (valid_resolution_size(width, height) && width.is_multiple_of(2)).then_some((width, height))
}

pub(crate) fn valid_rdp_scale(scale: u32) -> bool {
    matches!(
        scale,
        0 | 100 | 125 | 150 | 175 | 200 | 250 | 300 | 400 | 500
    )
}
