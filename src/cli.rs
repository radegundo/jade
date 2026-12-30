use crate::map::save::{self, SaveMap};

const HELP: &str = "Jade | first-person map viewer
Usage: jade [--map NAME | --check NAME | --list | --help]
  --nightfall-menu     Play the episode with local progress\n  --nightfall [NAME]    Start Nightfall or select an encounter\n  --check-encounter NAME    Validate map and encounter together
  No arguments   Open the level picker with Atrium selected
  --map NAME     Play a map from assets/maps (omit .json)
  --check NAME   Validate JSON and geometry without a window
  --list         List available map names
  --help, -h     Print this help";

pub fn select(args: &[String]) -> Result<Option<(String, SaveMap)>, String> {
    match args {
        [] => match save::read_map(save::MAP_NAME) {
            Ok(map) => return Ok(Some((save::MAP_NAME.into(), map))),
            Err(e) => {
                eprintln!("{e}; loading embedded sample instead");
                return Ok(Some(("sample (embedded)".into(), save::fallback())));
            }
        },
        [flag] if flag == "--help" || flag == "-h" => println!("{HELP}"),
        [flag] if flag == "--list" => {
            let mut names = Vec::new();
            for entry in
                std::fs::read_dir(save::MAPS_DIR).map_err(|e| format!("{}: {e}", save::MAPS_DIR))?
            {
                let entry = entry.map_err(|e| e.to_string())?;
                if entry.file_type().map_err(|e| e.to_string())?.is_file()
                    && let Some(name) = entry
                        .file_name()
                        .to_str()
                        .and_then(|s| s.strip_suffix(".json"))
                    && save::valid_name(name)
                {
                    names.push(name.to_owned());
                }
            }
            names.sort_unstable();
            for name in names {
                println!("{name}");
            }
        }
        [flag, name] if flag == "--map" || flag == "--check" => {
            let map = save::read_map(name)?;
            if flag == "--map" {
                return Ok(Some((name.clone(), map)));
            }
            println!(
                "{name}: OK | v{} | {} vertices | {} sectors | {} obstacles",
                map.version,
                map.vertices.len(),
                map.sectors.len(),
                map.sectors.iter().map(|s| s.obstacles.len()).sum::<usize>()
            );
        }
        _ => return Err(format!("invalid arguments\n{HELP}")),
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_selection_never_falls_back() {
        for name in [
            "",
            "../test",
            "test.json",
            " test",
            "a/b",
            "a\\b",
            "missing_fixture_999",
        ] {
            for flag in ["--map", "--check"] {
                assert!(select(&[flag.into(), name.into()]).is_err());
            }
        }
        assert!(select(&["--map".into()]).is_err());
        assert!(select(&["--help".into(), "test".into()]).is_err());
    }
    #[test]
    fn checks_are_headless_and_play_returns_selected_data() {
        assert!(
            select(&["--check".into(), "test".into()])
                .unwrap()
                .is_none()
        );
        let (name, map) = select(&["--map".into(), "sample".into()]).unwrap().unwrap();
        assert_eq!(name, "sample");
        assert_eq!(map.sectors.len(), 3);
        assert_eq!(select(&[]).unwrap().unwrap().0, "test");
    }
}
