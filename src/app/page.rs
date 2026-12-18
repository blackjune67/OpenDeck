//! 페이지 종류와 이동 규칙. 저장 파일·스냅샷 인자·웹 응답은 [`Page::id`]의 숫자를 쓴다.

/// 앱 안의 화면
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Page {
    Home,
    Summary,
    /// 요약에서 연 서비스 상세, 또는 `page:2`로 직접 연 한도 비교
    Limits,
    Machines,
    Stocks,
    MachineDetail,
}

impl Page {
    pub const ALL: [Page; 6] = [
        Page::Home,
        Page::Summary,
        Page::Limits,
        Page::Machines,
        Page::Stocks,
        Page::MachineDetail,
    ];

    /// 일반 기능 순환. 한도는 요약의 상세라 끼지 않는다.
    const CYCLE: [Page; 3] = [Page::Summary, Page::Machines, Page::Stocks];

    /// 한도는 순환 대상에는 없지만 요약과 같은 전환 설정을 따른다.
    pub fn uses_feature_switching(self) -> bool {
        self == Page::Limits || Self::CYCLE.contains(&self)
    }

    /// 외부 ID
    pub fn id(self) -> u8 {
        match self {
            Page::Home => 0,
            Page::Summary => 1,
            Page::Limits => 2,
            Page::Machines => 4,
            Page::Stocks => 6,
            Page::MachineDetail => 17,
        }
    }

    /// 상위 화면. 홈의 상위는 폴더 경로가 정하므로 홈 자신이다.
    /// `detail`은 요약에서 서비스를 골라 연 한도 상세인지다.
    pub fn parent(self, detail: bool) -> Page {
        match self {
            Page::Limits if detail => Page::Summary,
            Page::MachineDetail => Page::Machines,
            Page::Home | Page::Summary | Page::Limits | Page::Machines | Page::Stocks => Page::Home,
        }
    }

    /// 일반 기능 순환에서 `d`칸 옮긴 화면. 순환 밖의 화면은 다음이면 처음, 이전이면 마지막으로 간다.
    /// 한도는 요약과 머신 사이에 있다.
    pub fn step(self, d: i8) -> Page {
        let cycle = &Self::CYCLE;
        let position = match self {
            Page::Limits => return if d < 0 { Page::Summary } else { Page::Machines },
            Page::Summary | Page::Machines | Page::Stocks => {
                cycle.iter().position(|p| *p == self).map(|i| i as i8)
            }
            Page::Home | Page::MachineDetail => None,
        };
        let p = position.unwrap_or(if d > 0 { -1 } else { 0 });
        cycle[(p + d).rem_euclid(cycle.len() as i8) as usize]
    }
}

impl TryFrom<u8> for Page {
    type Error = u8;

    /// 모르는 번호는 그대로 돌려준다. 홈으로 바꾸지 않는다.
    fn try_from(id: u8) -> Result<Self, u8> {
        Page::ALL.into_iter().find(|p| p.id() == id).ok_or(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip_and_unknown_ids_are_rejected() {
        for page in Page::ALL {
            assert_eq!(Page::try_from(page.id()), Ok(page));
        }
        let ids: Vec<u8> = Page::ALL.iter().map(|p| p.id()).collect();
        assert_eq!(ids, [0, 1, 2, 4, 6, 17]);
        // 없앤 작업 현황(3)과 워크트리(16)는 저장된 키에 남아도 무시한다.
        assert_eq!(Page::try_from(3), Err(3));
        assert_eq!(Page::try_from(16), Err(16));
        for id in (0..=255).filter(|id| !ids.contains(id)) {
            assert_eq!(Page::try_from(id), Err(id));
        }
    }

    #[test]
    fn feature_cycle_skips_limits_and_wraps() {
        let mut page = Page::Summary;
        let mut seen = vec![];
        for _ in 0..3 {
            page = page.step(1);
            seen.push(page);
        }
        assert_eq!(seen, [Page::Machines, Page::Stocks, Page::Summary]);
        assert_eq!(Page::Summary.step(-1), Page::Stocks);
        assert_eq!(Page::Limits.step(1), Page::Machines);
        assert_eq!(Page::Limits.step(-1), Page::Summary);
    }
}
