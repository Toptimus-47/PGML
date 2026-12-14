//! 표(`[TL]`/`[TB]`/`[TBL]`) 태그 토큰화.
//!
//! Why(분리 이유): 표 태그 판정이 렉서·`table_editor`·`table_handler` 세 곳에 흩어져 규칙이
//!      갈라졌다(N2). 렉서 안에서도 주 경로(`parse_tag`)와 WYSIWYG 복원 경로가 각자 판정을
//!      들고 있어 구분자 지원이 어긋났으므로, 판정 술어를 이 모듈 하나로 모은다(Task 5-3).

use super::{Lexer, Token};

/// 테이블 태그 본문에서 표 이름을 추출한다.
/// 지원 형식: `TAG(이름)` / `TAG(이름` / `TAG:이름` / `TAG;이름`.
/// 주 경로와 resilient 경로가 이 함수를 공유해 두 경로의 구분자 지원을 일치시킨다.
fn extract_table_name(inner: &str) -> Option<String> {
    let trimmed = inner.trim();
    // 1) 괄호 형식 — 닫는 ')' 유실도 관대하게 허용 (WYSIWYG 편집 중 상태)
    if let Some(open) = trimmed.find('(') {
        let end = if trimmed.ends_with(')') {
            trimmed.len() - 1
        } else {
            trimmed.len()
        };
        if open < end {
            return Some(trimmed[open + 1..end].trim().to_string());
        }
    }
    // 2) ':' 구분자
    if let Some(idx) = trimmed.find(':') {
        return Some(trimmed[idx + 1..].trim().to_string());
    }
    // 3) ';' 구분자
    if let Some(idx) = trimmed.find(';') {
        return Some(trimmed[idx + 1..].trim().to_string());
    }
    None
}

/// `TL`/`TB`/`TBL` 계열 여는 태그 여부 (이름 구분자 `(`·`:`·`;` 포함).
///
/// Why: `TBL` 은 `TB` 접두사와 겹치므로 긴 이름을 먼저 잘라낸다 — 순서를 바꾸면 `[TBL]` 이
///      `TB` + `L` 로 해석되어 표 이름이 `L` 이 된다.
fn is_table_open_tag(upper: &str) -> bool {
    let Some(rest) = upper
        .strip_prefix("TBL")
        .or_else(|| upper.strip_prefix("TL"))
        .or_else(|| upper.strip_prefix("TB"))
    else {
        return false;
    };
    rest.is_empty() || rest.starts_with('(') || rest.starts_with(':') || rest.starts_with(';')
}

/// `[/TL]`/`[/TB]`/`[/TBL]` 닫는 태그 여부 (세 별칭 모두 인정 — D1).
fn is_table_close_tag(upper: &str) -> bool {
    matches!(upper, "/TL" | "/TB" | "/TBL")
}

/// 편집 중 대괄호·괄호가 유실된 표 태그 후보 라인인지 판정한다.
///
/// Why: 주 경로는 `]` 가 있어야 하므로, 표를 편집하는 도중의 깨진 태그를 잡는 별도 판정이 필요하다.
fn looks_like_broken_table_tag(upper: &str) -> bool {
    upper.starts_with("[TL")
        || upper.starts_with("[TB")
        || upper.starts_with("[/TL")
        || upper.starts_with("[/TB")
        || upper.starts_with("TL]")
        || upper.starts_with("TB]")
        || upper.starts_with("/TL]")
        || upper.starts_with("/TB]")
        || upper == "TL"
        || upper == "TB"
        || upper == "TBL"
        || upper == "/TL"
        || upper == "/TB"
        || upper == "/TBL"
        || upper.starts_with("TL(")
        || upper.starts_with("TB(")
        || upper.starts_with("TBL(")
        || upper.starts_with("TL:")
        || upper.starts_with("TB:")
        || upper.starts_with("TBL:")
        || upper.starts_with("TL;")
        || upper.starts_with("TB;")
        || upper.starts_with("TBL;")
}

impl<'a> Lexer<'a> {
    /// 라인 시작에서 표의 여는/닫는 태그를 인식한다 (라인 시작에서만 유효: §1.4 G1).
    pub(super) fn parse_table_tag(
        &mut self,
        trimmed: &str,
        upper: &str,
        consumed: usize,
    ) -> Option<Token<'a>> {
        if is_table_open_tag(upper) {
            let name = extract_table_name(trimmed);
            self.position += consumed;
            return Some(Token::TableOpen(name));
        }

        if is_table_close_tag(upper) {
            self.position += consumed;
            return Some(Token::TableClose);
        }

        None
    }

    /// WYSIWYG 편집 중 괄호가 떨어져나간 표 태그도 유연하게 잡아내는 복원 경로.
    ///
    /// Why: 표를 편집하는 동안 태그가 잠시 깨져도 표가 사라지지 않게 하기 위해서다.
    ///      줄 전체를 후보로 보고, 표 태그 모양일 때만 소비한다.
    pub(super) fn next_broken_table_tag(&mut self) -> Option<Token<'a>> {
        let remaining = &self.input[self.position..];
        let eol = remaining.find('\n').unwrap_or(remaining.len());
        let line_text = remaining[..eol].trim();
        let upper = line_text.to_uppercase();

        if !looks_like_broken_table_tag(&upper) {
            return None;
        }

        let mut inner = line_text;
        if let Some(stripped) = inner.strip_prefix('[') {
            inner = stripped;
        }
        if let Some(stripped) = inner.strip_suffix(']') {
            inner = stripped;
        }
        let inner = inner.trim();
        let inner_upper = inner.to_uppercase();

        if is_table_open_tag(&inner_upper) {
            let name = extract_table_name(inner);
            self.position += eol;
            return Some(Token::TableOpen(name));
        }

        if is_table_close_tag(&inner_upper) {
            self.position += eol;
            return Some(Token::TableClose);
        }

        None
    }
}
