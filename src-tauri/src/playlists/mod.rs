use crate::db::PlaylistRecord;

pub fn is_daytime_hour(hour: u32, day_start: u32, night_start: u32) -> bool {
    if day_start < night_start {
        hour >= day_start && hour < night_start
    } else {
        hour >= day_start || hour < night_start
    }
}

pub fn pick_next_playlist_item(
    playlist: &PlaylistRecord,
    current_wallpaper_id: Option<&str>,
    hour: u32,
) -> Option<String> {
    if playlist.items.is_empty() {
        return None;
    }

    // If day/night schedule is configured and there are at least 2 items,
    // first half of playlist represents daytime set, second half nighttime set.
    if let (Some(day), Some(night)) = (playlist.day_start_hour, playlist.night_start_hour) {
        if playlist.items.len() >= 2 {
            let is_day = is_daytime_hour(hour, day, night);
            let mid = playlist.items.len() / 2;
            let slice = if is_day {
                &playlist.items[..mid]
            } else {
                &playlist.items[mid..]
            };
            if !slice.is_empty() {
                let idx = current_wallpaper_id
                    .and_then(|cur| slice.iter().position(|x| x == cur))
                    .map(|i| (i + 1) % slice.len())
                    .unwrap_or(0);
                return Some(slice[idx].clone());
            }
        }
    }

    let next_idx = current_wallpaper_id
        .and_then(|cur| playlist.items.iter().position(|x| x == cur))
        .map(|i| (i + 1) % playlist.items.len())
        .unwrap_or(0);
    Some(playlist.items[next_idx].clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_night_schedule_picks_correct_half() {
        let pl = PlaylistRecord {
            id: "pl".into(),
            name: "Cycle".into(),
            rotation_minutes: 30,
            shuffle: false,
            transition: "fade".into(),
            day_start_hour: Some(7),
            night_start_hour: Some(19),
            active: true,
            items: vec!["day-1".into(), "night-1".into()],
        };
        assert_eq!(
            pick_next_playlist_item(&pl, None, 12).as_deref(),
            Some("day-1")
        );
        assert_eq!(
            pick_next_playlist_item(&pl, None, 22).as_deref(),
            Some("night-1")
        );
    }
}
