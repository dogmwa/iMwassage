//! Everything an account holds, in one file closed with a password. The format is a plain `tar` inside `age`
//! (age-encryption.org): other tools can open it, even if this project no longer exists.
use anyhow::{Context, Result, bail, ensure};
use imessage_database::rusqlite::Connection;
use std::{
    fs,
    io::{Read, Write},
    path::{Component, Path, PathBuf},
};

const README: &str = "This is a backup made by iMwassage.
archive.db holds the messages, in the SQLite format. The files folder holds photos, videos and other files.
To put it back: imwassage restore <this file> <account>
";

/// A copy of the archive, removed once it is no longer needed.
struct Copy(PathBuf);
impl Drop for Copy {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

pub fn close(password: &str, out: impl Write) -> Result<age::stream::StreamWriter<impl Write>> {
    let mut key = age::scrypt::Recipient::new(password.to_string().into());
    // 128 MB of memory for each try: slow to guess, and still possible on a small machine
    key.set_work_factor(17);
    Ok(age::Encryptor::with_recipients(std::iter::once(&key as _))?.wrap_output(out)?)
}

/// Writes the backup of the account whose folder is `home`. Without `files`, only the messages.
pub fn write(db: &std::sync::Mutex<Connection>, home: &Path, files: bool, password: &str, out: impl Write) -> Result<()> {
    let copy = Copy(home.join(format!("backup-{}.db", crate::auth::code())));
    db.lock()
        .unwrap_or_else(|e| e.into_inner())
        .execute("VACUUM INTO ?1", [copy.0.to_string_lossy()])?;
    let mut tar = tar::Builder::new(close(password, out)?);
    let mut h = tar::Header::new_gnu();
    h.set_size(README.len() as u64);
    h.set_mode(0o600);
    tar.append_data(&mut h, "README.txt", README.as_bytes())?;
    tar.append_path_with_name(&copy.0, "archive.db")?;
    drop(copy);
    let root = home.join("files");
    if files && root.exists() {
        for folder in fs::read_dir(&root)? {
            for f in fs::read_dir(folder?.path())? {
                let path = f?.path();
                if good(path.strip_prefix(home)?) {
                    tar.append_path_with_name(&path, path.strip_prefix(home)?)?;
                }
            }
        }
    }
    tar.into_inner()?.finish()?.flush()?;
    Ok(())
}

/// Only names that the server itself writes: `archive.db` and `files/xx/<id>.original`.
fn good(path: &Path) -> bool {
    let parts: Vec<&str> = path
        .components()
        .map(|c| match c {
            Component::Normal(n) => n.to_str().unwrap_or(""),
            _ => "",
        })
        .collect();
    match parts[..] {
        ["archive.db"] => true,
        ["files", folder, name] => {
            let id = name.strip_suffix(".original").or(name.strip_suffix(".preview"));
            folder.len() <= 2 && crate::sync::is_guid(folder) && id.is_some_and(crate::sync::is_guid)
        }
        _ => false,
    }
}

/// Puts a backup in `to`, a new folder. A file that was cut or changed is refused.
pub fn read(from: impl Read, password: &str, to: &Path) -> Result<()> {
    let mut key = age::scrypt::Identity::new(password.to_string().into());
    key.set_max_work_factor(20);
    let plain = match age::Decryptor::new(from).context("this is not a backup")?.decrypt(std::iter::once(&key as _)) {
        Ok(p) => p,
        Err(age::DecryptError::DecryptionFailed | age::DecryptError::NoMatchingKeys) => bail!("wrong password"),
        Err(e) => return Err(e.into()),
    };
    fs::create_dir_all(to)?;
    let mut tar = tar::Archive::new(plain);
    for entry in tar.entries()? {
        let mut entry = entry?;
        let path = entry.path()?.into_owned();
        if !entry.header().entry_type().is_file() || !good(&path) {
            continue;
        }
        let target = to.join(&path);
        fs::create_dir_all(target.parent().context("folder")?)?;
        std::io::copy(&mut entry, &mut fs::File::create(target)?)?;
    }
    // reading to the end is what proves that nothing is missing
    std::io::copy(&mut tar.into_inner(), &mut std::io::sink())?;
    fs::create_dir_all(to.join("inbox"))?;
    ensure!(to.join("archive.db").exists(), "no messages in this backup");
    let mut db = crate::store::open(&to.join("archive.db"))?;
    let state: String = db.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    ensure!(state == "ok", "damaged archive: {state}");
    let tx = db.transaction()?;
    // the Macs that come next are not those of the past
    tx.execute("DELETE FROM present", [])?;
    let have: Vec<String> = tx
        .prepare("SELECT guid FROM files WHERE have=1")?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    for guid in have {
        // a file left out of the backup is asked again to the Mac
        if !file(to, &guid, "original").exists() {
            tx.execute("UPDATE files SET have=0, preview=NULL WHERE guid=?1", [guid])?;
        }
    }
    Ok(tx.commit()?)
}

pub fn file(home: &Path, guid: &str, kind: &str) -> PathBuf {
    let end = guid.get(guid.len().saturating_sub(2)..).unwrap_or("x").to_lowercase();
    home.join("files").join(end).join(format!("{guid}.{kind}"))
}

/// From the command line. What the account held before is kept aside, never erased.
pub fn restore(from: &Path, home: &Path, password: &str, now: i64) -> Result<Option<PathBuf>> {
    let new = home.with_extension("new");
    let _ = fs::remove_dir_all(&new);
    let source = std::io::BufReader::new(fs::File::open(from).with_context(|| from.display().to_string())?);
    if let Err(e) = read(source, password, &new) {
        let _ = fs::remove_dir_all(&new);
        return Err(e);
    }
    let old = home.with_extension(format!("before-{now}"));
    let kept = home.exists();
    if kept {
        fs::rename(home, &old)?;
    }
    fs::rename(&new, home)?;
    // with sudo, the files must still belong to the one who runs the server
    use std::os::unix::fs::MetadataExt;
    let top = fs::metadata(home.parent().and_then(Path::parent).context("folder")?)?;
    own(home, top.uid(), top.gid())?;
    Ok(kept.then_some(old))
}
fn own(path: &Path, uid: u32, gid: u32) -> Result<()> {
    use std::os::unix::fs::{MetadataExt, lchown};
    let m = fs::symlink_metadata(path)?;
    if (m.uid(), m.gid()) != (uid, gid) {
        lchown(path, Some(uid), Some(gid))?;
    }
    if m.is_dir() {
        for f in fs::read_dir(path)? {
            own(&f?.path(), uid, gid)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn there_and_back() {
        let dir = std::env::temp_dir().join(format!("imwassage-backup-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let (home, back) = (dir.join("users/1"), dir.join("users/2"));
        fs::create_dir_all(home.join("files/ab")).unwrap();
        fs::create_dir_all(home.join("inbox")).unwrap();
        let db = crate::store::open(&home.join("archive.db")).unwrap();
        crate::store::set(&db, "version", "7").unwrap();
        db.execute_batch("INSERT INTO files(guid,size,sticker,have) VALUES('x-ab',3,0,1),('y-cd',3,0,1); INSERT INTO present VALUES('old','m')")
            .unwrap();
        fs::write(home.join("files/ab/x-ab.original"), b"abc").unwrap();
        fs::write(home.join("files/ab/x-ab.original.part"), b"no").unwrap();
        let mut out = Vec::new();
        write(&std::sync::Mutex::new(db), &home, true, "a long password", &mut out).unwrap();
        assert!(!out.windows(10).any(|w| w == b"archive.db"));
        assert_eq!(
            fs::read_dir(&home)
                .unwrap()
                .filter(|f| f.as_ref().unwrap().file_name().to_string_lossy().starts_with("backup"))
                .count(),
            0
        );

        assert!(read(&out[..], "another one", &dir.join("a")).unwrap_err().to_string().contains("password"));
        assert!(read(&out[..out.len() - 9], "a long password", &dir.join("b")).is_err());
        let file = dir.join("one.age");
        fs::write(&file, &out).unwrap();
        assert!(restore(&file, &back, "a long password", 5).unwrap().is_none());
        assert_eq!(fs::read(back.join("files/ab/x-ab.original")).unwrap(), b"abc");
        assert!(!back.join("files/ab/x-ab.original.part").exists());
        let db = crate::store::open(&back.join("archive.db")).unwrap();
        assert_eq!(crate::store::get(&db, "version").unwrap().as_deref(), Some("7"));
        let n = |sql: &str| db.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap();
        assert_eq!((n("SELECT count(*) FROM present"), n("SELECT count(*) FROM files WHERE have=1")), (0, 1));
        // a second time: the first one is kept aside
        let old = restore(&file, &back, "a long password", 6).unwrap().unwrap();
        assert!(old.join("archive.db").exists());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn nothing_leaves_the_folder() {
        for bad in [
            "../archive.db",
            "/archive.db",
            "files/../archive.db",
            "files/ab/x",
            "files/ab/../x.original",
            "other.db",
        ] {
            assert!(!good(Path::new(bad)), "{bad}");
        }
        assert!(good(Path::new("files/ab/at_0_x-ab.original")));
    }
}
