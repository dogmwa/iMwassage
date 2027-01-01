//! What the Mac sends: a copy of the database cut in blocks, then the files, then the contacts.
//! Only blocks that changed travel, so a sync every few minutes stays small.
use crate::auth::hex;
use anyhow::{Result, bail};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

pub const BLOCK: usize = 256 * 1024;

#[derive(Deserialize)]
pub struct Manifest {
    pub size: u64,
    pub blocks: Vec<String>,
}

pub fn is_hash(h: &str) -> bool {
    h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

/// Becomes a file name: nothing in it may lead out of the folder.
pub fn is_guid(g: &str) -> bool {
    (1..=128).contains(&g.len()) && !g.starts_with('.') && !g.contains("..") && g.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

fn blocks_of(path: &Path) -> HashSet<String> {
    let Ok(mut f) = fs::File::open(path) else { return HashSet::new() };
    let mut out = HashSet::new();
    let mut buf = Vec::with_capacity(BLOCK);
    loop {
        buf.clear();
        match Read::by_ref(&mut f).take(BLOCK as u64).read_to_end(&mut buf) {
            Ok(0) | Err(_) => return out,
            Ok(_) => out.insert(hex(&Sha256::digest(&buf))),
        };
    }
}

impl Manifest {
    pub fn check(&self) -> Result<()> {
        if self.blocks.is_empty() || self.blocks.len() > 200_000 || !self.blocks.iter().all(|b| is_hash(b)) {
            bail!("bad manifest");
        }
        if self.size.div_ceil(BLOCK as u64) != self.blocks.len() as u64 {
            bail!("size and blocks do not match");
        }
        Ok(())
    }

    /// Blocks neither in the copy we have nor already received.
    pub fn missing(&self, current: &Path, inbox: &Path) -> Vec<&String> {
        let have = blocks_of(current);
        let mut asked = HashSet::new();
        self.blocks
            .iter()
            .filter(|b| !have.contains(*b) && !inbox.join(b.as_str()).exists() && asked.insert(*b))
            .collect()
    }

    /// Puts the blocks back together. Every block is checked again on the way.
    pub fn assemble(&self, current: &Path, inbox: &Path) -> Result<PathBuf> {
        let out = current.with_extension("new");
        let mut target = fs::File::create(&out)?;
        let mut old = std::collections::HashMap::new();
        if let Ok(mut f) = fs::File::open(current) {
            let (mut buf, mut at) = (Vec::new(), 0u64);
            loop {
                buf.clear();
                let n = Read::by_ref(&mut f).take(BLOCK as u64).read_to_end(&mut buf)?;
                if n == 0 {
                    break;
                }
                old.insert(hex(&Sha256::digest(&buf)), (at, n));
                at += n as u64;
            }
        }
        let mut current_file = fs::File::open(current).ok();
        let mut size = 0;
        for b in &self.blocks {
            let data = match fs::read(inbox.join(b)) {
                Ok(d) => d,
                Err(_) => {
                    let (Some((at, n)), Some(f)) = (old.get(b), current_file.as_mut()) else {
                        bail!("block missing")
                    };
                    use std::io::{Seek, SeekFrom};
                    f.seek(SeekFrom::Start(*at))?;
                    let mut d = vec![0; *n];
                    f.read_exact(&mut d)?;
                    d
                }
            };
            if hex(&Sha256::digest(&data)) != *b {
                bail!("block damaged");
            }
            size += data.len() as u64;
            target.write_all(&data)?;
        }
        if size != self.size {
            bail!("wrong size");
        }
        target.sync_all()?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cut(data: &[u8]) -> Manifest {
        Manifest {
            size: data.len() as u64,
            blocks: data.chunks(BLOCK).map(|b| hex(&Sha256::digest(b))).collect(),
        }
    }
    #[test]
    fn only_changed_blocks_travel() {
        let dir = std::env::temp_dir().join(format!("imwassage-test-{}", std::process::id()));
        let inbox = dir.join("in");
        fs::create_dir_all(&inbox).unwrap();
        let current = dir.join("chat.db");
        let mut data: Vec<u8> = (0..BLOCK * 3 + 77).map(|i| (i * 7 / 3) as u8 ^ (i >> 9) as u8).collect();
        fs::write(&current, &data).unwrap();
        data[BLOCK + 5] ^= 255;
        data.extend([1, 2, 3]);
        let m = cut(&data);
        m.check().unwrap();
        let missing: Vec<String> = m.missing(&current, &inbox).into_iter().cloned().collect();
        assert_eq!(missing.len(), 2);
        assert!(m.assemble(&current, &inbox).is_err());
        for (i, b) in data.chunks(BLOCK).enumerate() {
            if missing.contains(&m.blocks[i]) {
                fs::write(inbox.join(&m.blocks[i]), b).unwrap();
            }
        }
        assert_eq!(fs::read(m.assemble(&current, &inbox).unwrap()).unwrap(), data);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn names_cannot_leave_the_folder() {
        assert!(
            !is_guid("../x")
                && !is_guid("a/b")
                && !is_guid("")
                && !is_guid("..")
                && !is_guid(".a")
                && is_guid("at_0_3F2504E0-4F89")
                && is_guid("at_1-sticker.png_3F25")
        );
        assert!(!is_hash("zz"));
    }
}
