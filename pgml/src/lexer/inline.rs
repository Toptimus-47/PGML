//! 인라인 토큰화 — span 태그·색상·텍스트 수집·백틱 이스케이프.
//!
//! Why(분리 이유): 인라인 문법은 렉서에서 가장 규칙이 많은 영역이다(복합 속성 분해, 색상 4형식,
//!      개별 닫기 태그, 이스케이프). 표/코드 규칙과 같은 파일에 있으면 어느 규칙이 어디에
//!      적용되는지 추적할 수 없게 되므로 격리한다(Task 5-3).

use crate::error::ParseError;

use super::{ColorVal, Lexer, SpanAttr, Token};

impl<'a> Lexer<'a> {
    /// `[/TC]` 또는 `[/]` — 속성 지정 없는 일괄 리셋.
    ///
    /// Why: 다른 분기보다 먼저 판정해야 한다 — `[/TC]` 가 개별 속성 닫기로 새면
    ///      스타일이 해제되지 않고 문서 끝까지 누적된다.
    pub(super) fn parse_bare_span_close(
        &mut self,
        upper: &str,
        consumed: usize,
    ) -> Option<Token<'a>> {
        if upper == "/TC" || upper == "/" {
            self.position += consumed;
            return Some(Token::SpanClose(None));
        }
        None
    }

    /// 개별 속성 닫기 (예: `[/B]`, `[/적]`).
    ///
    /// Why: 명세는 속성별 부분 해제를 허용한다(LANGUAGE_SPEC §2.2). 태그명을 정규화해 두어야
    ///      파서가 열린 스택에서 해당 속성만 pop 할 수 있다.
    pub(super) fn parse_attr_span_close(
        &mut self,
        trimmed: &str,
        consumed: usize,
    ) -> Option<Token<'a>> {
        let close_attr = trimmed.strip_prefix('/')?;
        let attr_upper = close_attr.trim().to_uppercase();
        let tag_name = match attr_upper.as_str() {
            "B" | "굵게" => "B".to_string(),
            "I" | "기울임" => "I".to_string(),
            "UL" | "밑줄" | "U" => "UL".to_string(),
            "CL" | "가운뎃줄" => "CL".to_string(),
            "HL" | "강조" => "HL".to_string(),
            _ => attr_upper,
        };
        self.position += consumed;
        Some(Token::SpanClose(Some(tag_name)))
    }

    /// 인라인 span (복합 속성) 파싱 — `[B, I, C=#FF0000]` 형태를 속성 목록으로 분해한다.
    ///
    /// Why: 괄호 안 색상 인자(`C(255,0,0)`)의 쉼표·공백을 속성 구분자로 오인하면 색상이 깨진다.
    ///      그래서 괄호 깊이와 `C=` 유무를 추적하며 분해한다.
    pub(super) fn parse_span_open(&mut self, trimmed: &str, consumed: usize) -> Option<Token<'a>> {
        let mut parts = Vec::new();
        let mut start = 0;
        let mut in_parens = 0;
        let mut in_c_equals = false;
        let chars: Vec<char> = trimmed.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            if c == '(' {
                in_parens += 1;
                i += 1;
            } else if c == ')' {
                if in_parens > 0 {
                    in_parens -= 1;
                }
                i += 1;
            } else if i + 2 <= chars.len()
                && (chars[i].eq_ignore_ascii_case(&'C') && chars[i + 1] == '=')
            {
                in_c_equals = true;
                i += 2;
            } else if (c == ' ' || c == ',' || c == '\t' || c == '\n' || c == '\r')
                && in_parens == 0
            {
                let mut should_split = true;
                if in_c_equals {
                    let mut next_start = i + 1;
                    while next_start < chars.len()
                        && (chars[next_start] == ' '
                            || chars[next_start] == ','
                            || chars[next_start] == '\t'
                            || chars[next_start] == '\n'
                            || chars[next_start] == '\r')
                    {
                        next_start += 1;
                    }
                    let mut next_end = next_start;
                    while next_end < chars.len()
                        && chars[next_end] != ' '
                        && chars[next_end] != ','
                        && chars[next_end] != '\t'
                        && chars[next_end] != '\n'
                        && chars[next_end] != '\r'
                        && chars[next_end] != '('
                        && chars[next_end] != '='
                    {
                        next_end += 1;
                    }
                    if next_end < chars.len() && (chars[next_end] == '(' || chars[next_end] == '=')
                    {
                        next_end += 1;
                    }
                    if next_start < next_end {
                        let next_word: String = chars[next_start..next_end].iter().collect();
                        let next_word_upper = next_word.to_uppercase();
                        match next_word_upper.as_str() {
                            "B" | "굵게" | "I" | "기울임" | "UL" | "밑줄" | "U" | "CL"
                            | "가운뎃줄" | "HL" | "강조" | "C" | "RGB(" | "HEX(" | "C(" | "C=" =>
                            {
                                should_split = true;
                                in_c_equals = false;
                            }
                            _ => {
                                should_split = false;
                            }
                        }
                    } else {
                        should_split = true;
                    }
                }

                if should_split {
                    let segment: String = chars[start..i].iter().collect();
                    let seg_trimmed = segment.trim();
                    if !seg_trimmed.is_empty() {
                        parts.push(seg_trimmed.to_string());
                    }
                    start = i + 1;
                }
                i += 1;
            } else {
                i += 1;
            }
        }
        if start < chars.len() {
            let segment: String = chars[start..].iter().collect();
            let seg_trimmed = segment.trim();
            if !seg_trimmed.is_empty() {
                parts.push(seg_trimmed.to_string());
            }
        }

        let mut attrs = Vec::new();
        for part in &parts {
            let part_upper = part.to_uppercase();

            // 1. 기본 스타일
            match part_upper.as_str() {
                "B" | "굵게" => {
                    attrs.push(SpanAttr::Bold);
                    continue;
                }
                "I" | "기울임" => {
                    attrs.push(SpanAttr::Italic);
                    continue;
                }
                "UL" | "밑줄" | "U" => {
                    attrs.push(SpanAttr::Underline);
                    continue;
                }
                "CL" | "가운뎃줄" => {
                    attrs.push(SpanAttr::Strikethrough);
                    continue;
                }
                "HL" | "강조" => {
                    attrs.push(SpanAttr::Highlight);
                    continue;
                }
                "C" => {
                    attrs.push(SpanAttr::Color(ColorVal::Named("".to_string())));
                    continue;
                }
                _ => {}
            }

            // 2. 색상 파싱: C=색상명, C=#HEX, C(...) 등
            match self.parse_color_attr(part) {
                Ok(Some(color_val)) => {
                    attrs.push(SpanAttr::Color(Self::normalize_color(color_val)));
                    continue;
                }
                Ok(None) => {}
                Err(()) => {
                    // (Sprint 2) 구조적 색상 명세(C=/RGB()/HEX()/C())가 있으나 값이 잘못됨.
                    let line = self.current_line();
                    self.position += consumed;
                    return Some(Token::Error(ParseError::InvalidColorValue {
                        value: part.to_string(),
                        line,
                    }));
                }
            }

            // 3. 그 외의 단어는 사용자 정의 스타일(SpanAttr::Color(Named)) 혹은 일단 무시하거나 커스텀 색상으로 간주
            attrs.push(SpanAttr::Color(Self::normalize_color(ColorVal::Named(
                part.to_string(),
            ))));
        }

        if !attrs.is_empty() {
            self.position += consumed;
            return Some(Token::SpanOpen(attrs));
        }

        None
    }

    /// 색상명을 소문자로 정규화한다.
    ///
    /// Why: ADR-004 G8 은 내부 표현을 소문자로 규정한다(`[C=Red]` → `red`).
    ///      대문자로 남기면 명세·구현·테스트가 어긋난다 (L2-4).
    fn normalize_color(val: ColorVal) -> ColorVal {
        match val {
            ColorVal::Named(name) => ColorVal::Named(name.trim().to_lowercase()),
            other => other,
        }
    }

    /// 색상 파라미터 파싱 유틸리티.
    ///
    /// - `Ok(Some(val))` — 유효한 색상 명세.
    /// - `Ok(None)`     — 색상 명세가 아님(호출자가 사용자 정의 색상명으로 처리).
    /// - `Err(())`      — 구조적 색상 명세(C=/RGB()/HEX()/C())이지만 값이 잘못됨.
    ///   (Sprint 2) 유령이던 `InvalidColorValue`를 실검증으로 승격.
    fn parse_color_attr(&self, s: &str) -> Result<Option<ColorVal>, ()> {
        let upper = s.to_uppercase();

        // 1. C=값
        if let Some(rest) = upper.strip_prefix("C=") {
            let mut val_str = rest.trim();
            if val_str.is_empty() {
                return Ok(Some(ColorVal::Named(String::new())));
            }
            if val_str.starts_with('(') && val_str.ends_with(')') {
                val_str = val_str[1..val_str.len() - 1].trim();
                if val_str.is_empty() {
                    return Ok(Some(ColorVal::Named(String::new())));
                }
            }
            let nums = Self::split_color_numbers(val_str);
            return Self::classify_color_numbers(&nums, val_str);
        }

        // 2. RGB(값)
        if upper.starts_with("RGB(") && upper.ends_with(')') {
            let inner = s[4..s.len() - 1].trim();
            let nums = Self::split_color_numbers(inner);
            if nums.len() == 3 {
                return Self::classify_color_numbers(&nums, inner);
            }
            return Err(()); // RGB(...)로 시작했으나 숫자 3개가 아님
        }

        // 3. HEX(값)
        if upper.starts_with("HEX(") && upper.ends_with(')') {
            let inner = s[4..s.len() - 1].trim();
            let body = inner.strip_prefix('#').unwrap_or(inner);
            if Self::is_hex_color(body) {
                return Ok(Some(ColorVal::Hex(format!("#{}", body.to_uppercase()))));
            }
            return Err(());
        }

        // 4. C(값)
        if upper.starts_with("C(") && upper.ends_with(')') {
            let inner = s[2..s.len() - 1].trim();
            if inner.is_empty() {
                return Ok(Some(ColorVal::Named(String::new())));
            }
            let nums = Self::split_color_numbers(inner);
            return Self::classify_color_numbers(&nums, inner);
        }

        Ok(None)
    }

    /// 색상 파라미터에서 숫자/토큰을 분리한다 (쉼표 또는 공백 기준).
    fn split_color_numbers(s: &str) -> Vec<&str> {
        s.split(|c: char| c == ',' || c.is_whitespace())
            .filter(|item| !item.is_empty())
            .collect()
    }

    /// 색상 숫자 목록을 RGB/CMYK/HEX/Named 로 분류한다.
    /// 정수지만 0~255를 벗어나면 구조 오류(`Err`), 정수가 아니면 사용자 정의 색상명으로 처리한다.
    fn classify_color_numbers(nums: &[&str], raw: &str) -> Result<Option<ColorVal>, ()> {
        match nums.len() {
            3 => {
                let mut vals = Vec::with_capacity(3);
                for n in nums {
                    match n.parse::<u8>() {
                        Ok(v) => vals.push(v),
                        Err(_) if Self::is_integer_like(n) => return Err(()),
                        Err(_) => return Ok(Some(ColorVal::Named(raw.to_string()))),
                    }
                }
                Ok(Some(ColorVal::Rgb(vals[0], vals[1], vals[2])))
            }
            4 => {
                let mut vals = Vec::with_capacity(4);
                for n in nums {
                    match n.parse::<u8>() {
                        Ok(v) => vals.push(v),
                        Err(_) if Self::is_integer_like(n) => return Err(()),
                        Err(_) => return Ok(Some(ColorVal::Named(raw.to_string()))),
                    }
                }
                Ok(Some(ColorVal::Cmyk(vals[0], vals[1], vals[2], vals[3])))
            }
            1 => {
                let v = nums[0];
                let body = v.strip_prefix('#').unwrap_or(v);
                if v.starts_with('#') {
                    if Self::is_hex_color(body) {
                        Ok(Some(ColorVal::Hex(format!("#{}", body.to_uppercase()))))
                    } else {
                        Err(())
                    }
                } else if Self::is_hex_color(body) {
                    Ok(Some(ColorVal::Hex(format!("#{}", body.to_uppercase()))))
                } else {
                    Ok(Some(ColorVal::Named(raw.to_string())))
                }
            }
            _ => Ok(Some(ColorVal::Named(raw.to_string()))),
        }
    }

    /// 3자리 또는 6자리 16진수 문자열인지 검사한다.
    fn is_hex_color(body: &str) -> bool {
        (body.len() == 3 || body.len() == 6) && body.chars().all(|c| c.is_ascii_hexdigit())
    }

    /// 순수 ASCII 숫자로만 구성되었는지(범위 초과 판별용).
    fn is_integer_like(s: &str) -> bool {
        !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
    }

    /// 이스케이프 백틱(`) — 다음 문자를 리터럴로 취급한다.
    ///
    /// Why: 백틱은 "다음 문자만 리터럴" 규칙이므로 텍스트 수집 루프와 별도 경로가 필요하다.
    ///      문자열 끝의 홑 백틱은 이스케이프가 아니라 일반 문자다.
    pub(super) fn next_escape_prefix(&mut self) -> Option<Token<'a>> {
        let remaining = &self.input[self.position..];
        if !remaining.starts_with('`') {
            return None;
        }

        // Why 이터레이터인가: 종전에는 첫 두 문자를 얻기 위해 **잔여 전체**를 Vec<char> 로
        //      수집했다 — 백틱마다 O(잔여) 복사가 발생했다(O(n^2), PERF-1).
        let mut chars = remaining.chars();
        chars.next(); // 백틱 소비
        match chars.next() {
            Some(next_char) => {
                self.position += 1 + next_char.len_utf8(); // 백틱 + escape된 문자 건너뛰기
                Some(Token::Escaped(next_char.to_string()))
            }
            None => {
                // 문자열 끝의 백틱은 일반 문자로 처리
                self.position += 1;
                Some(Token::Text("`".to_string()))
            }
        }
    }

    /// 일반 텍스트 수집 — 태그 시작(`[`)이나 개행에서 멈춘다.
    ///
    /// Why: `//` 는 더 이상 텍스트를 끊지 않는다 — 주석은 줄 시작에서만 처리되므로(D3)
    ///      문장 중간의 `//`(URL 등)은 리터럴 텍스트로 보존된다.
    pub(super) fn next_text_run(&mut self) -> Option<Token<'a>> {
        let remaining = &self.input[self.position..];
        let mut text_buf = String::new();
        // Why 바이트 오프셋 누적인가: 종전에는 잔여 전체를 Vec<char> 로 복사한 뒤 인덱스로
        //      셌다 — 텍스트 토큰마다 O(잔여) 복사 = O(n^2) (PERF-1). 스캔은 개행/`[` 에서
        //      멈추므로 `char_indices()` 로 충분하다.
        let mut consumed = 0usize;

        let mut chars = remaining.char_indices();
        while let Some((i, c)) = chars.next() {
            // 이스케이프 백틱 (`)
            if c == '`' {
                match chars.next() {
                    Some((_, escaped)) => {
                        // 백틱 다음 문자 그대로 수집
                        text_buf.push(escaped);
                        consumed = i + 1 + escaped.len_utf8();
                    }
                    None => {
                        // 문자열 끝의 백틱은 그냥 수집
                        text_buf.push('`');
                        consumed = i + 1;
                    }
                }
                continue;
            }

            // 태그 시작이나 개행을 만나면 텍스트 수집 종료.
            if c == '[' || c == '\n' {
                break;
            }

            text_buf.push(c);
            consumed = i + c.len_utf8();
        }

        if !text_buf.is_empty() {
            // 소비한 바이트 크기만큼 position 증가
            self.position += consumed;
            return Some(Token::Text(text_buf));
        }

        // 무한 루프 방지를 위해 최소 1글자 강제 소비
        if let Some(first_char) = remaining.chars().next() {
            self.position += first_char.len_utf8();
            return Some(Token::Text(first_char.to_string()));
        }

        None
    }
}
