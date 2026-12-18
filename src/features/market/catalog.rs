use super::MarketView;

pub const VIEWS: [MarketView; 6] = [
    MarketView::Top,
    MarketView::Kosdaq,
    MarketView::Movers,
    MarketView::Portfolio,
    MarketView::Sectors,
    MarketView::Macro,
];

impl MarketView {
    pub fn id(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Kosdaq => "kosdaq",
            Self::Movers => "movers",
            Self::Portfolio => "portfolio",
            Self::Sectors => "sectors",
            Self::Macro => "macro",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Top => "코스피 상위",
            Self::Kosdaq => "코스닥 상위",
            Self::Movers => "업종 등락",
            Self::Portfolio => "내 포트폴리오",
            Self::Sectors => "관심 업종",
            Self::Macro => "환율·원자재·금리",
        }
    }
}

pub const SECTORS: [&str; 10] = [
    "반도체와반도체장비",
    "전기제품",
    "자동차",
    "조선",
    "우주항공과국방",
    "생물공학",
    "제약",
    "은행",
    "증권",
    "소프트웨어",
];

#[derive(Clone, Copy, serde::Serialize)]
pub struct Indicator {
    pub id: &'static str,
    pub label: &'static str,
    pub group: &'static str,
    pub unit: &'static str,
}
// The original ten indicators stay selected for configs without market.macro.
pub const DEFAULT_INDICATORS: usize = 10;
pub const INDICATORS: [Indicator; 13] = [
    Indicator {
        id: "usd_krw",
        label: "USD/KRW",
        group: "fx",
        unit: "fx",
    },
    Indicator {
        id: "jpy100_krw",
        label: "100JPY/KRW",
        group: "fx",
        unit: "fx",
    },
    Indicator {
        id: "eur_krw",
        label: "EUR/KRW",
        group: "fx",
        unit: "fx",
    },
    Indicator {
        id: "dxy",
        label: "DXY",
        group: "fx",
        unit: "num",
    },
    Indicator {
        id: "wti",
        label: "WTI",
        group: "commodity",
        unit: "usd",
    },
    Indicator {
        id: "brent",
        label: "Brent",
        group: "commodity",
        unit: "usd",
    },
    Indicator {
        id: "gold",
        label: "Gold",
        group: "commodity",
        unit: "usd",
    },
    Indicator {
        id: "silver",
        label: "Silver",
        group: "commodity",
        unit: "usd",
    },
    Indicator {
        id: "us_10y",
        label: "US 10Y",
        group: "bond",
        unit: "rate",
    },
    Indicator {
        id: "us_2y",
        label: "US 2Y",
        group: "bond",
        unit: "rate",
    },
    Indicator {
        id: "cny_krw",
        label: "CNY/KRW",
        group: "fx",
        unit: "krw_2dp",
    },
    Indicator {
        id: "kr_3y",
        label: "KR 3Y",
        group: "bond",
        unit: "rate",
    },
    Indicator {
        id: "kr_10y",
        label: "KR 10Y",
        group: "bond",
        unit: "rate",
    },
];
