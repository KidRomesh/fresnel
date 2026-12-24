//! The wallpaper library: knows every picture in your folder, its size, its
//! colours and a small copy of it, so picking one never has to wait.
use crate::ini::write_atomic;
use crate::palette::{self, Seed};
use anyhow::{Context, Result, bail};
use image::{DynamicImage, ImageDecoder, ImageReader};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

const KINDS: [&str; 6] = ["jpg", "jpeg", "png", "webp", "bmp", "gif"];
/// Folders inside folders, but not forever.
const DEPTH: u8 = 4;
/// Bump when an entry starts meaning something else.
const VERSION: u32 = 1;
const THUMB: (u32, u32) = (960, 600);

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Wall {
    pub path: PathBuf,
    /// File size and date: if either changes, it is read again.
    pub stamp: (u64, u64),
    pub width: u32,
    pub height: u32,
    pub seed: Seed,
    pub thumb: PathBuf,
}

#[derive(Serialize, Deserialize, Default)]
struct Shelf {
    version: u32,
    walls: Vec<Wall>,
    /// Files that can't be read, so they aren't tried on every scan.
    broken: Vec<(PathBuf, (u64, u64))>,
}

#[derive(Debug, Default, PartialEq)]
pub struct Report {
    pub total: usize,
    pub added: usize,
    pub removed: usize,
    pub unreadable: Vec<PathBuf>,
}

pub struct Library {
    pub folder: PathBuf,
    cache: PathBuf,
    /// Fresnel's own pictures, if they are installed.
    own: Option<PathBuf>,
    /// Show them? They stay indexed either way, so switching is instant.
    show_own: bool,
}

pub fn stamp(f: &Path) -> (u64, u64) {
    fs::metadata(f).map_or((0, 0), |m| {
        let t = m
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs());
        (m.len(), t)
    })
}

/// FNV-1a: short, stable names for the small copies.
fn name_for(path: &Path, stamp: (u64, u64)) -> String {
    use std::os::unix::ffi::OsStrExt;
    let more = [stamp.0.to_le_bytes(), stamp.1.to_le_bytes()].concat();
    let h = path
        .as_os_str()
        .as_bytes()
        .iter()
        .chain(&more)
        .fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
            (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
        });
    format!("{h:016x}.jpg")
}

fn walk(dir: &Path, depth: u8, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let path = e.path();
        if e.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        // metadata() follows links, so a linked picture counts too.
        match fs::metadata(&path) {
            Ok(m) if m.is_dir() && depth > 0 => walk(&path, depth - 1, out),
            Ok(m)
                if m.is_file()
                    && path
                        .extension()
                        .is_some_and(|x| KINDS.iter().any(|k| x.eq_ignore_ascii_case(k))) =>
            {
                out.push(path)
            }
            _ => {}
        }
    }
}

/// Open a picture the right way up (phones store "turn me" notes in photos).
fn open(path: &Path) -> Result<DynamicImage> {
    let mut decoder = ImageReader::open(path)?
        .with_guessed_format()?
        .into_decoder()?;
    let turn = decoder.orientation()?;
    let mut img = DynamicImage::from_decoder(decoder)?;
    img.apply_orientation(turn);
    Ok(img)
}

fn read(path: &Path, stamp: (u64, u64), thumbs: &Path) -> Result<Wall> {
    let img = open(path)?;
    let small = img.thumbnail(THUMB.0, THUMB.1);
    let thumb = thumbs.join(name_for(path, stamp));
    let mut jpg = Vec::new();
    small
        .to_rgb8()
        .write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(
            &mut jpg, 86,
        ))?;
    write_atomic(&thumb, &jpg)?;
    Ok(Wall {
        path: path.to_owned(),
        stamp,
        width: img.width(),
        height: img.height(),
        seed: palette::seed_from_image(&small),
        thumb,
    })
}

impl Library {
    pub fn new(folder: PathBuf, cache: PathBuf) -> Self {
        Library {
            folder,
            cache,
            own: None,
            show_own: false,
        }
    }

    pub fn with_own(mut self, own: Option<PathBuf>, show: bool) -> Self {
        self.own = own;
        self.show_own = show;
        self
    }

