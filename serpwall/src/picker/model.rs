//! What is shown for each filter. No Wayland or GL here, so it is testable.

use crate::config::State;
use crate::library::{BUCKETS, Entry};
use crate::search::Hit;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Filter {
    All,
    Favorites,
    History,
    Video,
    Color(usize),
    Search,
}

impl Filter {
    /// All and the colour swatches share one list; colours only scroll within it.
    pub fn is_local(self) -> bool {
        matches!(self, Filter::All | Filter::Color(_))
    }

    /// Tab order.
    pub fn cycle(self, step: isize) -> Filter {
        let mut all = vec![Filter::All, Filter::Favorites, Filter::History, Filter::Video];
        all.extend((0..BUCKETS.len()).map(Filter::Color));
        all.push(Filter::Search);
        let i = all.iter().position(|f| *f == self).unwrap_or(0) as isize;
        all[(i + step).rem_euclid(all.len() as isize) as usize]
    }
}

#[derive(Clone, Debug)]
pub struct Item {
    /// Thumbnail cache key.
    pub id: String,
    pub path: PathBuf,
    pub name: String,
    pub mtime: u64,
    pub bucket: usize,
    pub video: bool,
    pub remote: Option<Hit>,
}

impl Item {
    pub fn local(e: Entry, bucket: usize) -> Self {
        Self {
            id: e.key,
            path: e.path,
            name: e.name,
            mtime: e.mtime,
            bucket,
            video: e.video,
            remote: None,
        }
    }
}

pub fn sort_images(images: &mut [Item]) {
    images.sort_by(|a, b| (a.bucket, &a.name).cmp(&(b.bucket, &b.name)));
}

/// `images` must already be sorted by colour then name.
pub fn build(
    filter: Filter,
    recently_added: bool,
    images: &[Item],
    videos: &[Item],
    state: &State,
) -> Vec<Item> {
    let by_path = |paths: &[String]| -> Vec<Item> {
        paths
            .iter()
            .filter_map(|p| images.iter().chain(videos).find(|i| i.path.as_os_str() == p.as_str()))
            .cloned()
            .collect()
    };
    match filter {
        Filter::All | Filter::Color(_) => images.to_vec(),
        Filter::Video => videos.to_vec(),
        Filter::Favorites => by_path(&state.favorites),
        Filter::History if recently_added => {
            let mut all: Vec<Item> = images.iter().chain(videos).cloned().collect();
            all.sort_by(|a, b| b.mtime.cmp(&a.mtime).then_with(|| a.name.cmp(&b.name)));
            all
        }
        Filter::History => by_path(&state.history),
        Filter::Search => Vec::new(),
    }
}

/// The swatch that lights up while scrolling through the combined list.
pub fn highlight(list: &[Item], selected: usize) -> Filter {
    match list.get(selected) {
        Some(item) if selected > 0 => Filter::Color(item.bucket),
        _ => Filter::All,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, bucket: usize, mtime: u64) -> Item {
        Item {
            id: name.into(),
            path: format!("/w/{name}").into(),
            name: name.into(),
            mtime,
            bucket,
            video: false,
            remote: None,
        }
    }

    #[test]
    fn filters() {
        let mut images = vec![item("b", 4, 1), item("a", 7, 3), item("c", 0, 2)];
        sort_images(&mut images);
        let names = |v: Vec<Item>| v.into_iter().map(|i| i.name).collect::<Vec<_>>();
        let state = State {
            favorites: vec!["/w/a".into()],
            history: vec!["/w/b".into(), "/gone".into()],
            ..Default::default()
        };
        assert_eq!(names(build(Filter::All, false, &images, &[], &state)), ["c", "b", "a"]);
        assert_eq!(names(build(Filter::Favorites, false, &images, &[], &state)), ["a"]);
        assert_eq!(names(build(Filter::History, false, &images, &[], &state)), ["b"]);
        assert_eq!(names(build(Filter::History, true, &images, &[], &state)), ["a", "c", "b"]);
        assert_eq!(highlight(&images, 1), Filter::Color(4));
        assert_eq!(highlight(&images, 0), Filter::All);
        assert_eq!(Filter::Search.cycle(1), Filter::All);
    }
}
