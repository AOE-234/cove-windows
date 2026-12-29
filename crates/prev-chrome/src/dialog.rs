//! Windows' own file dialogs (through rfd). Call these while handling what the
//! reader did: each notes the window in front at once, and its dialog belongs
//! there even if another window has come forward by the time it opens.

use std::path::PathBuf;

use prev_windows::window::Owner;
use rfd::AsyncFileDialog;

use crate::filetype;

type Answer<T> = Result<T, String>;

const PDF: &[&str] = &["pdf"];
const SVG: &[&str] = &["svg", "svgz"];

/// Every photo type Cove opens, so the dialog never leaves one out.
pub(crate) fn photos() -> Vec<&'static str> {
    let others = [PDF, SVG, filetype::MARKDOWN_EXTENSIONS].concat();
    let types = filetype::EXTENSIONS.iter().copied();
    types.filter(|ext| !others.contains(ext)).collect()
}

/// The folder the last dialog ended in, where the next one starts;
/// Documents until then, rather than wherever Cove was started from.
static LAST_FOLDER: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

fn starting(front: Option<&Owner>) -> AsyncFileDialog {
    let dialog = match front {
        Some(window) => AsyncFileDialog::new().set_parent(window),
        None => AsyncFileDialog::new(),
    };
    match first_folder() {
        Some(folder) => dialog.set_directory(folder),
        None => dialog,
    }
}

fn first_folder() -> Option<PathBuf> {
    let last = LAST_FOLDER
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .clone();
    last.or_else(|| scramble_ui::desktop::documents().filter(|documents| documents.is_dir()))
}

/// Suggests `name`. Windows then needs to be told the kind of file, or a
/// name typed without an ending would stay without one.
fn naming(dialog: AsyncFileDialog, name: String) -> AsyncFileDialog {
    let dialog = match std::path::Path::new(&name).extension() {
        Some(ending) => {
            let ending = ending.to_string_lossy().into_owned();
            dialog.add_filter(format!("{} (*.{ending})", ending.to_uppercase()), &[ending])
        }
        None => dialog,
    };
    dialog.set_file_name(name)
}

fn remember(path: &std::path::Path) {
    let folder = if path.is_dir() {
        Some(path)
    } else {
        path.parent()
    };
    if let Some(folder) = folder {
        *LAST_FOLDER
            .lock()
            .unwrap_or_else(|poison| poison.into_inner()) = Some(folder.to_path_buf());
    }
}

/// Asks the user for files to open. Cancelling yields an empty list.
pub fn open_files() -> impl Future<Output = Answer<Vec<PathBuf>>> + Send {
    pick_documents(Owner::in_use(), true)
}

pub fn open_selection(folder: bool) -> impl Future<Output = Answer<Vec<PathBuf>>> + Send {
    let front = Owner::in_use();
    async move {
        if folder {
            let chosen = pick_folder(front, "Open Folder".into(), None).await?;
            Ok(opened(chosen))
        } else {
            pick_documents(front, true).await
        }
    }
}

/// Not for a folder chosen in Settings: no document is opened from there.
fn opened(folder: Option<PathBuf>) -> Vec<PathBuf> {
    folder.iter().for_each(|folder| remember(folder));
    folder.into_iter().collect()
}

pub fn open_split_file() -> impl Future<Output = Answer<Vec<PathBuf>>> + Send {
    pick_documents(Owner::in_use(), false)
}

async fn pick(picker: AsyncFileDialog, several: bool) -> Vec<PathBuf> {
    let files = if several {
        picker.pick_files().await.unwrap_or_default()
    } else {
        picker.pick_file().await.into_iter().collect()
    };
    let paths = files.iter().map(|file| file.path().to_path_buf());
    paths.collect()
}

async fn pick_documents(front: Option<Owner>, several: bool) -> Answer<Vec<PathBuf>> {
    let photos = photos();
    let all: Vec<&str> = [PDF, &photos, SVG, filetype::MARKDOWN_EXTENSIONS].concat();
    let picker = starting(front.as_ref())
        .set_title(crate::fl!("dialog-open"))
        .add_filter(crate::fl!("dialog-filter-all"), &all)
        .add_filter(crate::fl!("dialog-filter-pdf"), PDF)
        .add_filter(crate::fl!("dialog-filter-images"), &photos)
        .add_filter(crate::fl!("dialog-filter-svg"), SVG)
        .add_filter(
            crate::fl!("dialog-filter-markdown"),
            filetype::MARKDOWN_EXTENSIONS,
        );
    let files = pick(picker, several).await;
    if let Some(first) = files.first() {
        remember(first);
    }
    Ok(files)
}

/// Asks for a folder, starting in `current`. Cancelling yields `None`.
pub fn choose_folder(
    title: String,
    current: Option<PathBuf>,
) -> impl Future<Output = Answer<Option<PathBuf>>> + Send {
    pick_folder(Owner::in_use(), title, current)
}

