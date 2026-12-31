//! The package launcher and the standalone menu share one data location.
//! Plain practice, map checking and Jade's older modes never open a slot.
use std::path::{Path, PathBuf};

// SHA-256 of each stock map followed by its sheet, in play order.
// The offline build verifies this tag before compiling. At runtime compare the
// actual bytes, so editing a shipped map cannot silently invalidate a record.
pub(super) const CAMPAIGN: &str =
    "bc26d2f89b7ffb2afdb472fdc02d3f32d83124408202f3b01884905fe6a8ef28";
macro_rules! stock {
    ($path:literal) => {
        (
            concat!("assets/", $path),
            include_bytes!(concat!("../../assets/", $path)).as_slice(),
        )
    };
}
const FILES: [(&str, &[u8]); 6] = [
    stock!("maps/nightfall.json"),
    stock!("encounters/nightfall.json"),
    stock!("maps/nf_gallery.json"),
    stock!("encounters/nf_gallery.json"),
    stock!("maps/nf_platform.json"),
    stock!("encounters/nf_platform.json"),
];
pub(super) fn matches(root: &Path) -> bool {
    FILES.iter().all(|(path, bytes)| {
        let file = root.join(path);
        std::fs::metadata(&file).is_ok_and(|m| m.is_file() && m.len() == bytes.len() as u64)
            && std::fs::read(file).is_ok_and(|data| data == *bytes)
    })
}
#[cfg(feature = "preview")]
const DEFAULT_SLOT: &str = "preview087";
#[cfg(not(feature = "preview"))]
const DEFAULT_SLOT: &str = "main";

pub(super) fn profile() -> Option<PathBuf> {
    let dir = |name| std::env::var_os(name).map(PathBuf::from);
    let slot = std::env::var("JADE_NIGHTFALL_SLOT").ok();
    location(
        dir("JADE_NIGHTFALL_HOME"),
        dir("XDG_DATA_HOME"),
        dir("HOME"),
        slot.as_deref().unwrap_or(DEFAULT_SLOT),
    )
}
fn location(
    explicit: Option<PathBuf>,
    data: Option<PathBuf>,
    home: Option<PathBuf>,
    slot: &str,
) -> Option<PathBuf> {
    if slot.is_empty()
        || slot.len() > 24
        || !slot.as_bytes()[0].is_ascii_alphanumeric()
        || !slot
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    {
        return None;
    }
    if let Some(dir) = explicit {
        return dir.is_absolute().then(|| dir.join("nightfall.json"));
    }
    let root = data.filter(|d| d.is_absolute()).or_else(|| {
        home.filter(|d| d.is_absolute())
            .map(|p| p.join(".local/share"))
    })?;
    Some(
        root.join("jade-nightfall")
            .join(slot)
            .join("nightfall.json"),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn feature_selects_its_own_default_save() {
        let path = location(None, Some("/saves".into()), None, DEFAULT_SLOT).unwrap();
        #[cfg(feature = "preview")]
        assert_eq!(
            path,
            Path::new("/saves/jade-nightfall/preview087/nightfall.json")
        );
        #[cfg(not(feature = "preview"))]
        assert_eq!(path, Path::new("/saves/jade-nightfall/main/nightfall.json"));
    }

    #[test]
    fn named_profiles_use_real_absolute_data_roots_never_an_install_or_map_directory() {
        let one = location(None, Some("/data".into()), Some("/home/test".into()), "one").unwrap();
        let two = location(
            None,
            Some("relative".into()),
            Some("/home/test".into()),
            "second-room",
        )
        .unwrap();
        assert_eq!(one, Path::new("/data/jade-nightfall/one/nightfall.json"));
        assert_eq!(
            two,
            Path::new("/home/test/.local/share/jade-nightfall/second-room/nightfall.json")
        );
        assert!(location(None, None, None, "main").is_none());
        assert!(location(Some("relative".into()), None, None, "main").is_none());
        for slot in [
            "..",
            "hidden/name",
            "--",
            "",
            "x y",
            "../data",
            "very_very_long_slot_name_too_long",
        ] {
            assert!(location(None, None, Some("/tmp".into()), slot).is_none());
        }
    }
    #[test]
    fn an_edited_or_missing_companion_is_not_the_same_campaign() {
        assert!(matches(Path::new(".")));
        let temp = std::env::temp_dir();
        let (dir, token) = super::super::create_temp(&temp).unwrap();
        drop(token);
        let root = dir.with_extension("content");
        std::fs::create_dir(&root).unwrap();
        for (name, data) in FILES {
            let target = root.join(name);
            std::fs::create_dir_all(target.parent().unwrap()).unwrap();
            std::fs::write(target, data).unwrap();
        }
        assert!(matches(&root));
        let path = root.join(FILES[3].0);
        let mut bytes = FILES[3].1.to_vec();
        bytes[0] ^= 1;
        std::fs::write(&path, bytes).unwrap();
        assert!(!matches(&root));
        std::fs::remove_file(path).unwrap();
        assert!(!matches(&root));
        std::fs::remove_dir_all(root).unwrap();
        std::fs::remove_file(dir).unwrap();
    }
}
