//! Feedback filenames follow the recording order and stay the same in text and Markdown.
use anyhow::{Context, Result, bail, ensure};
use image::RgbaImage;
use same_file::Handle;
use std::{
    fs,
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};
use tempfile::{Builder, NamedTempFile, TempDir};

#[derive(Clone, Debug)]
pub struct Point {
    /// Milliseconds on the recording clock. The screenshot is taken at the end of the point.
    pub start: u64,
    pub end: u64,
    pub note: String,
    pub image: RgbaImage,
}

const MARKER: &str = ".theia-session";
const OWNER: &[u8] = b"Theia automatic recording v1\n";
const NOTES: &str = "feedback.md";

struct Store {
    root: PathBuf,
    identity: Handle,
    active: Option<PathBuf>,
}

static SESSIONS: Mutex<Option<Store>> = Mutex::new(None);
// X11 needs a live selection owner until the receiving app asks for the data.
static CLIPBOARD: Mutex<Option<arboard::Clipboard>> = Mutex::new(None);

fn with_store<T>(f: impl FnOnce(&mut Store) -> Result<T>) -> Result<T, String> {
    let run = || -> Result<T> {
        let mut guard = SESSIONS
            .lock()
            .map_err(|_| anyhow::anyhow!("Recording storage is unavailable."))?;
        if guard.is_none() {
            let config = dirs::config_dir().context("Cannot locate the application folder.")?;
            *guard = Some(Store::open(&config.join("Theia").join("Sessions"))?);
        }
        let store = guard.as_mut().unwrap();
        store.check_root()?;
        f(store)
    };
    run().map_err(|e| format!("{e:#}"))
}

/// Call only after capture starts successfully. Locked files are retried at the next start.
pub fn clear() -> Result<(), String> {
    with_store(Store::begin)
}

/// Copies one batch of files, copies plain text, or saves an independent export in Downloads.
pub fn share(points: &[Point], action: &str) -> Result<String, String> {
    with_store(|store| store.share(points, action, copy))
}

enum Payload {
    Text(String),
    Files(Vec<PathBuf>),
}

fn copy(payload: Payload) -> Result<()> {
    let mut slot = CLIPBOARD
        .lock()
        .map_err(|_| anyhow::anyhow!("Clipboard is unavailable."))?;
    if slot.is_none() {
        *slot = Some(arboard::Clipboard::new()?);
    }
    let clipboard = slot.as_mut().unwrap();
    match payload {
        Payload::Text(text) => clipboard.set_text(text)?,
        Payload::Files(files) => clipboard.set().file_list(&files)?,
    }
    Ok(())
}

impl Store {
    fn open(root: &Path) -> Result<Self> {
        fs::create_dir_all(root)?;
        ensure!(
            root.symlink_metadata()?.is_dir(),
            "The recording folder must be a real directory."
        );
        Ok(Self {
            root: root.canonicalize()?,
            identity: Handle::from_path(root)?,
            active: None,
        })
    }

    fn check_root(&self) -> Result<()> {
        ensure!(
            self.root.symlink_metadata()?.is_dir()
                && self.root.canonicalize()? == self.root
                && Handle::from_path(&self.root)? == self.identity,
            "The recording folder has moved."
        );
        Ok(())
    }

    fn begin(&mut self) -> Result<()> {
        let next = private_folder(&self.root, "session-")?;
        fs::File::create_new(next.path().join(MARKER))?.write_all(OWNER)?;
        self.active = Some(next.keep());
        // Remove the marker last, so a partially deleted session is still eligible for cleanup.
        let mut failures = Vec::new();
        for entry in fs::read_dir(&self.root)? {
            let path = entry?.path();
            if Some(&path) != self.active.as_ref()
                && owned(&path)
                && let Err(e) = prune(&path)
            {
                failures.push(format!("{} ({e})", path.display()));
            }
        }
        ensure!(
            failures.is_empty(),
            "Could not remove earlier recordings: {}",
            failures.join(", ")
        );
        Ok(())
    }

    fn share(
        &self,
        points: &[Point],
        action: &str,
        send: impl FnOnce(Payload) -> Result<()>,
    ) -> Result<String> {
        ensure!(!points.is_empty(), "There are no feedback points.");
        for point in points {
            ensure!(
                point.end >= point.start,
                "A feedback point ends before it starts."
            );
        }
        match action {
            "notes" => {
                send(Payload::Text(format_notes(points, false)))?;
                Ok("Notes copied.".into())
            }
            "images" | "feedback" => {
                let active = self
                    .active
                    .as_ref()
                    .filter(|dir| owned(dir))
                    .context("Start a recording before copying files.")?;
                let mut files = write_feedback(active, points)?;
                if action == "images" {
                    files.remove(0);
                }
                check_files(&files)?;
                send(Payload::Files(files))?;
                Ok(if action == "images" {
                    "Screenshots copied."
                } else {
                    "Feedback copied."
                }
                .into())
            }
            "export" => {
                let downloads = dirs::download_dir()
                    .or_else(|| dirs::home_dir().map(|dir| dir.join("Downloads")))
                    .context("Cannot locate Downloads.")?;
                fs::create_dir_all(&downloads)?;
                let saved = self.export(&downloads, points)?;
                Ok(format!(
                    "Saved to Downloads/{}",
                    saved.file_name().unwrap().to_string_lossy()
                ))
            }
            _ => bail!("Unknown sharing action."),
        }
    }