async fn pick_folder(
    front: Option<Owner>,
    title: String,
    current: Option<PathBuf>,
) -> Answer<Option<PathBuf>> {
    let mut dialog = starting(front.as_ref()).set_title(title);
    if let Some(current) = current {
        dialog = dialog.set_directory(current);
    }
    let folder = dialog.pick_folder().await;
    Ok(folder.map(|folder| folder.path().to_path_buf()))
}

/// Asks where to save a file, suggesting `name`. Cancelling yields `None`.
pub fn save_file(
    title: String,
    name: String,
) -> impl Future<Output = Answer<Option<PathBuf>>> + Send {
    save_file_in(title, name, None)
}

/// The same, starting in `folder` rather than where the last file went.
pub fn save_file_in(
    title: String,
    name: String,
    folder: Option<PathBuf>,
) -> impl Future<Output = Answer<Option<PathBuf>>> + Send {
    let front = Owner::in_use();
    async move {
        let mut dialog = naming(starting(front.as_ref()), name).set_title(title);
        if let Some(folder) = folder {
            dialog = dialog.set_directory(folder);
        }
        let path = dialog.save_file().await;
        let path = path.map(|file| file.path().to_path_buf());
        if let Some(path) = &path {
            remember(path);
        }
        Ok(path)
    }
}

/// Asks for programs, with shortcuts to them. Cancelling yields none.
pub fn pick_apps(title: String, many: bool) -> impl Future<Output = Vec<PathBuf>> + Send {
    let front = prev_windows::window::in_use();
    async move {
        crate::bg::spawn(move || {
            let apps = prev_windows::share::pick_programs(front, &title, "Apps", many);
            // Their names and icons are known by the time they are listed.
            crate::share::look_at(&apps);
            apps
        })
        .await
        .unwrap_or_default()
    }
}

/// Converts a local `file://` URI to a path, decoding percent escapes.
pub fn file_uri_to_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let path = rest.strip_prefix("localhost").unwrap_or(rest);
    // Windows writes a server's name first, and a drive after a slash.
    let (path, server) = match path.strip_prefix('/') {
        Some(path) => (path, ""),
        None => (path, "//"),
    };
    let mut bytes = Vec::with_capacity(path.len());
    let mut input = path.bytes();
    while let Some(byte) = input.next() {
        if byte == b'%' {
            let high = input
                .next()
                .and_then(|digit| (digit as char).to_digit(16))?;
            let low = input
                .next()
                .and_then(|digit| (digit as char).to_digit(16))?;
            bytes.push((high * 16 + low) as u8);
        } else {
            bytes.push(byte);
        }
    }
    bytes.splice(..0, server.bytes());
    path_from_bytes(bytes)
}

fn path_from_bytes(bytes: Vec<u8>) -> Option<PathBuf> {
    let path = PathBuf::from(String::from_utf8(bytes).ok()?.replace('/', "\\"));
    // `C:folder` would be wherever that drive was left last.
    path.is_absolute().then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_offers_every_photo_cove_opens_and_nothing_else_as_a_photo() {
        let photos = photos();
        for missed in [
            "jpe", "jfif", "3fr", "dcr", "erf", "iiq", "kdc", "mef", "mos", "mrw", "rwl",
        ] {
            assert!(photos.contains(&missed), "{missed} is left out");
        }
        for ext in filetype::EXTENSIONS {
            let photo = !["pdf", "svg", "svgz"].contains(ext)
                && !filetype::MARKDOWN_EXTENSIONS.contains(ext);
            assert_eq!(photos.contains(ext), photo, "{ext}");
        }
    }

    #[test]
    fn the_next_panel_starts_in_the_folder_opened_last() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().to_path_buf();
        assert_eq!(opened(Some(folder.clone())), std::slice::from_ref(&folder));
        assert_eq!(first_folder(), Some(folder.clone()));
        assert!(opened(None).is_empty());
        assert_eq!(first_folder(), Some(folder));
    }

    #[test]
    fn decodes_file_uris() {
        for (uri, path) in [
            ("file:///C:/work/a%20b.pdf", r"C:\work\a b.pdf"),
            ("file://localhost/C:/work/x.png", r"C:\work\x.png"),
            ("file:///D:/%C3%A9t%C3%A9.jpg", r"D:\été.jpg"),
            ("file://server/share/x.pdf", r"\\server\share\x.pdf"),
        ] {
            assert_eq!(file_uri_to_path(uri), Some(PathBuf::from(path)), "{uri}");
        }
        for uri in [
            "https://example.com/x.pdf",
            "file:///bad%zz",
            "file:///cut%4",
            "file:///C:x.pdf",
        ] {
            assert_eq!(file_uri_to_path(uri), None, "{uri}");
        }
    }
}
