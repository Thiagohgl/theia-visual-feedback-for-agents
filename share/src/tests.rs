use super::*;
use image::Rgba;

fn sample() -> [Point; 2] {
    [
        Point {
            start: 0,
            end: 4250,
            note: "Center the label. ".into(),
            image: RgbaImage::from_pixel(2, 1, Rgba([255, 0, 0, 255])),
        },
        Point {
            start: 4250,
            end: 63530,
            note: "".into(),
            image: RgbaImage::from_pixel(1, 2, Rgba([0, 0, 255, 255])),
        },
    ]
}

fn fixture() -> (TempDir, Store) {
    let dir = Builder::new()
        .prefix("Theia # Ångström 100% ")
        .tempdir()
        .unwrap();
    let mut store = Store::open(&dir.path().join("Sessions")).unwrap();
    store.begin().unwrap();
    (dir, store)
}

#[test]
fn notes_match_images() -> Result<()> {
    let (dir, store) = fixture();
    let points = sample();
    let saved = store.export(dir.path(), &points)?;
    let markdown = fs::read_to_string(saved.join(NOTES))?;
    assert!(markdown.contains("## Point 1 (00:00.000–00:04.250)\n\nCenter the label."));
    assert!(markdown.contains("## Point 2 (00:04.250–01:03.530)\n\nNo note provided."));
    assert!(markdown.contains("![Screenshot for point 1 at 00:04.250](point-001.png)"));
    assert!(markdown.contains("![Screenshot for point 2 at 01:03.530](point-002.png)"));
    for (index, point) in points.iter().enumerate() {
        let path = saved.join(screenshot(index + 1));
        assert_eq!(image::open(path)?.into_rgba8(), point.image);
    }
    store.share(&points, "notes", |item| {
        let Payload::Text(text) = item else {
            panic!("Expected plain text")
        };
        assert!(text.contains("point-001.png (Screenshot for point 1 at 00:04.250)"));
        assert!(text.contains("point-002.png (Screenshot for point 2 at 01:03.530)"));
        assert!(!text.contains("##"));
        Ok(())
    })?;
    assert_eq!(timestamp(3_600_001), "60:00.001");
    assert_eq!(screenshot(1000), "point-1000.png");
    Ok(())
}

#[test]
fn copies_ordered_files() -> Result<()> {
    let (_dir, store) = fixture();
    let expected = [NOTES, "point-001.png", "point-002.png"];
    for (action, names) in [("feedback", &expected[..]), ("images", &expected[1..])] {
        let mut copied = None;
        store.share(&sample(), action, |item| {
            let Payload::Files(files) = item else {
                panic!("Expected a list of files")
            };
            copied = Some(files);
            Ok(())
        })?;
        let root = store.active.as_ref().unwrap();
        assert_eq!(
            copied.unwrap(),
            names.iter().map(|name| root.join(name)).collect::<Vec<_>>()
        );
    }
    let active = store.active.as_ref().unwrap();
    fs::write(active.join("other.png"), "unrelated")?;
    store.share(&sample()[..1], "feedback", |_| Ok(()))?;
    assert!(!active.join("point-002.png").exists());
    assert!(active.join("other.png").exists());
    Ok(())
}

#[test]
fn invalid_batch_does_not_copy() -> Result<()> {
    let (dir, store) = fixture();
    let mut points = sample();
    let previous = write_feedback(store.active.as_ref().unwrap(), &points)?;
    let before = fs::read(&previous[0])?;
    points[0].note = "Unsaved change".into();
    points[1].image = RgbaImage::new(0, 0);
    assert!(
        store
            .share(&points, "feedback", |_| panic!("Unexpected write"))
            .is_err()
    );
    assert!(store.export(dir.path(), &points).is_err());
    assert_eq!(fs::read(&previous[0])?, before);
    assert_eq!(fs::read_dir(dir.path())?.count(), 1);
    points[1].start = points[1].end + 1;
    assert!(
        store
            .share(&points, "notes", |_| panic!("Unexpected write"))
            .is_err()
    );
    assert!(
        store
            .share(&[], "images", |_| panic!("Unexpected write"))
            .is_err()
    );
    assert!(
        store
            .share(&sample(), "drag", |_| panic!("Unexpected write"))
            .is_err()
    );
    assert!(check_files(&[]).is_err());
    assert!(check_files(&[previous[0].clone(), dir.path().to_owned()]).is_err());
    assert!(check_files(&[previous[0].clone(), dir.path().join("missing")]).is_err());
    assert!(check_files(&[PathBuf::from("relative")]).is_err());
    Ok(())
}

#[test]
fn cleanup_preserves_exports() -> Result<()> {
    let (dir, mut store) = fixture();
    let old = store.active.clone().unwrap();
    store.share(&sample(), "feedback", |_| Ok(()))?;
    fs::write(old.join("recording.webm"), "old recording")?;
    let unowned = store.root.join("session-Ab0123");
    fs::create_dir(&unowned)?;
    fs::write(unowned.join(MARKER), "other application")?;
    let first = store.export(dir.path(), &sample())?;
    let second = store.export(dir.path(), &sample())?;
    assert_ne!(first, second);
    assert!(store.export(&old, &sample()).is_err());
    assert!(store.export(&store.root, &sample()).is_err());
    store.begin()?;
    assert!(!old.exists());
    assert!(unowned.exists());
    for save in [first, second] {
        assert!(save.join(NOTES).is_file());
        assert!(save.join("point-001.png").is_file());
        assert!(save.join("point-002.png").is_file());
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn cleanup_rejects_symlinks() -> Result<()> {
    use std::os::unix::fs::symlink;
    let (dir, mut store) = fixture();
    let old = store.active.clone().unwrap();
    let export = store.export(dir.path(), &sample())?;
    fs::write(export.join(MARKER), OWNER)?;
    symlink(&export, store.root.join("session-123456"))?;
    symlink(&export, old.join("keep"))?;
    let alias = dir.path().join("alias");
    symlink(&old, &alias)?;
    assert!(store.export(&alias, &sample()).is_err());
    let file_alias = dir.path().join("alias.png");
    symlink(export.join("point-001.png"), &file_alias)?;
    assert!(check_files(&[file_alias]).is_err());
    let impostor = store.root.join("session-123457");
    fs::create_dir(&impostor)?;
    symlink(export.join(MARKER), impostor.join(MARKER))?;
    store.begin()?;
    assert!(impostor.is_dir());
    assert!(!old.exists());
    assert!(export.join(NOTES).is_file());
    let moved = dir.path().join("moved");
    fs::rename(&store.root, &moved)?;
    symlink(&moved, &store.root)?;
    assert!(store.check_root().is_err());
    assert!(Store::open(&store.root).is_err());
    Ok(())
}
