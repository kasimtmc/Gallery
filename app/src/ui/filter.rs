//! Which items a grid shows: all, an album's, the favorites, the videos, the trash.

use gallery_index::{MediaItem, MediaKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Filter {
    All,
    Album(i64),
    Favorites,
    Videos,
    Trash,
}

impl Filter {
    pub fn keeps(self, item: &MediaItem) -> bool {
        match self {
            Filter::Trash => item.trashed,
            _ if item.trashed => false,
            Filter::All => true,
            Filter::Album(bucket) => item.bucket_id == bucket,
            Filter::Favorites => item.favorite,
            Filter::Videos => item.kind == MediaKind::Video,
        }
    }
}
