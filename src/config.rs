//! 설정 파일 읽기. 일반 실행, 스냅샷, 대시보드 저장소가 함께 쓴다.

use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::path::Path;

/// 파일이 없으면 빈 설정을, JSON 객체가 아니면 오류를 돌려준다.
pub fn load_config(path: &Path) -> Result<Value> {
    match std::fs::read(path) {
        Ok(d) => {
            let v: Value = serde_json::from_slice(&d)
                .with_context(|| format!("invalid JSON in {}", path.display()))?;
            if !v.is_object() {
                bail!("config must be a JSON object");
            }
            Ok(v)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(json!({})),
        Err(e) => Err(e).with_context(|| format!("cannot read {}", path.display())),
    }
}
