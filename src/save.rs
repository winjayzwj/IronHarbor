//! Campaigns are kept in pages of three. Only the active one progresses while closed.
//! The worker serializes snapshots in order, so a late autosave cannot undo a command.
use crate::game::{Channel, Game};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, Sender},
    thread::{self, JoinHandle},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Serialize, Deserialize)]
pub struct Book {
    schema: u32,
    pub current: usize,
    #[serde(default)]
    pub medals: [u8; crate::drill::COURSES.len()],
    #[serde(default = "first_view")]
    pub view: usize,
    pub game: Game,
    pub inactive: Vec<Option<std::sync::Arc<Game>>>,
    pub paused: bool,
    pub reduced: bool,
    pub sound: bool,
    pub speed: usize,
    pub elapsed_at: u64,
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn first_view() -> usize {
    crate::sea::sea_id(1)
}
fn campaign_seed() -> u32 {
    let t = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    t.subsec_nanos() ^ (t.as_secs() as u32).rotate_left(13)
}
impl Default for Book {
    fn default() -> Self {
        Self {
            schema: 3,
            current: 0,
            view: first_view(),
            medals: Default::default(),
            game: Game::with_seed(false, false, campaign_seed()),
            inactive: vec![None, None, None],
            paused: false,
            reduced: false,
            sound: true,
            speed: 0,
            elapsed_at: now(),
        }
    }
}
impl Book {
    pub fn switch(&mut self, index: usize, hard: bool, winter: bool) {
        if index == self.current || index >= self.inactive.len() {
            return;
        }
        let next = self.inactive[index]
            .take()
            .map(std::sync::Arc::unwrap_or_clone)
            .unwrap_or_else(|| Game::with_seed(hard, winter, campaign_seed()));
        self.inactive[self.current] =
            Some(std::sync::Arc::new(std::mem::replace(&mut self.game, next)));
        self.current = index;
        self.view = crate::world::MILL;
        self.paused = false;
        self.speed = 0;
        if self.inactive.iter().filter(|slot| slot.is_none()).count() == 1 {
            self.inactive.extend([None, None, None]);
        }
    }
    pub fn started(&self) -> bool {
        self.game.serial > 1 || self.game.field.is_some()
    }
    pub fn resume(&mut self, clock: u64) -> u64 {
        let elapsed = clock.saturating_sub(self.elapsed_at).min(8 * 3600);
        self.elapsed_at = clock;
        if !self.paused && self.started() && elapsed > 0 {
            self.game.advance(elapsed, true);
            if elapsed >= 60 {
                self.game.report(
                    Channel::Port,
                    0,
                    "离线结算",
                    format!("已推进 {} 分钟，离线期间未发生反攻", elapsed / 60),
                );
            }
            elapsed
        } else {
            0
        }
    }
    fn parse(bytes: &[u8]) -> io::Result<Self> {
        let book: Self = serde_json::from_slice(bytes).map_err(io::Error::other)?;
        if !(1..=3).contains(&book.schema)
            || book.speed >= 4
            || book.medals.iter().any(|&n| n > 3)
            || book.view == crate::world::COUNT
            || book.view >= crate::sea::END
            || book.current >= book.inactive.len()
            || !book.inactive.len().is_multiple_of(3)
            || book.inactive[book.current].is_some()
            || !book.game.validate()
            || book.inactive.iter().flatten().any(|g| !g.validate())
        {
            return Err(io::Error::other("存档校验未通过"));
        }
        Ok(book)
    }
}

pub fn directory() -> PathBuf {
    if let Some(d) = std::env::var_os("IRON_HARBOR_SAVE_DIR") {
        return d.into();
    }
    #[cfg(target_os = "windows")]
    {
        let local = std::env::var_os("LOCALAPPDATA")
            .filter(|p| !p.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("USERPROFILE")
                    .filter(|p| !p.is_empty())
                    .map(|home| PathBuf::from(home).join("AppData/Local"))
            })
            .expect("Windows local user profile");
        local.join("IronHarbor/Frontline")
    }
    #[cfg(not(target_os = "windows"))]
    {
        PathBuf::from(std::env::var_os("HOME").expect("HOME"))
            .join("Library/Application Support/IronHarbor/Frontline")
    }
}

