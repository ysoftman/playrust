//! 진행 기록: 마지막으로 본 레슨과 다 푼 레슨을 파일에 남겨 다음 실행 때 그 레슨에서 이어 간다.
//! 레슨은 번호 대신 id(파일명 stem)로 남겨 레슨이 추가·삭제돼도 다른 레슨으로 어긋나지 않는다

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Progress {
    /// 마지막으로 본 레슨 id
    pub lesson: Option<String>,
    /// 다 푼 레슨 id (레슨 순서)
    pub done: Vec<String>,
}

impl Progress {
    /// 기록 파일을 읽는다. 파일이 없으면 `Ok(None)`
    pub fn load(path: &Path) -> Result<Option<Self>, String> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        toml::from_str(&text)
            .map(Some)
            .map_err(|e| format!("{}: {e}", path.display()))
    }

    /// 상위 폴더를 만들고 임시 파일에 쓴 뒤 이름을 바꾼다 (쓰다 끊겨도 이전 기록이 깨지지 않게)
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let text = toml::to_string(self).map_err(|e| e.to_string())?;
        let fail = |e: io::Error| format!("{}: {e}", path.display());
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(fail)?;
        }
        let tmp = path.with_extension("toml.tmp");
        fs::write(&tmp, text).map_err(fail)?;
        fs::rename(&tmp, path).map_err(fail)
    }

    /// 기본 기록 파일 `$XDG_STATE_HOME/playrust/progress.toml`
    /// (XDG_STATE_HOME 이 없으면 `~/.local/state/playrust/progress.toml`)
    pub fn default_path() -> Option<PathBuf> {
        state_path(std::env::var_os("XDG_STATE_HOME"), std::env::var_os("HOME"))
    }
}

fn state_path(xdg_state: Option<OsString>, home: Option<OsString>) -> Option<PathBuf> {
    let base = match xdg_state.filter(|dir| !dir.is_empty()) {
        Some(dir) => PathBuf::from(dir),
        None => PathBuf::from(home.filter(|dir| !dir.is_empty())?).join(".local/state"),
    };
    Some(base.join("playrust/progress.toml"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 테스트마다 따로 쓰는 임시 폴더 (끝나면 지운다)
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir()
                .join(format!("playrust-progress-{name}-{}", std::process::id()));
            fs::remove_dir_all(&dir).ok();
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).ok();
        }
    }

    #[test]
    fn save_then_load_round_trips() {
        let tmp = TempDir::new("round-trip");
        // 없는 상위 폴더도 만든다
        let path = tmp.0.join("nested/progress.toml");
        assert_eq!(Progress::load(&path), Ok(None));

        let progress = Progress {
            lesson: Some("03-types".into()),
            done: vec!["01-hello".into(), "02-variables".into()],
        };
        progress.save(&path).unwrap();
        assert_eq!(Progress::load(&path), Ok(Some(progress.clone())));
        assert!(!path.with_extension("toml.tmp").exists());

        // 덮어쓰기
        let next = Progress {
            lesson: Some("04-functions".into()),
            ..progress
        };
        next.save(&path).unwrap();
        assert_eq!(Progress::load(&path), Ok(Some(next)));
    }

    #[test]
    fn load_fills_missing_fields_and_reports_broken_file() {
        let tmp = TempDir::new("broken");
        let path = tmp.0.join("progress.toml");
        fs::create_dir_all(&tmp.0).unwrap();

        // 빈 파일, 모르는 필드는 기본값으로 (나중 버전이 남긴 기록도 읽는다)
        fs::write(&path, "future = 1\n").unwrap();
        assert_eq!(Progress::load(&path), Ok(Some(Progress::default())));

        fs::write(&path, "lesson = [").unwrap();
        let err = Progress::load(&path).unwrap_err();
        assert!(err.contains("progress.toml"), "{err}");
    }

    #[test]
    fn state_path_prefers_xdg_then_home() {
        let path = |xdg: Option<&str>, home: Option<&str>| {
            state_path(xdg.map(OsString::from), home.map(OsString::from))
        };
        assert_eq!(
            path(Some("/state"), Some("/home/me")),
            Some(PathBuf::from("/state/playrust/progress.toml"))
        );
        assert_eq!(
            path(Some(""), Some("/home/me")),
            Some(PathBuf::from(
                "/home/me/.local/state/playrust/progress.toml"
            ))
        );
        assert_eq!(
            path(None, Some("/home/me")),
            Some(PathBuf::from(
                "/home/me/.local/state/playrust/progress.toml"
            ))
        );
        assert_eq!(path(None, None), None);
        assert_eq!(path(None, Some("")), None);
    }
}