    pub fn has_own(&self) -> bool {
        self.own.is_some()
    }

    fn is_own(&self, p: &Path) -> bool {
        self.own.as_ref().is_some_and(|o| p.starts_with(o)) && !p.starts_with(&self.folder)
    }

    fn shelf(&self) -> Shelf {
        // Only a cache: if it is missing, old or damaged, start again.
        fs::read(self.cache.join("walls.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Shelf>(&b).ok())
            .filter(|s| s.version == VERSION)
            .unwrap_or_default()
    }

    /// Everything known right now, without looking at the disk again.
    pub fn walls(&self) -> Vec<Wall> {
        self.shelf()
            .walls
            .into_iter()
            .filter(|w| w.path.starts_with(&self.folder) || (self.show_own && self.is_own(&w.path)))
            .collect()
    }

    /// Bring the library up to date. Reads only what is new or changed.
    pub fn scan(&self) -> Result<Report> {
        if !self.folder.is_dir() && !(self.show_own && self.has_own()) {
            bail!(
                "there is no folder at {}\nChoose one with: fresnel wall folder DIR",
                self.folder.display()
            );
        }
        let thumbs = self.cache.join("thumbs");
        fs::create_dir_all(&thumbs)?;
        let old = self.shelf();
        let known: HashMap<&Path, &Wall> =
            old.walls.iter().map(|w| (w.path.as_path(), w)).collect();
        let bad: HashSet<(&Path, (u64, u64))> =
            old.broken.iter().map(|(p, s)| (p.as_path(), *s)).collect();

        let mut files = Vec::new();
        walk(&self.folder, DEPTH, &mut files);
        if let Some(own) = self.own.as_ref().filter(|o| !o.starts_with(&self.folder)) {
            walk(own, 0, &mut files);
        }
        let (mut walls, mut broken, mut todo) = (Vec::new(), Vec::new(), Vec::new());
        for f in files {
            let s = stamp(&f);
            match known.get(f.as_path()) {
                Some(w) if w.stamp == s && w.thumb.exists() => walls.push((*w).clone()),
                _ if bad.contains(&(f.as_path(), s)) => broken.push((f, s)),
                _ => todo.push((f, s)),
            }
        }

        // Half the cores: quick, but the desktop stays smooth meanwhile.
        let workers = std::thread::available_parallelism()
            .map_or(1, |n| n.get().div_ceil(2))
            .min(todo.len());
        let next = AtomicUsize::new(0);
        let done = Mutex::new((Vec::new(), Vec::new()));
        std::thread::scope(|scope| {
            for _ in 0..workers {
                scope.spawn(|| {
                    while let Some((f, s)) = todo.get(next.fetch_add(1, Ordering::Relaxed)) {
                        let result = read(f, *s, &thumbs);
                        let mut d = done.lock().unwrap();
                        match result {
                            Ok(w) => d.0.push(w),
                            Err(_) => d.1.push((f.clone(), *s)),
                        }
                    }
                });
            }
        });
        let (fresh, failed) = done.into_inner().unwrap();
        let report = Report {
            total: walls
                .iter()
                .chain(&fresh)
                .filter(|w| self.show_own || !self.is_own(&w.path))
                .count(),
            added: fresh.len(),
            removed: old.walls.iter().filter(|w| !w.path.exists()).count(),
            unreadable: failed.iter().map(|(p, _)| p.clone()).collect(),
        };
        walls.extend(fresh);
        broken.extend(failed);
        // Your pictures first, then ours.
        walls.sort_by_cached_key(|w| {
            (
                self.is_own(&w.path),
                w.path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_lowercase()),
                w.path.clone(),
            )
        });

        let keep: HashSet<&Path> = walls.iter().map(|w| w.thumb.as_path()).collect();
        for e in fs::read_dir(&thumbs)?.flatten() {
            if !keep.contains(e.path().as_path()) {
                let _ = fs::remove_file(e.path());
            }
        }
        let shelf = Shelf {
            version: VERSION,
            walls,
            broken,
        };
        write_atomic(&self.cache.join("walls.json"), &serde_json::to_vec(&shelf)?)?;
        Ok(report)
    }

    /// Find a picture by path, by file name, or by part of its name.
    pub fn find(&self, what: &str) -> Result<Wall> {
        // Fresnel's own pictures move when it goes from your home to a package.
        let gone = Path::new(what);
        let what = match gone.file_name().and_then(|n| n.to_str()) {
            Some(name) if gone.is_absolute() && !gone.exists() => name,
            _ => what,
        };
        if let Ok(full) = fs::canonicalize(what)
            && full.is_file()
        {
            if let Some(w) = self
                .walls()
                .into_iter()
                .find(|w| w.path == full && w.stamp == stamp(&full))
            {
                return Ok(w);
            }
            // Outside the library: read it on the spot.
            let dir = self.cache.join("guest");
            let _ = fs::remove_dir_all(&dir);
            return read(&full, stamp(&full), &dir)
                .with_context(|| format!("{} is not a picture I can read", full.display()));
        }
        let lower = what.to_lowercase();
        let name = |w: &Wall| {
            w.path
                .file_name()
                .map(|n| n.to_string_lossy().to_lowercase())
                .unwrap_or_default()
        };
        let all = self.walls();
        if let Some(w) = all.iter().find(|w| name(w) == lower) {
            return Ok(w.clone());
        }
        let hits: Vec<&Wall> = all.iter().filter(|w| name(w).contains(&lower)).collect();
        match hits[..] {
            [one] => Ok(one.clone()),
            [] => bail!("no wallpaper matches '{what}'"),
            _ => bail!(
                "'{what}' matches {} wallpapers: {}",
                hits.len(),
                hits.iter()
                    .take(5)
                    .map(|w| name(w))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        }
    }

    /// The one `step` places after `now`, going round at the ends.
    pub fn neighbour(&self, now: Option<&Path>, step: isize) -> Result<Wall> {
        let all = self.walls();
        if all.is_empty() {
            bail!("no wallpapers in {}", self.folder.display());
        }
        let at = now.and_then(|n| all.iter().position(|w| w.path == n));
        let i = match at {
            Some(i) => (i as isize + step).rem_euclid(all.len() as isize),
            None => 0,
        };
        Ok(all[i as usize].clone())
    }

    /// What to hang the very first time: your first picture, or our best one.
    pub fn welcome(&self) -> Option<Wall> {
        let all = self.walls();
        let first = all.first()?;
        if self.is_own(&first.path) {
            let best = all.iter().find(|w| w.path.ends_with("Neon Coast.jpg"));
            return best.or(Some(first)).cloned();
        }
        Some(first.clone())
    }

    /// Any one except the current.
    pub fn surprise(&self, now: Option<&Path>) -> Result<Wall> {
        let mut all = self.walls();
        if all.len() > 1 {
            all.retain(|w| Some(w.path.as_path()) != now);
        }
        if all.is_empty() {
            bail!("no wallpapers in {}", self.folder.display());
        }
        // The hasher's random seed is all the randomness this needs.
        use std::hash::{BuildHasher, RandomState};
        let i = RandomState::new().hash_one(0u8) as usize % all.len();
        Ok(all.swap_remove(i))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};

    fn setup(name: &str) -> Library {
        let root =
            std::env::temp_dir().join(format!("fresnel-walls-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("pics/more/.hidden")).unwrap();
        Library::new(root.join("pics"), root.join("cache"))
    }
    fn paint(path: &Path, c: [u8; 3], w: u32, h: u32) {
        RgbImage::from_pixel(w, h, Rgb(c)).save(path).unwrap();
    }

    #[test]
    fn scans_only_what_changed() {
        let l = setup("scan");
        paint(&l.folder.join("b.png"), [200, 40, 40], 300, 200);
        paint(&l.folder.join("A one #1%.JPG"), [40, 60, 200], 2400, 1500);
        paint(&l.folder.join("more/c.webp"), [40, 200, 90], 100, 100);
        paint(&l.folder.join("more/.hidden/d.png"), [1, 2, 3], 10, 10);
        fs::write(l.folder.join("broken.jpg"), b"not a picture").unwrap();
        fs::write(l.folder.join("notes.txt"), b"hello").unwrap();

        let r = l.scan().unwrap();
        assert_eq!((r.total, r.added, r.unreadable.len()), (3, 3, 1));
        let walls = l.walls();
        let names: Vec<_> = walls
            .iter()
            .map(|w| w.path.file_name().unwrap().to_str().unwrap())
            .collect();
        assert_eq!(names, ["A one #1%.JPG", "b.png", "c.webp"]);
        assert_eq!((walls[0].width, walls[0].height), (2400, 1500));
        assert!(walls.iter().all(|w| w.thumb.exists()));
        assert_eq!(
            l.scan().unwrap(),
            Report {
                total: 3,
                ..Default::default()
            }
        );

        fs::remove_file(l.folder.join("b.png")).unwrap();
        paint(&l.folder.join("e.png"), [9, 9, 9], 20, 20);
        let r = l.scan().unwrap();
        assert_eq!((r.total, r.added, r.removed), (3, 1, 1));
        assert_eq!(fs::read_dir(l.cache.join("thumbs")).unwrap().count(), 3);

        fs::write(l.cache.join("walls.json"), b"{damaged").unwrap();
        assert_eq!(l.scan().unwrap().added, 3);
    }

    #[test]
    fn our_own_pictures_come_and_go() {
        let l = setup("own");
        let own = l.cache.parent().unwrap().join("ours");
        fs::create_dir_all(&own).unwrap();
        paint(&own.join("Neon Coast.jpg"), [200, 40, 120], 64, 40);
        paint(&own.join("Aurora.jpg"), [40, 200, 120], 64, 40);
        let with = |folder: &Path, show| {
            Library::new(folder.to_owned(), l.cache.clone()).with_own(Some(own.clone()), show)
        };
        // Nothing of your own yet, not even a folder: ours is the welcome.
        let nowhere = with(Path::new("/nonexistent"), true);
        assert_eq!(nowhere.scan().unwrap().total, 2);
        assert!(nowhere.welcome().unwrap().path.ends_with("Neon Coast.jpg"));
        assert!(with(Path::new("/nonexistent"), false).scan().is_err());
        // With pictures of yours, those come first.
        paint(&l.folder.join("zebra.png"), [9, 9, 9], 30, 20);
        assert_eq!(
            with(&l.folder, true).scan().unwrap(),
            Report {
                total: 3,
                added: 1,
                ..Default::default()
            }
        );
        assert!(
            with(&l.folder, true)
                .welcome()
                .unwrap()
                .path
                .ends_with("zebra.png")
        );
        assert_eq!(with(&l.folder, true).walls().len(), 3);
        assert_eq!(with(&l.folder, false).walls().len(), 1);
        // Switching doesn't read anything again.
        assert_eq!(
            with(&l.folder, false).scan().unwrap(),
            Report {
                total: 1,
                ..Default::default()
            }
        );
        assert_eq!(with(&l.folder, true).walls().len(), 3);
    }

    #[test]
    fn finding_and_stepping() {
        let l = setup("find");
        for (n, c) in [
            ("car red.png", [200, 0, 0]),
            ("car blue.png", [0, 0, 200]),
            ("lake.png", [0, 90, 90]),
        ] {
            paint(&l.folder.join(n), c, 64, 64);
        }
        l.scan().unwrap();
        assert!(l.find("LAKE").unwrap().path.ends_with("lake.png"));
        assert!(l.find("car red.png").unwrap().path.ends_with("car red.png"));
        assert!(
            l.find("car")
                .unwrap_err()
                .to_string()
                .contains("2 wallpapers")
        );
        assert!(l.find("moon").is_err());
        let first = l.neighbour(None, 1).unwrap();
        let last = l.neighbour(Some(&first.path), -1).unwrap();
        assert!(first.path.ends_with("car blue.png") && last.path.ends_with("lake.png"));
        for _ in 0..30 {
            assert_ne!(l.surprise(Some(&first.path)).unwrap().path, first.path);
        }
    }
}
