//! 변환이 끝난 GIF와 불러온 결과. 재생 중에는 변환하지 않고 이 장면들을 그대로 보낸다.
use super::{Speed, Violation};
use std::sync::Arc;

/// 대시보드에 보여 줄 변환 결과
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub width: u32,
    pub height: u32,
    pub frames: usize,
    /// 보정한 간격의 합(ms)
    pub loop_ms: u64,
    /// 변환한 장면의 평균 크기(바이트)
    pub average_bytes: usize,
    pub speed: Speed,
}

/// 458×196 팔레트 PNG 장면과 보정한 간격
#[derive(Debug)]
pub struct Animation {
    /// 불러올 때마다 새로 받는 번호. 같은 장면인지 내용 대신 번호로 비교한다.
    pub id: u64,
    frames: Vec<Arc<Vec<u8>>>,
    delays: Vec<u32>,
}

impl Animation {
    /// 장면과 간격의 수가 같고 장면이 하나 이상이어야 한다.
    pub fn new(id: u64, frames: Vec<Vec<u8>>, delays: Vec<u32>) -> Option<Self> {
        (!frames.is_empty() && frames.len() == delays.len()).then(|| Self {
            id,
            frames: frames.into_iter().map(Arc::new).collect(),
            delays,
        })
    }

    pub fn len(&self) -> usize {
        self.frames.len()
    }

    /// 장면 PNG
    pub fn frame(&self, index: usize) -> &Arc<Vec<u8>> {
        &self.frames[index % self.frames.len()]
    }

    /// 장면을 보여 줄 시간(ms)
    pub fn delay(&self, index: usize) -> u32 {
        self.delays[index % self.delays.len()]
    }
}

/// 한 프로필의 GIF를 불러온 결과. 런타임이 채우고 화면 구성이 읽는다.
#[derive(Clone, Debug)]
pub struct Loaded {
    pub profile: String,
    pub file: String,
    /// 대시보드가 파일을 바꿀 때마다 올리는 번호
    pub generation: u64,
    pub result: Result<Arc<Animation>, Failure>,
}

/// 불러오지 못한 이유. 기기는 일반 시계로 돌아간다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    Missing,
    Invalid(Violation),
}

impl Loaded {
    pub fn state(&self) -> &'static str {
        match &self.result {
            Ok(_) => "ok",
            Err(Failure::Missing) => "missing",
            Err(Failure::Invalid(_)) => "broken",
        }
    }
}