fn write_snapshot(path: &Path, book: &Book) -> io::Result<()> {
    let bytes = serde_json::to_vec(book).map_err(io::Error::other)?;
    // Never rotate unknown or damaged data into the last known good backup.
    let main = path.join("campaign.json");
    let partial = path.join("campaign.tmp");
    let mut file = File::create(&partial)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    drop(file);
    if let Ok(old) = fs::read(&main)
        && Book::parse(&old).is_ok()
    {
        let temp_backup = path.join("previous.tmp");
        fs::write(&temp_backup, old)?;
        fs::rename(temp_backup, path.join("previous.json"))?;
    }
    fs::rename(partial, main)
}

pub struct Writer {
    _lock: File,
    tx: Option<Sender<Book>>,
    status: Receiver<Result<(), String>>,
    worker: Option<JoinHandle<()>>,
}
impl Writer {
    pub fn open(path: PathBuf) -> Result<(Self, Book, Option<String>), String> {
        fs::create_dir_all(&path).map_err(|e| e.to_string())?;
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path.join("campaign.lock"))
            .map_err(|e| e.to_string())?;
        file.try_lock()
            .map_err(|_| "已有游戏正在使用这份存档".to_string())?;
        let main = path.join("campaign.json");
        let backup = path.join("previous.json");
        let mut warning = None;
        let new = !main.exists() && !backup.exists();
        let mut book = if new {
            // Import a single committed snapshot. Never mutate the previous version.
            let legacy = path
                .parent()
                .and_then(|parent| match path.file_name()?.to_str()? {
                    "Frontline" => {
                        let fleet = parent.join("Fleet");
                        if fleet.join("campaign.json").exists()
                            || fleet.join("previous.json").exists()
                        {
                            Some((fleet, "1.3"))
                        } else {
                            Some((parent.to_path_buf(), "1.2"))
                        }
                    }
                    "Fleet" => Some((parent.to_path_buf(), "1.2")),
                    _ => None,
                });
            if let Some((old, version)) = legacy
                && (old.join("campaign.json").exists() || old.join("previous.json").exists())
            {
                let load =
                    |name: &str| fs::read(old.join(name)).and_then(|bytes| Book::parse(&bytes));
                let prior = load("campaign.json")
                    .or_else(|_| load("previous.json"))
                    .map_err(|_| "旧存档无法读取，已保留原文件")?;
                warning = Some(format!("已接续 {version} 战役，原存档保留"));
                prior
            } else {
                Book::default()
            }
        } else {
            match fs::read(&main).and_then(|b| Book::parse(&b)) {
                Ok(data) => data,
                Err(_) => {
                    let good = fs::read(&backup)
                        .and_then(|b| Book::parse(&b))
                        .map_err(|_| "无法读取存档，已保护原文件")?;
                    if main.exists() {
                        fs::copy(&main, path.join(format!("unreadable-{}.json", now())))
                            .map_err(|e| e.to_string())?;
                    }
                    warning = Some("已恢复上一份存档，原文件另存保留".to_string());
                    good
                }
            }
        };
        book.schema = 3;
        let elapsed = book.resume(now());
        if warning.is_none() && elapsed >= 60 {
            warning = Some(format!("欢迎回港，已结算 {} 分钟进度", elapsed / 60));
        }
        if new {
            write_snapshot(&path, &book).map_err(|e| e.to_string())?;
        }
        let (tx, rx) = mpsc::channel::<Book>();
        let (ack, status) = mpsc::channel();
        let worker = thread::Builder::new()
            .name("campaign-save".into())
            .spawn(move || {
                while let Ok(mut latest) = rx.recv() {
                    for newer in rx.try_iter() {
                        latest = newer;
                    }
                    let _ = ack.send(write_snapshot(&path, &latest).map_err(|e| e.to_string()));
                }
            })
            .map_err(|e| e.to_string())?;
        Ok((
            Self {
                _lock: file,
                tx: Some(tx),
                status,
                worker: Some(worker),
            },
            book,
            warning,
        ))
    }
    pub fn request(&self, book: &Book) {
        let mut snapshot = book.clone();
        snapshot.elapsed_at = now();
        if let Some(tx) = &self.tx {
            let _ = tx.send(snapshot);
        }
    }
    pub fn poll(&self) -> Option<Result<(), String>> {
        self.status.try_iter().last()
    }
    pub fn finish(&mut self) {
        self.tx.take();
        if let Some(t) = self.worker.take() {
            let _ = t.join();
        }
    }
}
impl Drop for Writer {
    fn drop(&mut self) {
        self.finish();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slots_are_isolated_and_paused_saves_stay_frozen() {
        let mut b = Book::default();
        b.game.upgrade(0).unwrap();
        b.game.advance(2, false);
        b.switch(1, true, false);
        assert!(b.game.hard);
        b.game.advance(80, false);
        b.switch(0, false, false);
        assert_eq!(b.game.time, 2);
        assert!(b.game.jobs[0].is_some());
        b.paused = true;
        b.resume(b.elapsed_at + 800);
        assert_eq!(b.game.time, 2);
        b.paused = false;
        b.resume(b.elapsed_at + 90000);
        assert_eq!(b.game.time, 28802);
        assert_eq!(b.game.levels[0], 2);
        assert!(Book::parse(&serde_json::to_vec(&b).unwrap()).is_ok());
    }
    #[test]
    fn legacy_import_is_read_only_and_only_runs_once() {
        use crate::{combat::Field, game::Order, sea::sea_id, world::MILL};
        let mut legacy = Book {
            game: Game::new(false),
            paused: true,
            ..Book::default()
        };
        let plan = legacy.game.recommend(MILL, Order::Claim, 0, None);
        legacy.game.dispatch(plan).unwrap();
        let dt = legacy.game.marches[0].until;
        legacy.game.advance(dt, false);
        legacy.game.front.live[0].field = Field::Legacy;
        legacy.game.advance(2, false);
        let mut value = serde_json::to_value(&legacy).unwrap();
        value["schema"] = 1.into();
        let root = value.as_object_mut().unwrap();
        root.remove("view");
        root.remove("medals");
        root["game"].as_object_mut().unwrap().remove("ocean");
        root["game"]["marches"][0]
            .as_object_mut()
            .unwrap()
            .remove("passage");
        let battle = root["game"]["front"]["live"][0].as_object_mut().unwrap();
        for key in ["field", "focus", "special"] {
            battle.remove(key);
        }
        for key in ["opening", "focus", "restored", "special"] {
            battle["rounds"][0].as_object_mut().unwrap().remove(key);
        }
        let bytes = serde_json::to_vec(&value).unwrap();
        let folder =
            std::env::temp_dir().join(format!("harbor-import-{}-{}", std::process::id(), now()));
        fs::create_dir(&folder).unwrap();
        let old_file = folder.join("campaign.json");
        let dst = folder.join("Fleet");
        fs::write(&old_file, &bytes).unwrap();
        let (w, mut fleet, msg) = Writer::open(dst.clone()).unwrap();
        assert!(msg.is_some());
        assert_eq!(fleet.schema, 3);
        assert_eq!(fleet.view, sea_id(1));
        assert_eq!(fleet.game.front.live[0].field, Field::Legacy);
        assert_eq!(
            fleet.game.front.live[0].line,
            legacy.game.front.live[0].line
        );
        fleet.game.advance(100, false);
        assert!(fleet.game.validate());
        legacy.game.advance(100, false);
        assert_eq!(fleet.game.stationed, legacy.game.stationed);
        assert_eq!(fleet.game.front.casualties, legacy.game.front.casualties);
        fleet.medals[3] = 2;
        fleet.view = sea_id(3);
        w.request(&fleet);
        drop(w);
        assert_eq!(fs::read(&old_file).unwrap(), bytes);
        let (w, again, msg) = Writer::open(dst).unwrap();
        assert!(msg.is_none());
        assert_eq!(again.medals[3], 2);
        assert_eq!(again.view, sea_id(3));
        assert!(again.game.front.live.is_empty());
        assert_eq!(again.game.front.history.len(), 1);
        drop(w);
        fs::remove_dir_all(folder).unwrap();
    }
    #[test]
    fn front_import_prefers_fleet_and_keeps_inactive_slots_and_live_shipments() {
        use crate::{game::Order, sea::sea_id};
        let folder =
            std::env::temp_dir().join(format!("harbor-front-{}-{}", std::process::id(), now()));
        let fleet = folder.join("Fleet");
        let dst = folder.join("Frontline");
        fs::create_dir(&folder).unwrap();
        fs::create_dir(&fleet).unwrap();
        let mut b = Book {
            schema: 2,
            paused: true,
            ..Book::default()
        };
        b.switch(1, true, false);
        b.game.advance(12, false);
        b.switch(0, false, false);
        b.paused = true;
        b.medals = [3, 2, 1, 0, 0, 1];
        let p = b.game.recommend(sea_id(1), Order::Gather, 0, None);
        b.game.dispatch(p).unwrap();
        b.game.advance(4, false);
        let mut old = serde_json::to_value(&b).unwrap();
        old["game"].as_object_mut().unwrap().remove("field");
        let old = serde_json::to_vec(&old).unwrap();
        fs::write(folder.join("campaign.json"), "{}").unwrap();
        fs::write(fleet.join("campaign.json"), &old).unwrap();
        let (writer, mut loaded, msg) = Writer::open(dst.clone()).unwrap();
        assert!(msg.unwrap().contains("1.3"));
        assert_eq!(loaded.medals, b.medals);
        assert_eq!(loaded.game.marches.len(), 1);
        loaded.game.enter_field();
        loaded.game.advance(12, false);
        loaded.view = crate::world::HOME;
        let before = serde_json::to_vec(&loaded.game).unwrap();
        writer.request(&loaded);
        drop(writer);
        let (writer, mut reopened, _) = Writer::open(dst).unwrap();
        assert_eq!(serde_json::to_vec(&reopened.game).unwrap(), before);
        reopened.game.advance(100, true);
        assert_eq!(reopened.game.ocean.voyages, 1);
        assert_eq!(reopened.game.ocean.tickets, 3);
        assert!(reopened.game.validate());
        reopened.switch(1, false, false);
        reopened.game.enter_field();
        assert!(reopened.game.hard);
        assert_eq!(reopened.game.time, 12);
        assert_eq!(reopened.game.field.as_ref().unwrap().wave, 0);
        assert_eq!(fs::read(fleet.join("campaign.json")).unwrap(), old);
        drop(writer);
        fs::remove_dir_all(folder).unwrap();
    }
    #[test]
    fn rotation_preserves_a_valid_backup_and_single_writer() {
        let dir = std::env::temp_dir().join(format!("harbor-{}-{}", std::process::id(), now()));
        let (w, mut b, _) = Writer::open(dir.clone()).unwrap();
        assert!(Writer::open(dir.clone()).is_err());
        b.game.advance(8, false);
        w.request(&b);
        drop(w);
        b.game.advance(5, false);
        write_snapshot(&dir, &b).unwrap();
        fs::write(dir.join("campaign.json"), "{").unwrap();
        let (w, b, warn) = Writer::open(dir.clone()).unwrap();
        assert_eq!(b.game.time, 8);
        assert!(warn.is_some());
        drop(w);
        fs::remove_dir_all(dir).unwrap();
    }
}
