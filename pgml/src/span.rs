//! 공유 데이터 구조체 모음 (pgml 코어).
//!
//! [`SpanData`], [`CellData`] 구조체와 HTML 유틸리티 함수를 제공한다.
//! `ProcessedLine`은 pgml_editor 크레이트(`process_line.rs`)가 소유한다.

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SpanData {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    pub has_color: bool,
    pub color: String,
    /// `[HL]` 강조 표시. 색상(`has_color`)과 독립이다 (ADR-S5 D1=A).
    #[serde(default)]
    pub highlight: bool,
    /// 각주 참조 번호(1-based). 참조가 없으면 `None` (ADR-S5 D1=A).
    #[serde(default)]
    pub footnote: Option<u32>,
}

/// 셀 내부 텍스트와 인라인 스타일(spans) 정보를 함께 보관한다.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CellData {
    pub text: String,
    pub spans: Vec<SpanData>,
}

pub fn escape_html(s: &str, _in_code: bool) -> String {
    // Breadcrumb: 이전 구현은 리터럴 문자를 그대로 push해 이스케이프가 no-op이었음 (HTML 구조 파괴 / XSS 표면).
    // `"`까지 엔티티로 변환해 속성 컨텍스트에서도 안전하게 만든다. `_in_code`는 코드/일반 텍스트 모두 동일 규칙이라 미사용.
    let mut out = String::with_capacity(s.len() + 10);
    for c in s.chars() {
        match c {
            // Trap: 도구가 HTML 엔티티 리터럴을 디코딩하므로 '&'를 별도 push로 분리해 안전하게 조립한다.
            '<' => { out.push('&'); out.push_str("lt;"); }
            '>' => { out.push('&'); out.push_str("gt;"); }
            '&' => { out.push('&'); out.push_str("amp;"); }
            '"' => { out.push('&'); out.push_str("quot;"); }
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
        matches!(c.as_str(),
            "black" | "silver" | "gray" | "white" | "maroon" | "red" | "purple" | "fuchsia" | "green" | "lime" | "olive" | "yellow" | "navy" | "blue" | "teal" | "aqua" | "orange" | "aliceblue" | "antiquewhite" | "aquamarine" | "azure" | "beige" | "bisque" | "blanchedalmond" | "blueviolet" | "brown" | "burlywood" | "cadetblue" | "chartreuse" | "chocolate" | "coral" | "cornflowerblue" | "cornsilk" | "crimson" | "cyan" | "darkblue" | "darkcyan" | "darkgoldenrod" | "darkgray" | "darkgreen" | "darkgrey" | "darkkhaki" | "darkmagenta" | "darkolivegreen" | "darkorange" | "darkorchid" | "darkred" | "darksalmon" | "darkseagreen" | "darkslateblue" | "darkslategray" | "darkslategrey" | "darkturquoise" | "darkviolet" | "deeppink" | "deepskyblue" | "dimgray" | "dimgrey" | "dodgerblue" | "firebrick" | "floralwhite" | "forestgreen" | "gainsboro" | "ghostwhite" | "gold" | "goldenrod" | "greenyellow" | "grey" | "honeydew" | "hotpink" | "indianred" | "indigo" | "ivory" | "khaki" | "lavender" | "lavenderblush" | "lawngreen" | "lemonchiffon" | "lightblue" | "lightcoral" | "lightcyan" | "lightgoldenrodyellow" | "lightgray" | "lightgreen" | "lightgrey" | "lightpink" | "lightsalmon" | "lightseagreen" | "lightskyblue" | "lightslategray" | "lightslategrey" | "lightsteelblue" | "lightyellow" | "magenta" | "mediumaquamarine" | "mediumblue" | "mediumorchid" | "mediumpurple" | "mediumseagreen" | "mediumslateblue" | "mediumspringgreen" | "mediumturquoise" | "mediumvioletred" | "midnightblue" | "mintcream" | "mistyrose" | "moccasin" | "navajowhite" | "oldlace" | "olivedrab" | "orangered" | "orchid" | "palegoldenrod" | "palegreen" | "paleturquoise" | "palevioletred" | "papayawhip" | "peachpuff" | "peru" | "pink" | "plum" | "powderblue" | "rosybrown" | "royalblue" | "saddlebrown" | "salmon" | "sandybrown" | "seagreen" | "seashell" | "sienna" | "skyblue" | "slateblue" | "slategray" | "slategrey" | "snow" | "springgreen" | "steelblue" | "tan" | "thistle" | "tomato" | "turquoise" | "violet" | "wheat" | "whitesmoke" | "yellowgreen"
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

    #[test]
    fn test_span_data_serde_backward_compatible() {
        // Why: highlight/footnote 는 Sprint 5에서 추가된 필드다.
        //      구버전 직렬화 데이터(필드 부재)가 기본값으로 복원되어야 한다 (ADR-S5 §2.1-4).
        let legacy = r#"{"text":"hi","bold":true,"italic":false,"underline":false,"strikethrough":false,"has_color":false,"color":""}"#;
        let parsed: SpanData = serde_json::from_str(legacy).expect("구버전 JSON 역직렬화 실패");
        assert!(parsed.bold);
        assert!(!parsed.highlight, "구버전 데이터의 highlight 기본값은 false");
        assert_eq!(parsed.footnote, None, "구버전 데이터의 footnote 기본값은 None");
    }

    #[test]
    fn test_span_data_serde_roundtrip_new_fields() {
        let span = SpanData {
            text: "주의".to_string(),
            bold: false,
            italic: false,
            underline: false,
            strikethrough: false,
            has_color: false,
            color: String::new(),
            highlight: true,
            footnote: Some(3),
        };
        let json = serde_json::to_string(&span).expect("직렬화 실패");
        let back: SpanData = serde_json::from_str(&json).expect("역직렬화 실패");
        assert_eq!(back, span);
        assert!(back.highlight);
        assert_eq!(back.footnote, Some(3));
    }
}
