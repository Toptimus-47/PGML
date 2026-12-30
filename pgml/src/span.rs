//! 공유 데이터 구조체 모음 (pgml 코어).
//!
//! [`SpanData`], [`FormatFlags`], [`CellData`] 구조체와 HTML 유틸리티 함수를 제공한다.
//! `ProcessedLine`은 pgml_editor 크레이트(`process_line.rs`)가 소유한다.

/// 인라인 서식 5종을 담는 **단일 비트필드** (ADR-003 `F1=A` / `F2=B`).
///
/// # 왜 `bitflags` crate 를 쓰지 않는가
///
/// 단일 `u8` 비트필드에 외부 의존성을 추가하지 않는다(`pgml` 의존성 최소주의).
/// `#[serde(transparent)]` 로 직렬화가 곧 `u8` 이 되어 왕복 테스트가 단순해진다.
///
/// # 계약 (ADR-003 §2·§3)
///
/// 1. **비트 값은 영구 고정**이다 — `1/2/4/8/16` + `OBLIQUE=32` 예약. 변경은 ADR 개정 없이 불가.
/// 2. `!`(Not) 연산자는 **제공하지 않는다** — 미지정 비트까지 켜지므로 해제는 [`FormatFlags::remove`] 만 쓴다.
/// 3. [`FormatFlags::from_bits_truncate`] 는 알려진 비트(0~5)만 보존한다(모르는 상위 비트는 버림).
/// 4. 색(`has_color`/`color`)과 각주(`footnote`)는 **비트가 아니며** 별도 필드다.
#[derive(
    Clone, Copy, PartialEq, Eq, Hash, Default, Debug, serde::Serialize, serde::Deserialize,
)]
#[serde(transparent)]
pub struct FormatFlags(u8);

impl FormatFlags {
    /// 서식 없음(기본값).
    pub const EMPTY: Self = Self(0);
    pub const BOLD: Self = Self(0b0000_0001);
    pub const ITALIC: Self = Self(0b0000_0010);
    pub const UNDERLINE: Self = Self(0b0000_0100);
    pub const STRIKETHROUGH: Self = Self(0b0000_1000);
    pub const HIGHLIGHT: Self = Self(0b0001_0000);
    /// CJK 합성 경사용 **예약 비트** — 이번 범위에서 아무도 읽거나 쓰지 않는다 (ADR-003 `F5=A`).
    pub const OBLIQUE: Self = Self(0b0010_0000);

    /// 알려진 비트 마스크(0~5). `from_bits_truncate` 의 보존 범위다.
    const KNOWN: u8 = 0b0011_1111;

    /// 알려진 비트만 보존해 생성한다. 모르는 상위 비트는 버린다.
    pub const fn from_bits_truncate(bits: u8) -> Self {
        Self(bits & Self::KNOWN)
    }

    /// 직렬화·표면 전달에 쓰는 원시 비트 값.
    pub const fn bits(self) -> u8 {
        self.0
    }

    /// `other` 의 모든 비트가 켜져 있으면 `true`.
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// 어떤 비트도 켜져 있지 않은가.
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// 비트를 켠다.
    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    /// 비트를 끈다. 해제의 **유일한 경로**다(Not 연산자 미제공).
    pub fn remove(&mut self, other: Self) {
        self.0 &= !other.0;
    }
}

