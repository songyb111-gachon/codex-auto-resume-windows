use super::{MARK_GROUND, MARK_HEAD, MARK_SAMPLES};
use crate::colour::rgb_checked as rgb;
use crate::error::{
    BrandError::{BinaryEncoding, IndexOutOfBounds, InvalidValue},
    Checked,
};
use crate::mark::{ICON_ACCENT, ICON_SUPERSAMPLE, icon_pixel};
use crate::tray_motion::{ICON_MOTION, IconFrames};

/// `mark_frames(size)`: one size's frames as the window reads them (MarkFrames in src/gui/Marks.cs).
pub(crate) fn mark_frames_checked(size: i64) -> Checked<Vec<u8>> {
    let frames = IconFrames::new_checked(size, 1, None)?;
    let ground = &frames.ground;
    let mut out = Vec::new();
    let mut start = 0;
    while start < ground.len() {
        let pixel = &ground[start..start + 4];
        let mut count = 1;
        while count < 255 && ground.get(start + 4 * count..start + 4 * count + 4) == Some(pixel) {
            count += 1;
        }
        out.push(count as u8);
        out.extend_from_slice(pixel);
        start += 4 * count;
    }
    let whole = ICON_SUPERSAMPLE.i() * ICON_SUPERSAMPLE.i();
    for (bounds, rows) in &frames.heads {
        let [left, top, right, bottom] = *bounds;
        for part in [left, top, right, bottom] {
            out.push(u8::try_from(part).map_err(|_| InvalidValue)?);
        }
        for (y, row) in rows.iter().enumerate() {
            for (x, sample) in row.iter().enumerate() {
                let [covered, heads, red, green, blue] = *sample;
                if heads == 0 {
                    let index = (((top + y as i64) * size + left + x as i64) * 4) as usize;
                    let [r, g, b, alpha] = icon_pixel(sample, [0, 0, 0]);
                    if [b, g, r, alpha]
                        .iter()
                        .map(|each| *each as u8)
                        .collect::<Vec<_>>()
                        != ground[index..index + 4]
                    {
                        return Err(InvalidValue);
                    }
                    out.push(MARK_GROUND);
                } else if covered == heads && heads == whole {
                    out.push(MARK_HEAD);
                } else {
                    out.push(MARK_SAMPLES);
                    out.push(u8::try_from(covered).map_err(|_| InvalidValue)?);
                    out.push(u8::try_from(heads).map_err(|_| InvalidValue)?);
                    for value in [red, green, blue] {
                        let word = u16::try_from(value).map_err(|_| BinaryEncoding)?;
                        out.extend_from_slice(&word.to_le_bytes());
                    }
                }
            }
        }
    }
    let accent = rgb(ICON_ACCENT.s())?;
    for position in 0..ICON_MOTION.at("positions").i() {
        for colour in [accent, [0, 0, 0], [255, 255, 255], [201, 7, 99]] {
            if mark_compose_checked(&out, size, position, colour)?
                != frames.compose_checked(position, colour)?
            {
                return Err(InvalidValue);
            }
        }
    }
    Ok(out)
}

/// `mark_compose(data, size, position, head)`: one frame read back from mark_frames' bytes, top-down BGRA.
pub(crate) fn mark_compose_checked(
    data: &[u8],
    size: i64,
    position: i64,
    head: [i64; 3],
) -> Checked<Vec<u8>> {
    let total = (size * size * 4) as usize;
    let mut pixels: Vec<u8> = Vec::with_capacity(total);
    let mut at = 0;
    let byte = |index: usize| data.get(index).copied().ok_or(IndexOutOfBounds);
    while pixels.len() < total {
        let count = byte(at)? as usize;
        let pixel = data.get(at + 1..at + 5).ok_or(IndexOutOfBounds)?;
        for _ in 0..count {
            pixels.extend_from_slice(pixel);
        }
        at += 5;
    }
    if pixels.len() != total {
        return Err(InvalidValue);
    }
    let whole = ICON_SUPERSAMPLE.i() * ICON_SUPERSAMPLE.i();
    for index in 0..ICON_MOTION.at("positions").i() {
        let (left, top, right, bottom) = (byte(at)?, byte(at + 1)?, byte(at + 2)?, byte(at + 3)?);
        at += 4;
        for y in top as i64..bottom as i64 {
            for x in left as i64..right as i64 {
                let kind = byte(at)?;
                at += 1;
                if kind == MARK_GROUND {
                    continue;
                }
                let sample = if kind == MARK_HEAD {
                    [whole, whole, 0, 0, 0]
                } else {
                    let word = |offset: usize| -> Checked<i64> {
                        Ok(i64::from(u16::from_le_bytes([
                            byte(offset)?,
                            byte(offset + 1)?,
                        ])))
                    };
                    let found = [
                        i64::from(byte(at)?),
                        i64::from(byte(at + 1)?),
                        word(at + 2)?,
                        word(at + 4)?,
                        word(at + 6)?,
                    ];
                    at += 8;
                    found
                };
                if index != position {
                    continue;
                }
                let offset = ((y * size + x) * 4) as usize;
                let pixel = icon_pixel(&sample, head);
                let bytes = [pixel[2], pixel[1], pixel[0], pixel[3]]
                    .map(|each| u8::try_from(each).map_err(|_| InvalidValue));
                for (step, value) in bytes.into_iter().enumerate() {
                    pixels[offset + step] = value?;
                }
            }
        }
    }
    if at != data.len() {
        return Err(InvalidValue);
    }
    Ok(pixels)
}
