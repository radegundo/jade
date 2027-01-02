//! Optional private episode progress. Plain --nightfall and the original Jade
//! picker are file-free. The menu uses a per-user data directory. Unknown
//! versions, modified campaign data and incompatible records stay untouched.
use super::*;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
#[path = "../nightfall/save_home.rs"]
mod storage;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stop {
    next: usize,
    ticks: u64,
}
// Previous builds reject extra profile fields. A separate, optional file
// belongs to one exact campaign stop and never makes the profile unreadable.
const WEAPON_FILE: &str = "nightfall-weapon.json";
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedWeapon {
    campaign: String,
    stop: Stop,
    assisted: bool,
    weapon: episode::Equipped,
}
/// The original v1 and v2 layouts are readable. V3 adds campaign identity.
/// A route that used assistance in any station has a separate time table.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Assisted {
    best: [Option<u64>; 3],
    journey: Option<u64>,
    continuing: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Page {
    version: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    campaign: Option<String>,
    checkpoint: Option<Stop>,
    best: [Option<u64>; 3],
    journey: Option<u64>,
    edition: String,
    calm: bool,
    muted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    assisted: Option<Assisted>,
}
impl Default for Page {
    fn default() -> Self {
        Self {
            version: 1,
            campaign: None,
            checkpoint: None,
            best: [None; 3],
            journey: None,
            edition: press::EDITIONS[press::DEFAULT].name.into(),
            calm: false,
            muted: false,
            assisted: None,
        }
    }
}
fn ticks(t: f32) -> u64 {
    (t * 120.).round().max(1.) as u64
}
fn seconds(t: u64) -> f32 {
    t as f32 / 120.
}
fn faster(best: &mut Option<u64>, value: u64) {
    *best = Some(best.map_or(value, |x| x.min(value)));
}
impl Page {
    fn parse(bytes: &[u8]) -> Option<Self> {
        let p: Page = serde_json::from_slice(bytes).ok()?;
        let time_ok = |t: u64| (1..=31_104_000).contains(&t);
        let known = match (p.version, &p.assisted, p.campaign.as_deref()) {
            (1, None, None) | (2, Some(_), None) => true,
            (3, _, Some(id)) => id == storage::CAMPAIGN,
            _ => false,
        };
        if !known
            || p.options().is_none()
            || p.best
                .iter()
                .chain([&p.journey])
                .flatten()
                .any(|t| !time_ok(*t))
        {
            return None;
        }
        let help = p.assisted.as_ref();
        let ongoing = help.is_some_and(|h| h.continuing);
        if let Some(a) = help
            && (a
                .best
                .iter()
                .chain([&a.journey])
                .flatten()
                .any(|t| !time_ok(*t))
                || a.best.iter().all(Option::is_none)
                || (ongoing && p.checkpoint.is_none())
                || a.journey.is_some()
                    && (0..3).any(|i| a.best[i].is_none() && p.best[i].is_none()))
        {
            return None;
        }
        if let Some(q) = p.checkpoint
            && (!(1..3).contains(&q.next)
                || !time_ok(q.ticks)
                || (0..q.next).any(|i| {
                    p.best[i].is_none() && !(ongoing && help.is_some_and(|a| a.best[i].is_some()))
                })
                || ongoing && help.is_none_or(|a| a.best[..q.next].iter().all(Option::is_none)))
        {
            return None;
        }
        if p.journey.is_some() && p.best.iter().any(Option::is_none) {
            return None;
        }
        Some(p)
    }
    fn options(&self) -> Option<Options> {
        Some(Options {
            edition: press::EDITIONS
                .iter()
                .position(|p| p.name == self.edition)?,
            calm: self.calm,
            muted: self.muted,
            prefs: default(),
        })
    }
    #[cfg(test)]
    fn complete(&mut self, room: usize, prior: f32, elapsed: f32) {
        self.record(room, prior, elapsed, false, false);
    }
    fn record(&mut self, room: usize, prior: f32, elapsed: f32, with_help: bool, prior_help: bool) {
        let mixed = with_help || prior_help;
        if with_help {
            self.version = self.version.max(2);
            let a = self.assisted.get_or_insert_with(Assisted::default);
            faster(&mut a.best[room], ticks(elapsed));
        } else {
            faster(&mut self.best[room], ticks(elapsed));
        }
        if room == 2 {
            if prior > 0.
                && (0..3).all(|i| {
                    self.best[i].is_some()
                        || (mixed && self.assisted.as_ref().is_some_and(|a| a.best[i].is_some()))
                })
            {
                if mixed {
                    if let Some(a) = self.assisted.as_mut() {
                        faster(&mut a.journey, ticks(prior + elapsed));
                    }
                } else {
                    faster(&mut self.journey, ticks(prior + elapsed));
                }
                self.checkpoint = None;
                if let Some(a) = self.assisted.as_mut() {
                    a.continuing = false;
                }
            }
        } else if room == 0 || prior > 0. {
            if let Some(a) = self.assisted.as_mut() {
                a.continuing = mixed;
            }
            self.checkpoint = Some(Stop {
                next: room + 1,
                ticks: ticks(prior + elapsed),
            });
        }
    }
}
#[derive(Resource)]
pub(crate) struct Book {
    page: Page,
    file: Option<PathBuf>,
    original: Option<Vec<u8>>,
    checkpoint_weapon: Option<episode::Equipped>,
    original_weapon: Option<Vec<u8>>,
    pub error: bool,
    pub title: bool,
    pub loading_failed: bool,
    pub clock: f32,
    pub row: usize,
    pub mouse: Option<Vec2>,
    pub(super) desk: settings::Desk,
    pub(super) screen: screen::Screen,
    pub(super) wheel: wheel::Wheel,
    pub practice: bool,
    pub continued: bool,
    pub previous: Option<f32>,
    pub backup: bool,
    pub restoring: bool,
    recovery: Option<Vec<u8>>,
    pub prefs_error: bool,
    tracking: bool,
    pub content_changed: bool,
    prefs: settings::Prefs,
    original_prefs: Option<Vec<u8>>,
    movement_desk: bool,
}
// Older Previews refuse unknown fields. Keep their desk readable and
// isolated once a remap stores the extra movement actions.
const MOVEMENT_DESK: &str = "desk-movement.json";
impl Book {
    pub(super) fn open(enabled: bool) -> Self {
        if !enabled {
            return Self::load(None);
        }
        let mut b = Self::load(storage::profile());
        b.title = true;
        b.tracking = true;
        if b.file.is_none() {
            b.error = true;
            b.prefs_error = true;
        }
        b.check_content();
        b
    }
    fn load(file: Option<PathBuf>) -> Self {
        let mut b = Self {
            page: Page::default(),
            title: file.is_some(),
            file,
            original: None,
            checkpoint_weapon: None,
            original_weapon: None,
            error: false,
            loading_failed: false,
            clock: 0.,
            row: 0,
            mouse: None,
            desk: default(),
            screen: default(),
            wheel: default(),
            practice: false,
            continued: false,
            previous: None,
            backup: false,
            restoring: false,
            recovery: None,
            prefs_error: false,
            tracking: false,
            content_changed: false,
            prefs: default(),
            original_prefs: None,
            movement_desk: false,
        };
        if let Some(p) = &b.file {
            match read_existing(p) {
                Ok(Some(bytes)) => {
                    if let Some(page) = Page::parse(&bytes) {
                        b.page = page;
                        b.original = Some(bytes)
                    } else {
                        b.error = true;
                        b.content_changed = serde_json::from_slice::<Page>(&bytes).is_ok_and(|s| {
                            s.version == 3
                                && s.campaign
                                    .as_deref()
                                    .is_some_and(|id| id != storage::CAMPAIGN)
                        });
                        // Never treat well-formed newer data as damage.
                        if serde_json::from_slice::<serde_json::Value>(&bytes).is_err()
                            && let Ok(Some(good)) =
                                read_existing(&p.with_extension("last-good.json"))
                            && let Some(page) = Page::parse(&good)
                        {
                            b.page = page;
                            b.original = Some(bytes);
                            b.recovery = Some(good);
                            b.backup = true;
                        }
                    }
                }
                Ok(None) => {}
                Err(_) => b.error = true,
            }
        }
        if let Some(path) = &b.file {
            let candidate = match read_existing(&path.with_file_name(MOVEMENT_DESK)) {
                Ok(None) => read_existing(&path.with_file_name("desk.json")),
                newer => {
                    b.movement_desk = true;
                    newer
                }
            };
            match candidate {
                Ok(Some(bytes)) => {
                    if let Ok(p) = serde_json::from_slice::<settings::Prefs>(&bytes)
                        && p.valid()
                    {
                        b.prefs = p;
                        b.original_prefs = Some(bytes);
                    } else {
                        b.prefs_error = true;
                    }
                }
                Ok(None) => {}
                Err(_) => b.prefs_error = true,
            }
        }
        if !b.error
            && let Some(file) = &b.file
            && let Ok(Some(bytes)) = read_existing(&file.with_file_name(WEAPON_FILE))
            && let Ok(saved) = serde_json::from_slice::<SavedWeapon>(&bytes)
            && saved.campaign == storage::CAMPAIGN
            && saved.weapon.valid()
        {
            if b.page.campaign.as_deref() == Some(storage::CAMPAIGN)
                && b.page.checkpoint == Some(saved.stop)
                && b.checkpoint_assisted() == saved.assisted
            {
                b.checkpoint_weapon = Some(saved.weapon);
            }
            b.original_weapon = Some(bytes);
        }
        b.row = usize::from(b.checkpoint().is_some());
        b
    }
    pub(super) fn options(&self) -> Options {
        Options {
            prefs: self.prefs,
            ..self.page.options().unwrap_or_default()
        }
    }
    fn save_prefs(&mut self, prefs: settings::Prefs) {
        if self.prefs_error || prefs == self.prefs {
            return;
        }
        self.prefs = prefs;
        let Some(file) = &self.file else {
            return;
        };
        let fork = !self.movement_desk && prefs.stores_movement();
        let movement = self.movement_desk || fork;
        let path = file.with_file_name(if movement { MOVEMENT_DESK } else { "desk.json" });
        let expected = if fork {
            None
        } else {
            self.original_prefs.as_deref()
        };
        let bytes = serde_json::to_vec_pretty(&prefs).expect("serializable desk");
        if atomic(&path, expected, &bytes).is_ok() {
            self.movement_desk = movement;
            self.original_prefs = Some(bytes);
        } else {
            self.prefs_error = true;
            eprintln!("Nightfall could not save the controls. Your prior settings are preserved.");
        }
    }
    pub(super) fn checkpoint(&self) -> Option<(usize, f32)> {
        if self.content_changed {
            return None;
        }
        self.page.checkpoint.map(|x| (x.next, seconds(x.ticks)))
    }
    pub(super) fn equip_checkpoint(&self, fresh: &mut Fight) {
        if let Some((next, prior)) = self.checkpoint()
            && fresh.route.sheet.ordinal() == Some(next)
            && fresh.route.prior == prior
            && let Some(weapon) = self.checkpoint_weapon
        {
            weapon.equip(fresh);
        }
    }