impl std::ops::BitOr for FormatFlags {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

impl std::ops::BitOrAssign for FormatFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl std::ops::BitAnd for FormatFlags {
    type Output = Self;
    fn bitand(self, rhs: Self) -> Self {
        Self(self.0 & rhs.0)
    }
}

/// 렌더러가 UI로 넘기는 표시 단위 (ADR-S5 D1=A · ADR-003 `F6=A`).
///
/// 서식 5종은 [`FormatFlags`] 하나로 표현하며, 이전 `bold`/`italic`/`underline`/
/// `strikethrough`/`highlight` bool 필드는 **접근자 병행 없이 제거**되었다(두 표현 공존 금지).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(from = "SpanDataWire")]
pub struct SpanData {
    pub text: String,
    pub flags: FormatFlags,
    pub has_color: bool,
    pub color: String,
    /// 각주 참조 번호(1-based). 참조가 없으면 `None` (ADR-S5 D1=A).
    pub footnote: Option<u32>,
}

/// [`SpanData`] 역직렬화 중간 표현 — 신 포맷(`flags`)과 구 포맷(bool 5필드)을 모두 받는다.
///
/// # 우선순위 (ADR-003 §4.2 — 동결)
///
/// 1. `flags` 키가 있으면 그 값이 **정본**이며 구 bool 키는 무시한다.
/// 2. `flags` 가 없을 때만 구 bool 키를 OR 조립한다(모두 없으면 [`FormatFlags::EMPTY`]).
/// 3. `text` 는 필수. `has_color`/`color`/`footnote` 기본값은 기존과 동일하다.
#[derive(serde::Deserialize)]
struct SpanDataWire {
    text: String,
    #[serde(default)]
    flags: Option<u8>,
    #[serde(default)]
    bold: Option<bool>,
    #[serde(default)]
    italic: Option<bool>,
    #[serde(default)]
    underline: Option<bool>,
    #[serde(default)]
    strikethrough: Option<bool>,
    #[serde(default)]
    highlight: Option<bool>,
    #[serde(default)]
    has_color: bool,
    #[serde(default)]
    color: String,
    #[serde(default)]
    footnote: Option<u32>,
}

impl From<SpanDataWire> for SpanData {
    fn from(w: SpanDataWire) -> Self {
        // Why 분기인가: 신 포맷이 정본이고, 구 포맷은 읽기만 지원한다(다시 쓰지 않는다).
        let flags = match w.flags {
            Some(bits) => FormatFlags::from_bits_truncate(bits),
            None => {
                let mut f = FormatFlags::EMPTY;
                if w.bold.unwrap_or(false) {
                    f.insert(FormatFlags::BOLD);
                }
                if w.italic.unwrap_or(false) {
                    f.insert(FormatFlags::ITALIC);
                }
                if w.underline.unwrap_or(false) {
                    f.insert(FormatFlags::UNDERLINE);
                }
                if w.strikethrough.unwrap_or(false) {
                    f.insert(FormatFlags::STRIKETHROUGH);
                }
                if w.highlight.unwrap_or(false) {
                    f.insert(FormatFlags::HIGHLIGHT);
                }
                f
            }
        };
        SpanData {
            text: w.text,
            flags,
            has_color: w.has_color,
            color: w.color,
            footnote: w.footnote,
        }
    }
}

/// 셀 내부 텍스트와 인라인 스타일(spans) 정보를 함께 보관한다.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CellData {
    pub text: String,
    pub spans: Vec<SpanData>,
}

/// 사전 지정 명명색 → RGB(0~255). 미지원 이름은 `None`(폴백은 호출부가 정한다).
///
/// Why 코어에 두는가: 같은 표가 UI(`editor_adapter`)·PDF(`pdf_renderer`)·HTML(CSS 위임)에
///      흩어져 있어 `green` 이 UI 에서만 (0,255,0) 로 다른 값이었다(HTML·PDF 는 CSS 기준
///      (0,128,0)). 표를 한 곳에 고정해 3경로가 표류할 수 없게 한다(§2.6 명명색).
/// 값은 CSS 명명색과 일치시킨다 — HTML 출력은 CSS 에 위임하므로 여기 값이 다르면 경로가 갈린다.
pub fn named_color(name: &str) -> Option<(u8, u8, u8)> {
    Some(match name.trim().to_lowercase().as_str() {
        "black" => (0, 0, 0),
        "silver" => (192, 192, 192),
        "gray" | "grey" => (128, 128, 128),
        "white" => (255, 255, 255),
        "maroon" => (128, 0, 0),
        "red" => (255, 0, 0),
        "purple" => (128, 0, 128),
        "fuchsia" | "magenta" => (255, 0, 255),
        "green" => (0, 128, 0),
        "lime" => (0, 255, 0),
        "olive" => (128, 128, 0),
        "yellow" => (255, 255, 0),
        "navy" => (0, 0, 128),
        "blue" => (0, 0, 255),
        "teal" => (0, 128, 128),
        "aqua" | "cyan" => (0, 255, 255),
        "orange" => (255, 165, 0),
        "brown" => (165, 42, 42),
        "pink" => (255, 192, 203),
        "gold" => (255, 215, 0),
        "indigo" => (75, 0, 130),
        "violet" => (238, 130, 238),
        "crimson" => (220, 20, 60),
        "darkgreen" => (0, 100, 0),
        "darkblue" => (0, 0, 139),
        "darkred" => (139, 0, 0),
        "darkgray" | "darkgrey" => (169, 169, 169),
        "lightgray" | "lightgrey" => (211, 211, 211),
        "lightgreen" => (144, 238, 144),
        "lightblue" => (173, 216, 230),
        _ => return None,
    })
}

