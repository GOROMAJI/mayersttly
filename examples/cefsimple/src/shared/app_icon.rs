//! The shipped ICO already contains PNG frames. Keep the two DIP sizes separate.
const ICON: &[u8] = include_bytes!("../../../../assets/mayersttly.ico");

pub(super) fn representations(dip: u16) -> impl Iterator<Item = (f32, &'static [u8])> {
    let count = u16::from_le_bytes([ICON[4], ICON[5]]) as usize;
    ICON[6..].chunks_exact(16).take(count).filter_map(move |entry| {
        let pixels = u16::from(entry[0]);
        if pixels < dip || pixels > 4 * dip || entry[1] != entry[0] {
            return None;
        }
        let length = u32::from_le_bytes(entry[8..12].try_into().ok()?) as usize;
        let start = u32::from_le_bytes(entry[12..16].try_into().ok()?) as usize;
        let png = ICON.get(start..start.checked_add(length)?)?;
        png.starts_with(b"\x89PNG\r\n\x1a\n").then_some((pixels as f32 / dip as f32, png))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_sizes() {
        let scales: Vec<_> = representations(16).map(|p| p.0).collect();
        assert_eq!(scales, [1., 1.25, 1.5, 2., 2.5, 3., 4.]);
    }

    #[test]
    fn taskbar_sizes() {
        let scales: Vec<_> = representations(32).map(|p| p.0).collect();
        assert_eq!(scales, [1., 1.25, 1.5, 2., 4.]);
    }

    #[test]
    fn png_dimensions_match_dip() {
        for dip in [16, 32] {
            for (scale, png) in representations(dip) {
                assert_eq!(&png[12..16], b"IHDR");
                for field in [&png[16..20], &png[20..24]] {
                    assert_eq!(u32::from_be_bytes(field.try_into().unwrap()), (scale * dip as f32) as u32);
                }
            }
        }
    }
}
