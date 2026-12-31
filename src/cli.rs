use crate::map::save::{self, SaveMap};

const HELP: &str = "Jade | Nightfall and free walk
Usage: jade [option]
  No arguments              Open Nightfall Preview (regular build: level picker)
  --nightfall-menu          Play the episode with local progress
  --nightfall [NAME]        Start Nightfall or select an encounter
  --free-walk               Open the level picker for free walk and Relay
  --map NAME                Play a map from assets/maps (omit .json)
  --check NAME              Validate JSON and geometry without a window
  --check-encounter NAME    Validate map and encounter together
  --list                    List available map names
  --help, -h                Print this help";

pub fn launch_args(args: Vec<String>) -> Vec<String> {
    match args.as_slice() {
        [] if cfg!(feature = "preview") => vec!["--nightfall-menu".into()],
        [flag] if flag == "--free-walk" => Vec::new(),
        _ => args,
    }
}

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
    fn default_launch_depends_on_the_build() {
        #[cfg(feature = "preview")]
        assert_eq!(launch_args(vec![]), ["--nightfall-menu"]);
        #[cfg(not(feature = "preview"))]
        assert!(launch_args(vec![]).is_empty());
    }

    #[test]
    fn explicit_launches_override_the_default() {
        assert!(launch_args(vec!["--free-walk".into()]).is_empty());
        for args in [
            vec!["--nightfall-menu"],
            vec!["--nightfall", "nf_gallery"],
            vec!["--map", "sample"],
            vec!["--check-encounter", "nightfall"],
            vec!["--free-walk", "invalid"],
        ] {
            assert_eq!(
                launch_args(args.iter().map(|s| s.to_string()).collect()),
                args
            );
        }
    }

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