    fn save_weapon(&mut self, f: &Fight) {
        self.checkpoint_weapon = None;
        let (Some(file), Some(profile), Some(stop)) =
            (&self.file, &self.original, self.page.checkpoint)
        else {
            return;
        };
        if self.error || !self.tracking || f.route.sheet.ordinal() != Some(stop.next - 1) {
            return;
        }
        let weapon = episode::Equipped::capture(f);
        self.checkpoint_weapon = Some(weapon);
        let saved = SavedWeapon {
            campaign: storage::CAMPAIGN.into(),
            stop,
            assisted: self.checkpoint_assisted(),
            weapon,
        };
        let bytes = serde_json::to_vec(&saved).expect("serializable checkpoint weapon");
        if commit(
            &file.with_file_name(WEAPON_FILE),
            self.original_weapon.as_deref(),
            &bytes,
            Keep::Weapon(profile),
        )
        .is_ok()
        {
            self.original_weapon = Some(bytes);
        }
    }

    pub(super) fn checkpoint_assisted(&self) -> bool {
        self.page.assisted.as_ref().is_some_and(|a| a.continuing)
    }
    pub(super) fn record_for(&self, i: usize, assisted: bool) -> Option<f32> {
        if assisted {
            self.page.assisted.as_ref()?.best[i].map(seconds)
        } else {
            self.best(i)
        }
    }
    pub(super) fn assisted_journey(&self) -> Option<f32> {
        self.page.assisted.as_ref()?.journey.map(seconds)
    }
    pub(super) fn best(&self, i: usize) -> Option<f32> {
        self.page.best[i].map(seconds)
    }
    pub(super) fn personal_best(&self) -> Option<f32> {
        self.page.journey.map(seconds)
    }
    pub(super) fn enabled(&self) -> bool {
        self.tracking || self.file.is_some()
    }
    pub(super) fn check_content(&mut self) -> bool {
        if self.tracking && !self.content_changed && !storage::matches(Path::new(".")) {
            self.content_changed = true;
            self.error = true;
            self.backup = false;
            self.recovery = None;
            self.page.checkpoint = None;
            self.row = 0;
            eprintln!(
                "Nightfall station data changed. Restore this package or use a separate profile with matching station files. Your save was left intact."
            );
        }
        !self.content_changed
    }
    pub(super) fn restore(&mut self) {
        self.restoring = false;
        if self.check_content()
            && let (Some(file), Some(good)) = (&self.file, &self.recovery)
            && commit(file, self.original.as_deref(), good, Keep::Damaged).is_ok()
        {
            let tracking = self.tracking;
            *self = Self::load(Some(file.clone()));
            self.tracking = tracking;
        }
    }
    fn write(&mut self) {
        if self.error || !self.check_content() {
            return;
        }
        if self.tracking {
            self.page.version = 3;
            self.page.campaign = Some(storage::CAMPAIGN.to_string());
        }
        let Some(file) = &self.file else {
            return;
        };
        let bytes = serde_json::to_vec_pretty(&self.page).expect("serializable profile");
        if self.original.as_ref() == Some(&bytes) {
            return;
        }
        if Page::parse(&bytes).is_some()
            && commit(file, self.original.as_deref(), &bytes, Keep::Previous).is_ok()
        {
            self.original = Some(bytes);
        } else {
            self.error = true;
            eprintln!("Nightfall could not save progress. Your existing file is preserved.");
        }
    }
}
/// Check the staged copy with the same deserializers as the title screen.
/// This path never opens the audio device, changes a file, or upgrades a slot.
pub(crate) fn check_slot(directory: &Path) -> Result<(), &'static str> {
    let read = |file: &str| {
        read_existing(&directory.join(file)).map_err(|_| "Cannot read this slot safely.")
    };
    let primary = read("nightfall.json")?.ok_or("Missing nightfall.json.")?;
    Page::parse(&primary).ok_or("Unsupported or damaged nightfall.json.")?;
    if let Some(raw) = read("nightfall.last-good.json")? {
        Page::parse(&raw).ok_or("Unsupported or damaged last good save.")?;
    }
    for desk in ["desk.json", MOVEMENT_DESK] {
        if let Some(raw) = read(desk)?
            && !serde_json::from_slice::<settings::Prefs>(&raw).is_ok_and(|prefs| prefs.valid())
        {
            return Err("Unsupported or damaged desk settings.");
        }
    }
    Ok(())
}
fn read_existing(p: &Path) -> std::io::Result<Option<Vec<u8>>> {
    match fs::symlink_metadata(p) {
        Ok(md) if md.is_file() && md.len() <= 16 * 1024 => fs::read(p).map(Some),
        Ok(_) => Err(std::io::Error::other("not a supported profile")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}
enum Keep<'a> {
    Weapon(&'a [u8]),
    None,
    Previous,
    Damaged,
}
fn atomic(file: &Path, expected: Option<&[u8]>, bytes: &[u8]) -> std::io::Result<()> {
    commit(file, expected, bytes, Keep::None)
}
fn commit(
    file: &Path,
    expected: Option<&[u8]>,
    bytes: &[u8],
    keep: Keep<'_>,
) -> std::io::Result<()> {
    let parent = file
        .parent()
        .ok_or_else(|| std::io::Error::other("no profile directory"))?;
    fs::create_dir_all(parent)?;
    let dir = fs::symlink_metadata(parent)?;
    if !dir.is_dir() {
        return Err(std::io::Error::other("profile folder is not a directory"));
    }
    // Keep an advisory lock file so independent processes compare and replace
    // the profile as one operation. The OS releases this lock after a crash.
    let lock_path = parent.join("nightfall.lock");
    match fs::symlink_metadata(&lock_path) {
        Ok(md) if !md.is_file() => {
            return Err(std::io::Error::other("profile lock is not a regular file"));
        }
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(lock_path)?;
    lock.try_lock()?;

    // Unique create_new names make an interrupted save harmless. A leftover
    // temp from a crash is never reused, overwritten, or mistaken for a lock.
    let (tmp, mut f) = create_temp(parent)?;
    let result = (|| {
        if read_existing(file)?.as_deref() != expected {
            return Err(std::io::Error::other("profile changed during play"));
        }
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        let last = file.with_extension("last-good.json");
        match keep {
            Keep::None => {}
            Keep::Weapon(profile) => {
                // Both files share nightfall.lock. A newer slot wins the race.
                if read_existing(&file.with_file_name("nightfall.json"))?.as_deref()
                    != Some(profile)
                {
                    return Err(std::io::Error::other("checkpoint changed during play"));
                }
            }
            Keep::Previous => {
                if let Some(known) = read_existing(&last)?
                    && Page::parse(&known).is_none()
                {
                    return Err(std::io::Error::other("unrecognized previous profile"));
                }
                let fallback = expected.unwrap_or(bytes);
                if Page::parse(fallback).is_none() {
                    return Err(std::io::Error::other("invalid previous profile"));
                }
                let (path, mut backup) = create_temp(parent)?;
                let saved = (|| {
                    backup.write_all(fallback)?;
                    backup.sync_all()?;
                    drop(backup);
                    fs::rename(&path, &last)
                })();
                if saved.is_err() {
                    let _ = fs::remove_file(path);
                }
                saved?;
            }
            Keep::Damaged => {
                if read_existing(&last)?.as_deref() != Some(bytes)
                    || Page::parse(bytes).is_none()
                    || expected
                        .is_none_or(|b| serde_json::from_slice::<serde_json::Value>(b).is_ok())
                {
                    return Err(std::io::Error::other("no matching damaged profile"));
                }
                // Link only a file we have just read. Never replace a prior forensic copy.
                fs::hard_link(file, tmp.with_extension("damaged"))?;
            }
        }
        let directory = fs::File::open(parent)?;
        directory.sync_all()?;
        if read_existing(file)?.as_deref() != expected {
            return Err(std::io::Error::other("profile changed before commit"));
        }
        fs::rename(&tmp, file)?;
        directory.sync_all()?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
fn create_temp(parent: &Path) -> std::io::Result<(PathBuf, fs::File)> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    for _ in 0..128 {
        let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = parent.join(format!("nightfall.{}.{}.new", std::process::id(), sequence));
        match fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&path)
        {
            Ok(file) => return Ok((path, file)),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(std::io::Error::other(
        "could not reserve a profile temp file",
    ))
}
pub(super) fn persist(mut book: ResMut<Book>, f: Res<Fight>, options: Res<Options>) {
    if !book.desk.dragging && options.prefs != book.prefs {
        book.save_prefs(options.prefs);
    }
    let completed = !book.practice
        && f.express().is_none()
        && f.cues.contains(&Cue::Clear)
        && f.stage() == Stage::Cleared;
    if !completed && !options.is_changed() {
        return;
    }
    let changed = book.page.calm != options.calm
        || book.page.muted != options.muted
        || press::EDITIONS[options.edition].name != book.page.edition;
    if !changed && !completed {
        return;
    }
    book.page.calm = options.calm;
    book.page.muted = options.muted;
    book.page.edition = press::EDITIONS[options.edition].name.into();
    if completed && let Some(i) = f.route.sheet.ordinal() {
        book.previous = book.record_for(i, f.assisted());
        let uninterrupted = book.page.journey;
        let prior_assisted = book.page.assisted.as_ref().and_then(|a| a.journey);
        book.page.record(
            i,
            f.route.prior,
            f.elapsed,
            f.assisted(),
            f.route.prior_help,
        );
        // Continuing earns the current split normally. Only a single sitting
        // can set a whole-episode record, even on an assisted journey.
        if book.continued {
            book.page.journey = uninterrupted;
            if let Some(a) = book.page.assisted.as_mut() {
                a.journey = prior_assisted;
            }
        }
    }
    book.write();
    if completed && (f.route.prior > 0. || f.route.sheet.ordinal() == Some(0)) {
        book.save_weapon(&f);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn continue_restores_only_the_matching_checkpoint_weapon() {
        let path = test_file("weapon");
        let gear = path.with_file_name(WEAPON_FILE);
        let mut book = Book::load(Some(path.clone()));
        book.tracking = true;
        let (_, mut f) = episode::level(episode::CHAPTERS[0], 0.).unwrap();
        f.choose_slot(6);
        for _ in 0..40 {
            f.chamber();
        }
        f.supply.mag[6] = 0;
        f.supply.loading = 64;
        f.hp.fill(0);
        f.elapsed = 12.;
        f.cues.push(Cue::Clear);
        let mut app = App::new();
        app.insert_resource(book)
            .insert_resource(f)
            .insert_resource(Options::default())
            .add_systems(Update, persist);
        app.update();
        let original = fs::read(&path).unwrap();
        let saved: serde_json::Value = serde_json::from_slice(&fs::read(&gear).unwrap()).unwrap();
        let resume = || {
            let b = Book::load(Some(path.clone()));
            assert!(!b.error);
            let (next, prior) = b.checkpoint().unwrap();
            let (_, mut f) = episode::level(episode::CHAPTERS[next], prior).unwrap();
            f.set_drill(false);
            b.equip_checkpoint(&mut f);
            f
        };
        let mut resumed = resume();
        assert_eq!((resumed.weapon_slot(), resumed.target_slot()), (6, 6));
        assert_eq!((resumed.supply.mag[6], resumed.supply.loading), (0, 64));
        resumed.set_drill(true);
        assert!(resumed.holding_blade());
        check_slot(path.parent().unwrap()).unwrap();
        for (key, bad) in [
            ("/stop/next", serde_json::json!(2)),
            ("/stop/ticks", serde_json::json!(1)),
            ("/assisted", serde_json::json!(true)),
            ("/campaign", serde_json::json!("old")),
            ("/weapon/slot", serde_json::json!(2)),
            ("/weapon/slot", serde_json::json!(999)),
            ("/weapon/rounds", serde_json::json!(2)),
            ("/weapon/loading", serde_json::json!(127)),
        ] {
            let mut altered = saved.clone();
            *altered.pointer_mut(key).unwrap() = bad;
            fs::write(&gear, serde_json::to_vec(&altered).unwrap()).unwrap();
            assert!(resume().holding_blade(), "{key}");
        }
        fs::write(&gear, b"{").unwrap();
        assert!(resume().holding_blade());
        fs::remove_file(&gear).unwrap();
        assert!(resume().holding_blade());
        assert_eq!(fs::read(&path).unwrap(), original);
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn import_checks_semantics_and_protects_unknown_slots() {
        let path = test_file("import");
        let dir = path.parent().unwrap();
        fs::create_dir(dir).unwrap();
        assert!(check_slot(dir).is_err());
        let valid = serde_json::to_value(Page::default()).unwrap();
        for (field, invalid) in [
            ("best", serde_json::json!("?")),
            ("version", serde_json::json!(99)),
            ("best", serde_json::json!([0, 2, 3])),
            ("checkpoint", serde_json::json!({"next": 2, "ticks": 50})),
            ("campaign", serde_json::json!("different")),
            ("edition", serde_json::json!("absent")),
            ("journey", serde_json::json!(21)),
        ] {
            let mut page = valid.clone();
            page[field] = invalid;
            let data = serde_json::to_vec(&page).unwrap();
            fs::write(&path, &data).unwrap();
            assert!(check_slot(dir).is_err(), "{field}");
            assert_eq!(fs::read(&path).unwrap(), data);
        }
        fs::write(&path, serde_json::to_vec(&valid).unwrap()).unwrap();
        check_slot(dir).unwrap();
        let fallback = dir.join("nightfall.last-good.json");
        fs::write(&fallback, b"{").unwrap();
        assert!(check_slot(dir).is_err());
        fs::copy(&path, &fallback).unwrap();
        check_slot(dir).unwrap();
        let prefs = dir.join("desk.json");
        let mut v = serde_json::to_value(settings::Prefs::default()).unwrap();
        fs::write(&prefs, serde_json::to_vec(&v).unwrap()).unwrap();
        check_slot(dir).unwrap();
        v["keys"][0] = v["keys"][1].clone();
        fs::write(&prefs, serde_json::to_vec(&v).unwrap()).unwrap();
        assert!(check_slot(dir).is_err());
        assert_eq!(
            fs::read(&path).unwrap(),
            serde_json::to_vec(&valid).unwrap()
        );
        fs::remove_dir_all(dir).unwrap();
    }
    fn test_file(label: &str) -> PathBuf {
        std::env::temp_dir()
            .join(format!(
                "jade-check-{}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                label
            ))
            .join("nightfall.json")
    }
    #[test]
    fn restart_from_disk_preserves_earned_rooms_and_best_time() {
        let file = test_file("restart");
        let mut b = Book::load(Some(file.clone()));
        assert!(b.title && !b.error && b.checkpoint().is_none() && !file.exists());
        b.page.complete(0, 0., 15.5);
        b.page.calm = true;
        b.page.edition = "AMBER".into();
        b.write();
        let mut b = Book::load(Some(file.clone()));
        assert_eq!(b.checkpoint(), Some((1, 15.5)));
        assert!(b.options().calm);
        assert_eq!(b.options().edition, 4);
        b.page.complete(1, 15.5, 8.25);
        b.write();
        let mut b = Book::load(Some(file.clone()));
        assert_eq!(b.checkpoint(), Some((2, 23.75)));
        b.page.complete(2, 23.75, 7.5);
        b.write();
        let mut b = Book::load(Some(file.clone()));
        assert_eq!(b.personal_best(), Some(31.25));
        assert!(b.checkpoint().is_none());
        b.page.complete(2, 40., 17.);
        b.write();
        let b = Book::load(Some(file.clone()));
        assert_eq!(b.best(2), Some(7.5));
        assert_eq!(b.personal_best(), Some(31.25));
        fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }
    #[test]
    fn remapped_footwork_and_the_previous_preview_can_share_one_slot() {
        use settings::Action::{Dash, Jump};
        let file = test_file("floor-keys");
        let dir = file.parent().unwrap();
        let old = dir.join("desk.json");
        let new = dir.join(MOVEMENT_DESK);
        let mut b = Book::load(Some(file.clone()));
        let mut previous = b.prefs;
        previous.sensitivity = 69;
        b.save_prefs(previous);
        let bytes = fs::read(&old).unwrap();
        let mut remap = previous;
        remap.swap_keys(Jump as usize, Dash as usize);
        b.save_prefs(remap);
        assert!(b.movement_desk && !b.prefs_error);
        assert_eq!(fs::read(&old).unwrap(), bytes);
        let frozen = fs::read(&new).unwrap();
        assert_ne!(bytes, frozen);
        previous.sensitivity = 58;
        fs::write(&old, serde_json::to_vec_pretty(&previous).unwrap()).unwrap();
        let mut loaded = Book::load(Some(file.clone()));
        assert_eq!(loaded.prefs, remap);
        assert_eq!(loaded.prefs.label(Jump), "LSHIFT");
        loaded.save_prefs(default());
        let again = Book::load(Some(file.clone()));
        assert_eq!(again.prefs, settings::Prefs::default());
        assert_eq!(
            fs::read(&old).unwrap(),
            serde_json::to_vec_pretty(&previous).unwrap()
        );
        fs::write(&new, b"invalid").unwrap();
        let mut broken = Book::load(Some(file.clone()));
        assert!(broken.prefs_error && !broken.error);
        broken.save_prefs(remap);
        assert_eq!(fs::read(&new).unwrap(), b"invalid");
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn two_first_remaps_do_not_overwrite_each_other() {
        use settings::Action::{Jump, Slide};
        let file = test_file("two-first-remaps");
        let mut a = Book::load(Some(file.clone()));
        let mut b = Book::load(Some(file.clone()));
        let mut remap = a.prefs;
        remap.swap_keys(Jump as usize, Slide as usize);
        a.save_prefs(remap);
        let mut second = remap;
        second.sensitivity = 38;
        b.save_prefs(second);
        assert!(b.prefs_error && !a.prefs_error);
        assert_eq!(Book::load(Some(file.clone())).prefs, remap);
        fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }
    #[test]
    fn control_preferences_survive_restart_independently_of_the_original_progress_file() {
        let file = test_file("prefs");
        let mut b = Book::load(Some(file.clone()));
        let mut p = b.options().prefs;
        p.sensitivity = 55;
        p.levels.effects = 35;
        p.levels.mono = true;
        p.invert = true;
        b.save_prefs(p);
        assert!(!file.exists() && !b.prefs_error);
        let mut loaded = Book::load(Some(file.clone()));
        assert_eq!(loaded.options().prefs, p);
        let desk = file.with_file_name("desk.json");
        std::fs::write(&desk, b"{\"later\":true}").unwrap();
        loaded.save_prefs(default());
        assert!(loaded.prefs_error);
        let loaded = Book::load(Some(file.clone()));
        assert!(loaded.prefs_error && !loaded.error);
        assert_eq!(std::fs::read(&desk).unwrap(), b"{\"later\":true}");
        fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }
    #[test]
    fn assisted_checkpoints_survive_restart_and_never_award_standard_records() {
        let file = test_file("assisted");
        let mut b = Book::load(Some(file.clone()));
        b.page.complete(0, 0., 20.);
        b.write();
        assert_eq!(b.page.version, 1);
        assert!(b.page.assisted.is_none());
        let safe = b.original.clone().unwrap();
        b.page.record(1, 20., 4., true, false);
        b.write();
        assert!(Page::parse(&safe).is_some());
        let mut b = Book::load(Some(file.clone()));
        assert!(!b.error);
        assert_eq!(b.page.version, 2);
        assert!(b.checkpoint_assisted());
        assert_eq!(b.checkpoint(), Some((2, 24.)));
        assert_eq!(b.best(1), None);
        assert_eq!(b.record_for(1, true), Some(4.));
        b.page.record(2, 24., 5., false, true);
        b.write();
        assert_eq!(b.personal_best(), None);
        assert_eq!(b.assisted_journey(), Some(29.));
        assert_eq!(b.best(2), Some(5.));
        assert!(!b.checkpoint_assisted());
        let mut b = Book::load(Some(file.clone()));
        b.page.complete(0, 0., 23.);
        b.page.complete(1, 23., 9.);
        b.page.complete(2, 32., 6.);
        b.write();
        let b = Book::load(Some(file.clone()));
        assert_eq!(b.personal_best(), Some(38.));
        assert_eq!(b.assisted_journey(), Some(29.));
        assert_eq!(b.best(0), Some(20.));
        assert_eq!(b.best(1), Some(9.));
        assert_eq!(b.record_for(1, true), Some(4.));
        assert!(b.checkpoint().is_none());
        fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }
    #[test]
    fn continuing_keeps_individual_splits_but_cannot_replace_the_episode_record() {
        let mut b = Book::load(None);
        b.page.complete(0, 0., 20.);
        b.page.complete(1, 20., 10.);
        b.page.complete(2, 30., 10.);
        b.page.complete(0, 0., 15.);
        b.page.complete(1, 15., 9.);
        b.continued = true;
        let mut f = Fight::default();
        f.route.sheet.map = String::from("nf_platform");
        f.route.prior = 24.;
        f.route.extracted = true;
        f.hp = [0; MAX_FOES];
        f.elapsed = 7.;
        f.cues.push(Cue::Clear);
        let mut app = App::new();
        app.insert_resource(b)
            .insert_resource(f)
            .insert_resource(Options::default())
            .add_systems(Update, persist);
        app.update();
        let b = app.world().resource::<Book>();
        assert_eq!(b.previous, Some(10.));
        assert_eq!(b.best(2), Some(7.));
        assert_eq!(b.personal_best(), Some(40.));
        assert_eq!(b.checkpoint(), None);
    }
    #[test]
    fn truncated_profile_needs_confirmation_and_keeps_a_recoverable_copy() {
        let file = test_file("recover");
        let mut b = Book::load(Some(file.clone()));
        b.page.complete(0, 0., 20.);
        b.write();
        let original = fs::read(&file).unwrap();
        b.page.complete(1, 20., 10.);
        b.write();
        assert_eq!(
            fs::read(file.with_extension("last-good.json")).unwrap(),
            original
        );
        fs::write(&file, b"{").unwrap();
        let mut b = Book::load(Some(file.clone()));
        assert!(b.backup && b.error);
        assert_eq!(b.checkpoint(), Some((1, 20.)));
        b.write();
        assert_eq!(fs::read(&file).unwrap(), b"{");
        b.restore();
        assert_eq!(fs::read(&file).unwrap(), original);
        assert!(!b.backup && !b.error);
        let dir = file.parent().unwrap();
        assert!(
            fs::read_dir(dir).unwrap().flatten().any(|e| e
                .path()
                .extension()
                .is_some_and(|x| x == "damaged")
                && fs::read(e.path()).unwrap() == b"{")
        );
        fs::write(&file, br#"{"version":99}"#).unwrap();
        let mut b = Book::load(Some(file.clone()));
        assert!(b.error && !b.backup);
        b.restore();
        assert_eq!(fs::read(&file).unwrap(), br#"{"version":99}"#);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn menus_upgrade_a_valid_save_only_on_a_real_change_and_keep_the_old_page() {
        let path = test_file("v3");
        let mut start = Book::load(Some(path.clone()));
        start.page.complete(0, 0., 6.);
        start.write();
        let before = fs::read(&path).unwrap();
        let mut live = Book::load(Some(path.clone()));
        live.tracking = true;
        assert_eq!(live.checkpoint(), Some((1, 6.)));
        assert_eq!(fs::read(&path).unwrap(), before);
        live.page.record(1, 6., 4., true, false);
        live.write();
        assert_eq!(
            fs::read(path.with_extension("last-good.json")).unwrap(),
            before
        );
        let cold = Book::load(Some(path.clone()));
        assert_eq!(cold.checkpoint(), Some((2, 10.)));
        assert!(cold.checkpoint_assisted());
        assert_eq!(cold.page.version, 3);
        assert_eq!(cold.page.campaign.as_deref(), Some(storage::CAMPAIGN));
        let mut foreign = cold.page;
        foreign.campaign = Some("earlier-line".into());
        let original = serde_json::to_vec_pretty(&foreign).unwrap();
        fs::write(&path, &original).unwrap();
        let mut guard = Book::load(Some(path.clone()));
        assert!(guard.content_changed && guard.error && !guard.backup);
        assert_eq!(guard.checkpoint(), None);
        guard.page.complete(0, 0., 3.);
        guard.write();
        guard.restore();
        assert_eq!(fs::read(&path).unwrap(), original);
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
    #[test]
    fn separate_slots_resume_both_station_boundaries_without_touching_each_other() {
        let first = test_file("one");
        let second = test_file("two");
        let mut a = Book::load(Some(first.clone()));
        let mut b = Book::load(Some(second.clone()));
        a.tracking = true;
        b.tracking = true;
        a.page.complete(0, 0., 2.);
        a.write();
        b.page.complete(0, 0., 5.);
        b.page.complete(1, 5., 9.);
        b.write();
        assert_eq!(Book::load(Some(first.clone())).checkpoint(), Some((1, 2.)));
        assert_eq!(
            Book::load(Some(second.clone())).checkpoint(),
            Some((2, 14.))
        );
        for f in [first, second] {
            fs::remove_dir_all(f.parent().unwrap()).unwrap();
        }
    }
    #[test]
    fn newer_or_malformed_progress_is_left_intact() {
        let file = test_file("bad");
        let dir = file.parent().unwrap();
        fs::create_dir(dir).unwrap();
        let mut p = Page {
            version: 2,
            ..default()
        };
        for input in [serde_json::to_vec(&p).unwrap(), b"{".to_vec()] {
            fs::write(&file, &input).unwrap();
            let mut b = Book::load(Some(file.clone()));
            assert!(b.error);
            b.page.complete(0, 0., 2.);
            b.write();
            assert_eq!(fs::read(&file).unwrap(), input);
        }
        p.version = 1;
        p.checkpoint = Some(Stop {
            next: usize::MAX,
            ticks: 9,
        });
        assert!(Page::parse(&serde_json::to_vec(&p).unwrap()).is_none());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn simultaneous_play_does_not_replace_a_newer_result() {
        let file = test_file("shared");
        let mut one = Book::load(Some(file.clone()));
        let mut two = Book::load(Some(file.clone()));
        one.page.complete(0, 0., 22.);
        one.write();
        two.page.complete(0, 0., 17.);
        two.write();
        assert!(two.error);
        assert_eq!(Book::load(Some(file.clone())).best(0), Some(22.));
        fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }
    #[test]
    fn interrupted_temp_does_not_block_or_get_replaced_by_a_save() {
        let file = test_file("stale-temp");
        let dir = file.parent().unwrap();
        fs::create_dir(dir).unwrap();
        let stale = dir.join("nightfall.new");
        let interrupted = b"unfinished save";
        fs::write(&stale, interrupted).unwrap();

        let mut book = Book::load(Some(file.clone()));
        book.page.complete(0, 0., 12.);
        book.write();

        assert!(!book.error);
        assert_eq!(Book::load(Some(file.clone())).best(0), Some(12.));
        assert_eq!(fs::read(stale).unwrap(), interrupted);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn active_writer_lock_blocks_a_second_atomic_save() {
        let file = test_file("lock");
        let dir = file.parent().unwrap();
        fs::create_dir(dir).unwrap();
        let lock_path = dir.join("nightfall.lock");
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(lock_path)
            .unwrap();
        lock.try_lock().unwrap();

        assert!(atomic(&file, None, b"first").is_err());
        assert!(!file.exists());
        drop(lock);
        atomic(&file, None, b"first").unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"first");
        fs::remove_dir_all(dir).unwrap();
    }
}
