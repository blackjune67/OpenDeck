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

    /// 화면 ID는 외부 계약이다. 버튼 순서와 페이지 표시는 이 목록만 따른다.
    const FEATURES: [Page; 3] = [Page::Summary, Page::Machines, Page::Stocks];

    pub fn feature_position(self) -> Option<(usize, usize)> {
        Self::FEATURES
            .iter()
            .position(|&p| p == self)
            .map(|i| (i + 1, Self::FEATURES.len()))
    }

    /// 첫 화면의 이전과 마지막 화면의 다음은 이동하지 않는다.
    pub fn adjacent(self, direction: i8) -> Option<Page> {
        let (position, _) = self.feature_position()?;
        let index = (position - 1).checked_add_signed(direction as isize)?;
        Self::FEATURES.get(index).copied()
    }

    /// 기본 홈 키를 길게 눌러 밝기를 조절할 수 있는 화면.
    pub fn home_key_adjusts_brightness(self) -> bool {
        self != Page::Summary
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
    fn feature_pages_have_stable_positions_and_do_not_wrap() {
        for (i, page) in [Page::Summary, Page::Machines, Page::Stocks]
            .into_iter()
            .enumerate()
        {
            assert_eq!(page.feature_position(), Some((i + 1, 3)));
        }
        assert_eq!(Page::Summary.adjacent(-1), None);
        assert_eq!(Page::Stocks.adjacent(1), None);
        assert_eq!(Page::Machines.adjacent(-1), Some(Page::Summary));
        assert_eq!(Page::Machines.adjacent(1), Some(Page::Stocks));
        for page in [Page::Home, Page::Limits, Page::MachineDetail] {
            assert_eq!(page.feature_position(), None);
            assert_eq!(page.adjacent(1), None);
        }
    }
}