    fn export(&self, parent: &Path, points: &[Point]) -> Result<PathBuf> {
        let parent = parent.canonicalize()?;
        ensure!(
            !parent.starts_with(&self.root),
            "Save outside the automatic recordings folder."
        );
        let folder = private_folder(&parent, "Theia feedback-")?;
        write_feedback(folder.path(), points)?;
        Ok(folder.keep())
    }
}

fn private_folder(parent: &Path, prefix: &str) -> Result<TempDir> {
    let mut builder = Builder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(fs::Permissions::from_mode(0o700));
    }
    Ok(builder.prefix(prefix).rand_bytes(6).tempdir_in(parent)?)
}

fn owned(folder: &Path) -> bool {
    let marker = folder.join(MARKER);
    folder
        .file_name()
        .and_then(|s| s.to_str())
        .and_then(|s| s.strip_prefix("session-"))
        .is_some_and(|id| id.len() == 6 && id.bytes().all(|b| b.is_ascii_alphanumeric()))
        && folder.symlink_metadata().is_ok_and(|m| m.is_dir())
        && marker
            .symlink_metadata()
            .is_ok_and(|m| m.is_file() && m.len() == OWNER.len() as u64)
        && fs::read(marker).is_ok_and(|data| data == OWNER)
}

fn prune(folder: &Path) -> Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        if entry.file_name() == MARKER {
            continue;
        }
        if entry.file_type()?.is_dir() {
            fs::remove_dir_all(entry.path())?;
        } else {
            fs::remove_file(entry.path())?;
        }
    }
    fs::remove_file(folder.join(MARKER))?;
    fs::remove_dir(folder)?;
    Ok(())
}

fn check_files(files: &[PathBuf]) -> Result<()> {
    ensure!(!files.is_empty(), "There are no files to copy.");
    for path in files {
        ensure!(
            path.is_absolute() && path.to_str().is_some() && path.symlink_metadata()?.is_file(),
            "Invalid feedback file."
        );
        path.canonicalize()?;
    }
    Ok(())
}

fn timestamp(ms: u64) -> String {
    format!("{:02}:{:02}.{:03}", ms / 60_000, ms / 1000 % 60, ms % 1000)
}

fn screenshot(number: usize) -> String {
    format!("point-{number:03}.png")
}

fn format_notes(points: &[Point], markdown: bool) -> String {
    let mut result = String::from(if markdown {
        "# Feedback\n"
    } else {
        "Feedback\n"
    });
    for (index, point) in points.iter().enumerate() {
        let number = index + 1;
        let end = timestamp(point.end);
        let heading = format!("Point {number} ({}–{end})", timestamp(point.start));
        let caption = format!("Screenshot for point {number} at {end}");
        let file = screenshot(number);
        let note = point.note.trim();
        let note = if note.is_empty() {
            "No note provided."
        } else {
            note
        };
        if markdown {
            result.push_str(&format!(
                "\n## {heading}\n\n{note}\n\n![{caption}]({file})\n"
            ));
        } else {
            result.push_str(&format!("\n{heading}\n{note}\n\n{file} ({caption})\n"));
        }
    }
    result
}

fn write_feedback(dir: &Path, points: &[Point]) -> Result<Vec<PathBuf>> {
    let mut paths = vec![dir.join(NOTES)];
    let mut staged = Vec::with_capacity(points.len());
    for (index, point) in points.iter().enumerate() {
        ensure!(!point.image.is_empty(), "A screenshot is empty.");
        let mut file = NamedTempFile::new_in(dir)?;
        {
            let mut writer = BufWriter::new(&mut file);
            point.image.write_to(&mut writer, image::ImageFormat::Png)?;
            writer.flush()?;
        }
        paths.push(dir.join(screenshot(index + 1)));
        staged.push(file.into_temp_path());
    }
    let mut notes = NamedTempFile::new_in(dir)?;
    notes.write_all(format_notes(points, true).as_bytes())?;
    for (file, path) in staged.into_iter().zip(&paths[1..]) {
        file.persist(path)?;
    }
    notes.persist(&paths[0])?;
    // Drop surplus screenshots if the next copy contains fewer points.
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if let Some(name) = entry.file_name().to_str()
            && let Some(number) = name
                .strip_prefix("point-")
                .and_then(|s| s.strip_suffix(".png"))
                .and_then(|n| n.parse::<usize>().ok())
            && number > points.len()
            && name == screenshot(number)
            && entry.file_type()?.is_file()
        {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(paths)
}

#[cfg(test)]
mod tests;
