//! Writing a file so that a crash cannot truncate it, and the folder an application keeps its settings in.

use std::path::{Path, PathBuf};

use crate::product::Product;

/// Write `bytes` to `path` through a temporary and a rename, so a crash cannot truncate the file.
///
/// `task-1922` B7. Every file Unluminous remembers anything in was one `std::fs::write`:
/// `settings.conf`, `recent.txt`, `session.txt`, a project's `workspace.conf` and its two lists,
/// `space.conf`, `highlights.txt`, `breakpoints.conf` and the instance file. A `write` truncates the
/// file and then fills it, so a crash, a power cut or a full disk between those two leaves the file
/// empty or half written -- and every one of these is read at startup, so what a person loses is the
/// state of the thing they were in the middle of.
///
/// The temporary is in the **same folder** as the target, because a rename is only atomic within one
/// file system and a temporary directory is very often on another one. Its name carries the process
/// id, so two Unluminous windows writing the same settings file cannot take each other's temporary.
/// `sync_all` before the rename is what makes the bytes really be on the disk rather than in the
/// operating system's cache when the rename makes them visible.
///
/// On Windows `std::fs::rename` is `MoveFileEx` with `MOVEFILE_REPLACE_EXISTING`, so replacing an
/// existing file needs nothing extra. When the rename is refused the temporary is taken away again,
/// so a folder does not fill with them, and the old file is left exactly as it was.
pub fn write_atomically(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    write_through_a_temporary(path, bytes, false)
}

/// The same, for a file nobody else on this machine should be able to read.
///
/// `task-1984` S5. The instance file carries the token that drives the editor, and it was written at
/// the umask's own mode and tightened to `0o600` afterwards -- so on macOS and Linux there is a
/// window, however short, during which another local user can read it, and the temporary's name was
/// predictable enough to be waited for. The mode goes on at `File::create` instead, so the file has
/// it from its first byte and there is nothing to tighten afterwards.
///
/// On Windows there is no mode to set: a file inherits the folder's access control list, and the
/// instance folder is under the person's own profile. This is the same function there.
pub fn write_atomically_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    write_through_a_temporary(path, bytes, true)
}

/// A number no other write in this process is using.
///
/// The process id alone is not enough: two threads writing the same file name in one process share
/// it, so both make the same temporary, one renames it away and the other's rename finds nothing.
/// Two Unluminous **windows** are two processes and were the case the process id was for; two
/// threads are the case this is for, and the suite is full of them.
fn next_temporary() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

fn write_through_a_temporary(
    path: &Path,
    bytes: &[u8],
    // Read only where there is a mode to set, which is why it carries an underscore on Windows
    // rather than the two forms being written out twice.
    #[cfg_attr(not(unix), allow(unused_variables))] private: bool,
) -> std::io::Result<()> {
    use std::io::Write;

    let folder = path.parent().unwrap_or_else(|| Path::new("."));
    let name = path.file_name().map(|name| name.to_string_lossy().into_owned());
    let name = name.unwrap_or_else(|| "unluminous".to_owned());
    let temporary = folder.join(format!("{name}.tmp-{}-{}", std::process::id(), next_temporary()));

    let written = (|| -> std::io::Result<()> {
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        if private {
            use std::os::unix::fs::OpenOptionsExt as _;
            options.mode(0o600);
        }
        let mut file = options.open(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()
    })();
    if let Err(problem) = written {
        let _ = std::fs::remove_file(&temporary);
        return Err(problem);
    }
    if let Err(problem) = std::fs::rename(&temporary, path) {
        let _ = std::fs::remove_file(&temporary);
        return Err(problem);
    }
    Ok(())
}

/// Write a file somebody else's program reads, through a temporary and a rename.
///
/// `task-1984` A10. `write_atomically` above is about the files Unluminous remembers itself in;
/// this is about the files that hold a person's **code**, which `task-1922` B7 left as one
/// `std::fs::write` each: a rename across forty files, a Replace All, a file move. A `write`
/// truncates and then fills, so a crash or a full disk in the middle of one of those leaves a source
/// file at zero length -- and the buffer it was built from has already gone, because the file was
/// never open.
///
/// It is the same mechanism under a name that says which question it is answering, so the source
/// test in this module can tell one from the other.
pub fn write_a_source_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    write_atomically(path, bytes)
}

/// Where the operating system expects an application to keep its settings.
///
/// macOS puts them in `Library/Application Support`, Windows in the roaming application data folder, and
/// everywhere else follows the directory specification, which is `XDG_CONFIG_HOME` when it is set and
/// `~/.config` when it is not. With no home directory at all the current folder is used, so that the
/// application still runs.
///
/// @param product - whose folder; it is named by the product's name on macOS and Windows and by its id elsewhere
pub fn settings_folder(product: &Product) -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    if cfg!(target_os = "macos") {
        if let Some(home) = home {
            return home.join("Library/Application Support").join(product.name);
        }
    }
    if cfg!(target_os = "windows") {
        if let Some(data) = std::env::var_os("APPDATA") {
            return PathBuf::from(data).join(product.name);
        }
    }
    if let Some(config) = std::env::var_os("XDG_CONFIG_HOME") {
        return PathBuf::from(config).join(product.id);
    }
    match home {
        Some(home) => home.join(".config").join(product.id),
        None => PathBuf::from(format!(".{}", product.id)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_products_never_share_a_settings_folder() {
        let other = Product { name: "Blank", id: "blank", ..Product::UNLUMINOUS };
        let (ours, theirs) = (settings_folder(&Product::UNLUMINOUS), settings_folder(&other));
        assert_ne!(ours, theirs);
        let last =
            theirs.file_name().expect("a folder of its own").to_string_lossy().to_lowercase();
        assert_eq!(last, "blank");
    }
}
