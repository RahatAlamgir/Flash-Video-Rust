//! Adding and removing media from the library.

use crate::ids::AssetId;
use crate::model::asset::MediaAsset;
use crate::model::project::Project;

pub fn add_asset(p: &mut Project, asset: MediaAsset) {
    p.assets.push(asset);
}

/// Remove a file from the library and every clip that uses it.
pub fn remove_asset(p: &mut Project, id: AssetId) {
    p.assets.retain(|a| a.id != id);
    p.clips.retain(|c| c.asset_id != Some(id));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::*;

    #[test]
    fn removing_media_removes_its_clips() {
        let mut p = Project::default();
        let a = add_test_video(&mut p, 10.0);
        let b = add_test_video(&mut p, 10.0);
        put_on_timeline(&mut p, a, 0, 0.0);
        put_on_timeline(&mut p, b, 1, 0.0);
        remove_asset(&mut p, a);
        assert_eq!(p.assets.len(), 1);
        assert_eq!(p.clips.len(), 1);
        assert_eq!(p.clips[0].asset_id, Some(b));
    }
}
