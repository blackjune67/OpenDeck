//! GIF 파일 보관: `<media>/<프로필 ID>/<파일>`.
//!
//! 기본 위치는 `~/Library/Application Support/OpenDeck/media`다. `OPENDECK_MEDIA_DIR`이 있으면
//! 그 폴더를 쓴다(테스트가 실제 폴더를 건드리지 않게 한다). 프로필 ID와 파일 이름은 손으로
//! 고칠 수 있는 설정에서 오므로, 경로 구분자나 `..` 없는 이름만 받고 보관 폴더 밖은 다루지 않는다.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

const ENV: &str = "OPENDECK_MEDIA_DIR";

/// 보관 폴더. 시작할 때 한 번 정해 런타임과 대시보드에 넘긴다.
pub fn root(home: &Path) -> PathBuf {
    std::env::var_os(ENV)
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join("Library/Application Support/OpenDeck/media"))
}

/// 프로필 ID: 영문·숫자·`_`·`-` 1~32자
pub fn valid_id(id: &str) -> bool {
    (1..=32).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// 파일 이름: 영문·숫자·`_`·`-`·`.` 1~64자, `.`으로 시작하지 않는다.
pub fn valid_file(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "invalid media name")
}

#[derive(Clone, Debug)]
pub struct Store {
    root: PathBuf,
}

impl Store {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    fn folder(&self, id: &str) -> io::Result<PathBuf> {
        if !valid_id(id) {
            return Err(invalid());
        }
        Ok(self.root.join(id))
    }

    pub fn file(&self, id: &str, name: &str) -> io::Result<PathBuf> {
        if !valid_file(name) {
            return Err(invalid());
        }
        Ok(self.folder(id)?.join(name))
    }

    pub fn read(&self, id: &str, name: &str) -> io::Result<Vec<u8>> {
        fs::read(self.file(id, name)?)
    }

    /// 임시 파일에 쓴 뒤 이름을 바꿔, 읽는 쪽이 반쯤 쓴 파일을 보지 않게 한다.
    pub fn save(&self, id: &str, name: &str, bytes: &[u8]) -> io::Result<()> {
        let path = self.file(id, name)?;
        let folder = self.folder(id)?;
        fs::create_dir_all(&folder)?;
        let mut temp = tempfile::NamedTempFile::new_in(&folder)?;
        io::Write::write_all(&mut temp, bytes)?;
        temp.persist(path).map_err(|err| err.error)?;
        Ok(())
    }

    /// 프로필 폴더를 지운다. 없으면 그대로 둔다. 링크면 링크만 지운다.
    pub fn remove(&self, id: &str) -> io::Result<()> {
        let folder = self.folder(id)?;
        match fs::symlink_metadata(&folder) {
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(err),
            Ok(meta) if meta.is_dir() => fs::remove_dir_all(&folder),
            Ok(_) => fs::remove_file(&folder),
        }
    }

    /// `to` 폴더를 비우고 `from`의 파일을 복사한다. 하위 폴더와 링크는 건너뛴다.
    pub fn copy(&self, from: &str, to: &str) -> io::Result<()> {
        let source = self.folder(from)?;
        let target = self.folder(to)?;
        self.remove(to)?;
        let entries = match fs::read_dir(&source) {
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
            other => other?,
        };
        fs::create_dir_all(&target)?;
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name();
            let Some(name) = name.to_str().filter(|name| valid_file(name)) else {
                continue;
            };
            if entry.file_type()?.is_file() {
                fs::copy(entry.path(), target.join(name))?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_with_separators_or_dots_up_are_refused() {
        for id in ["A", "B", "P12", "a_b-c"] {
            assert!(valid_id(id), "{id}");
        }
        for id in ["", "..", ".", "a/b", "a\\b", "A.B", &"x".repeat(33), "é"] {
            assert!(!valid_id(id), "{id}");
        }
        for name in ["wide.gif", "a-b_c.gif"] {
            assert!(valid_file(name), "{name}");
        }
        for name in ["", ".", "..", ".hidden", "../x.gif", "a/b.gif", "a\0.gif"] {
            assert!(!valid_file(name), "{name}");
        }
    }

    #[test]
    fn save_copy_and_remove_stay_inside_the_media_folder() {
        let dir = tempfile::tempdir().unwrap();
        let outside = dir.path().join("outside");
        fs::create_dir(&outside).unwrap();
        fs::write(outside.join("keep.gif"), b"keep").unwrap();
        let store = Store::new(dir.path().join("media"));

        store.save("A", "wide.gif", b"one").unwrap();
        store.save("A", "wide.gif", b"two").unwrap();
        assert_eq!(store.read("A", "wide.gif").unwrap(), b"two");
        assert_eq!(fs::read_dir(dir.path().join("media/A")).unwrap().count(), 1);

        store.save("B", "old.gif", b"stale").unwrap();
        store.copy("A", "B").unwrap();
        assert_eq!(store.read("B", "wide.gif").unwrap(), b"two");
        assert!(store.read("B", "old.gif").is_err(), "the copy replaces B");
        store.copy("Z", "B").unwrap();
        assert!(
            !dir.path().join("media/B").exists(),
            "copying nothing empties B"
        );

        for bad in ["..", "../outside", ""] {
            assert!(store.remove(bad).is_err());
            assert!(store.save(bad, "wide.gif", b"x").is_err());
            assert!(store.copy("A", bad).is_err());
        }
        assert!(store.save("A", "../../outside/keep.gif", b"x").is_err());
        std::os::unix::fs::symlink(&outside, dir.path().join("media/L")).unwrap();
        store.remove("L").unwrap();
        assert_eq!(fs::read(outside.join("keep.gif")).unwrap(), b"keep");

        store.remove("A").unwrap();
        store.remove("A").unwrap();
        assert!(!dir.path().join("media/A").exists());
    }
}