/// CMYK(0~100) → RGB(0~255) 정규화.
///
/// Why 코어에 두는가: CSS·Slint 에는 `cmyk()` 표기가 없어 **소비 측마다** 변환이 필요하다.
///      UI 렌더러와 HTML 렌더러가 각자 구현하면 한쪽만 고쳐지는 회귀가 난다
///      (HEX 접두 `#` 이중화와 같은 사고). 변환식을 한 곳에 고정한다(§2.6 CMYK 1급 문법).
pub fn cmyk_to_rgb(c: u8, m: u8, y: u8, k: u8) -> (u8, u8, u8) {
    let inv = |v: u8| 1.0 - (v.min(100) as f32 / 100.0);
    let (c, m, y, k) = (inv(c), inv(m), inv(y), inv(k));
    let to_u8 = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    (to_u8(c * k), to_u8(m * k), to_u8(y * k))
}

pub fn escape_html(s: &str, _in_code: bool) -> String {
    // Breadcrumb: 이전 구현은 리터럴 문자를 그대로 push해 이스케이프가 no-op이었음 (HTML 구조 파괴 / XSS 표면).
    // `"`까지 엔티티로 변환해 속성 컨텍스트에서도 안전하게 만든다. `_in_code`는 코드/일반 텍스트 모두 동일 규칙이라 미사용.
    let mut out = String::with_capacity(s.len() + 10);
    for c in s.chars() {
        match c {
            // Trap: 도구가 HTML 엔티티 리터럴을 디코딩하므로 '&'를 별도 push로 분리해 안전하게 조립한다.
            '<' => {
                out.push('&');
                out.push_str("lt;");
            }
            '>' => {
                out.push('&');
                out.push_str("gt;");
            }
            '&' => {
                out.push('&');
                out.push_str("amp;");
            }
            '"' => {
                out.push('&');
                out.push_str("quot;");
            }
            _ => out.push(c),
        }
    }
    out
}

