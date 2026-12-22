//! How room is shared, in whole pixels that add up to all of it.

/// `amount` whole pixels in parts of `weights`, adding up to all of it; nothing where nobody weighs anything.
pub(super) fn portions(amount: i32, weights: &[i64]) -> Vec<i32> {
    let whole: i64 = weights.iter().sum();
    let (mut seen, mut given) = (0, 0);
    weights
        .iter()
        .map(|weight| {
            if whole == 0 {
                return 0;
            }
            seen += weight;
            let upto = (i64::from(amount) * seen / whole) as i32;
            let part = upto - given;
            given = upto;
            part
        })
        .collect()
}

/// The heights of rows that need `needs` in `room` (SoftLayout.cs `Shares`): all alike where each can be as tall as
/// the tallest needs; what each needs where there is no more than that; between the two, those that need more than an
/// even share keep what they need and the others share the rest alike.
pub fn shares(needs: &[i32], room: i32) -> Vec<i32> {
    let whole: i64 = needs.iter().map(|need| i64::from(*need)).sum();
    if i64::from(room) <= whole {
        return needs.to_vec();
    }
    let mut keeps = vec![false; needs.len()];
    let (mut left, mut sharing) = (i64::from(room), needs.len() as i64);
    loop {
        let tallest = (0..needs.len())
            .filter(|&at| !keeps[at])
            .max_by_key(|&at| (needs[at], std::cmp::Reverse(at)));
        let Some(tallest) = tallest else {
            return needs.to_vec();
        };
        let need = i64::from(needs[tallest]);
        if need * sharing <= left {
            break;
        }
        keeps[tallest] = true;
        left -= need;
        sharing -= 1;
    }
    let alike: Vec<i64> = keeps.iter().map(|keeps| i64::from(!keeps)).collect();
    portions(left as i32, &alike)
        .into_iter()
        .zip(needs.iter().zip(&keeps))
        .map(|(share, (need, keeps))| if *keeps { *need } else { share })
        .collect()
}

/// The widths of things side by side in `room`: (least, ideal, grow) of each.
pub(super) fn along(room: i32, wants: &[(i32, i32, u16)]) -> Vec<i32> {
    let ideal: i32 = wants.iter().map(|want| want.1).sum();
    let least: i32 = wants.iter().map(|want| want.0).sum();
    if ideal <= room {
        let grow: Vec<i64> = wants.iter().map(|want| i64::from(want.2)).collect();
        return portions(room - ideal, &grow)
            .iter()
            .zip(wants)
            .map(|(more, want)| want.1 + more)
            .collect();
    }
    if least <= room {
        let slack: Vec<i64> = wants
            .iter()
            .map(|want| i64::from(want.1 - want.0))
            .collect();
        return portions(ideal - room, &slack)
            .iter()
            .zip(wants)
            .map(|(less, want)| want.1 - less)
            .collect();
    }
    // Not even the narrowest go in: all in proportion, so that none is pushed out. A box that can come to this is
    // meant to be a Wrap.
    let weights: Vec<i64> = wants.iter().map(|want| i64::from(want.0)).collect();
    portions(room.max(0), &weights)
}