pub fn is_valid_html_color(c: &str) -> bool {
    let c = c.to_lowercase();
    if c.starts_with('#') {
        c.len() == 4 || c.len() == 7
    } else if c.starts_with("rgb(") && c.ends_with(')') {
        true
    } else {
        matches!(
            c.as_str(),
            "black"
                | "silver"
                | "gray"
                | "white"
                | "maroon"
                | "red"
                | "purple"
                | "fuchsia"
                | "green"
                | "lime"
                | "olive"
                | "yellow"
                | "navy"
                | "blue"
                | "teal"
                | "aqua"
                | "orange"
                | "aliceblue"
                | "antiquewhite"
                | "aquamarine"
                | "azure"
                | "beige"
                | "bisque"
                | "blanchedalmond"
                | "blueviolet"
                | "brown"
                | "burlywood"
                | "cadetblue"
                | "chartreuse"
                | "chocolate"
                | "coral"
                | "cornflowerblue"
                | "cornsilk"
                | "crimson"
                | "cyan"
                | "darkblue"
                | "darkcyan"
                | "darkgoldenrod"
                | "darkgray"
                | "darkgreen"
                | "darkgrey"
                | "darkkhaki"
                | "darkmagenta"
                | "darkolivegreen"
                | "darkorange"
                | "darkorchid"
                | "darkred"
                | "darksalmon"
                | "darkseagreen"
                | "darkslateblue"
                | "darkslategray"
                | "darkslategrey"
                | "darkturquoise"
                | "darkviolet"
                | "deeppink"
                | "deepskyblue"
                | "dimgray"
                | "dimgrey"
                | "dodgerblue"
                | "firebrick"
                | "floralwhite"
                | "forestgreen"
                | "gainsboro"
                | "ghostwhite"
                | "gold"
                | "goldenrod"
                | "greenyellow"
                | "grey"
                | "honeydew"
                | "hotpink"
                | "indianred"
                | "indigo"
                | "ivory"
                | "khaki"
                | "lavender"
                | "lavenderblush"
                | "lawngreen"
                | "lemonchiffon"
                | "lightblue"
                | "lightcoral"
                | "lightcyan"
                | "lightgoldenrodyellow"
                | "lightgray"
                | "lightgreen"
                | "lightgrey"
                | "lightpink"
                | "lightsalmon"
                | "lightseagreen"
                | "lightskyblue"
                | "lightslategray"
                | "lightslategrey"
                | "lightsteelblue"
                | "lightyellow"
                | "magenta"
                | "mediumaquamarine"
                | "mediumblue"
                | "mediumorchid"
                | "mediumpurple"
                | "mediumseagreen"
                | "mediumslateblue"
                | "mediumspringgreen"
                | "mediumturquoise"
                | "mediumvioletred"
                | "midnightblue"
                | "mintcream"
                | "mistyrose"
                | "moccasin"
                | "navajowhite"
                | "oldlace"
                | "olivedrab"
                | "orangered"
                | "orchid"
                | "palegoldenrod"
                | "palegreen"
                | "paleturquoise"
                | "palevioletred"
                | "papayawhip"
                | "peachpuff"
                | "peru"
                | "pink"
                | "plum"
                | "powderblue"
                | "rosybrown"
                | "royalblue"
                | "saddlebrown"
                | "salmon"
                | "sandybrown"
                | "seagreen"
                | "seashell"
                | "sienna"
                | "skyblue"
                | "slateblue"
                | "slategray"
                | "slategrey"
                | "snow"
                | "springgreen"
                | "steelblue"
                | "tan"
                | "thistle"
                | "tomato"
                | "turquoise"
                | "violet"
                | "wheat"
                | "whitesmoke"
                | "yellowgreen"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 주의: 문자열에 '&' 리터럴 엔티티를 직접 쓰지 않는다.
    // 편집 도구가 HTML 엔티티를 디코딩해 소스를 오염시키므로 U+0026은 \u{26} 이스케이프로 표기한다.

    #[test]
    fn test_escape_html_special_chars() {
        assert_eq!(escape_html("<b>", false), "\u{26}lt;b\u{26}gt;");
        assert_eq!(escape_html("a \u{26} b", false), "a \u{26}amp; b");
        assert_eq!(
            escape_html("\"quoted\"", false),
            "\u{26}quot;quoted\u{26}quot;"
        );
    }

    #[test]
    fn test_escape_html_amp_not_double_encoded() {
        // 기존 엔티티 문자열 입력 시 '&'가 먼저 이스케이프되어 리터럴로 무력화된다.
        assert_eq!(escape_html("\u{26}lt;", false), "\u{26}amp;lt;");
    }

    #[test]
    fn test_escape_html_plain_text_unchanged() {
        assert_eq!(escape_html("hello world 123", false), "hello world 123");
    }

    #[test]
    fn test_escape_html_in_code_flag_is_ignored() {
        // 코드 블록 여부와 무관하게 동일 규칙으로 이스케이프되어야 한다.
        assert_eq!(escape_html("<x>", true), escape_html("<x>", false));
    }

    // ─── FormatFlags 계약 (ADR-003) ─────────────────────────────────────────

    /// ADR-003 `F1`: 비트 값은 영구 고정이다 — 직렬화 정수값이 계약이므로 회귀를 여기서 막는다.
    #[test]
    fn test_format_flags_bit_contract_is_frozen() {
        assert_eq!(FormatFlags::EMPTY.bits(), 0);
        assert_eq!(FormatFlags::BOLD.bits(), 1);
        assert_eq!(FormatFlags::ITALIC.bits(), 2);
        assert_eq!(FormatFlags::UNDERLINE.bits(), 4);
        assert_eq!(FormatFlags::STRIKETHROUGH.bits(), 8);
        assert_eq!(FormatFlags::HIGHLIGHT.bits(), 16);
        assert_eq!(FormatFlags::OBLIQUE.bits(), 32, "예약 비트 (F5=A)");
    }

    /// insert/remove/contains/is_empty 왕복 — 해제는 `remove()` 단일 경로다(Not 미제공).
    #[test]
    fn test_format_flags_insert_remove_contains() {
        let mut f = FormatFlags::EMPTY;
        assert!(f.is_empty());
        f.insert(FormatFlags::BOLD);
        f.insert(FormatFlags::ITALIC);
        assert!(f.contains(FormatFlags::BOLD));
        assert!(f.contains(FormatFlags::BOLD | FormatFlags::ITALIC));
        assert!(!f.contains(FormatFlags::UNDERLINE));
        assert_eq!(f.bits(), 3);
        f.remove(FormatFlags::BOLD);
        assert!(!f.contains(FormatFlags::BOLD));
        assert!(f.contains(FormatFlags::ITALIC), "다른 비트는 보존된다");
        assert!(!f.is_empty());
        f.remove(FormatFlags::ITALIC);
        assert!(f.is_empty());
    }

    /// 알려진 비트(0~5)만 보존하고 모르는 상위 비트는 버린다 (ADR-003 §3.3-2).
    #[test]
    fn test_format_flags_from_bits_truncate_drops_unknown() {
        assert_eq!(
            FormatFlags::from_bits_truncate(0b1111_1111).bits(),
            0b0011_1111
        );
        assert_eq!(FormatFlags::from_bits_truncate(0b0000_0011).bits(), 3);
        assert_eq!(FormatFlags::from_bits_truncate(0).bits(), 0);
    }

    // ─── 직렬화 계약 (ADR-003 F3) ───────────────────────────────────────────

    /// 구버전 JSON(bool 5필드) 수용 + 기본값 — 기존 레거시 테스트를 계약 확장으로 승계한다.
    #[test]
    fn test_span_data_serde_backward_compatible() {
        let legacy = r#"{"text":"hi","bold":true,"italic":false,"underline":false,"strikethrough":false,"has_color":false,"color":""}"#;
        let parsed: SpanData = serde_json::from_str(legacy).expect("구버전 JSON 역직렬화 실패");
        assert!(parsed.flags.contains(FormatFlags::BOLD));
        assert!(!parsed.flags.contains(FormatFlags::HIGHLIGHT));
        assert_eq!(
            parsed.footnote, None,
            "구버전 데이터의 footnote 기본값은 None"
        );
    }

    /// 구버전 bool 5필드가 모두 비트로 조립되는가.
    #[test]
    fn test_legacy_json_assembles_all_five_bits() {
        let legacy = r#"{"text":"x","bold":true,"italic":true,"underline":true,"strikethrough":true,"highlight":true,"has_color":true,"color":"red"}"#;
        let parsed: SpanData = serde_json::from_str(legacy).expect("구버전 JSON 역직렬화 실패");
        let expected = FormatFlags::BOLD
            | FormatFlags::ITALIC
            | FormatFlags::UNDERLINE
            | FormatFlags::STRIKETHROUGH
            | FormatFlags::HIGHLIGHT;
        assert_eq!(parsed.flags, expected);
        assert!(parsed.has_color);
        assert_eq!(parsed.color, "red");
    }

    /// `flags` 와 구 bool 키가 동시에 있으면 `flags` 가 정본이다 (ADR-003 §4.2-1).
    #[test]
    fn test_flags_field_wins_over_legacy_bools() {
        let mixed = r#"{"text":"x","flags":2,"bold":true,"italic":false}"#;
        let parsed: SpanData = serde_json::from_str(mixed).expect("혼합 JSON 역직렬화 실패");
        assert_eq!(parsed.flags.bits(), 2, "구 bool(bold)은 무시된다");
        assert!(!parsed.flags.contains(FormatFlags::BOLD));
        assert!(parsed.flags.contains(FormatFlags::ITALIC));
    }

    /// 신 포맷 왕복 — 직렬화는 항상 `flags` 정수 하나만 출력한다(구 bool 키 재출력 금지).
    #[test]
    fn test_span_data_serde_roundtrip_uses_flags_only() {
        let span = SpanData {
            text: "주의".to_string(),
            flags: FormatFlags::HIGHLIGHT | FormatFlags::ITALIC,
            has_color: false,
            color: String::new(),
            footnote: Some(3),
        };
        let json = serde_json::to_string(&span).expect("직렬화 실패");
        assert!(
            json.contains("\"flags\""),
            "신 포맷은 flags 키를 쓴다: {json}"
        );
        assert!(
            !json.contains("\"bold\""),
            "구 bool 키를 다시 쓰지 않는다: {json}"
        );
        assert!(
            !json.contains("\"highlight\""),
            "구 bool 키를 다시 쓰지 않는다: {json}"
        );
        let back: SpanData = serde_json::from_str(&json).expect("역직렬화 실패");
        assert_eq!(back, span);
        assert!(back.flags.contains(FormatFlags::HIGHLIGHT));
        assert_eq!(back.footnote, Some(3));
    }
}
