//! 인라인 파싱 — [`Parser`](super::Parser)의 `collect_inline_run` 및 관련 로직.
//!
//! `ActiveAttrs`와 `StopReason`은 인라인 파싱 중 스타일 상태와 종료 원인을 추적한다.

use super::Parser;
use crate::ast::{InlineSpan, SourceSpan};
use crate::error::ParseError;
use crate::lexer::{ColorVal, SpanAttr, Token};
use crate::span::FormatFlags;

/// 인라인 서식(Bold/Italic/...)의 현재 활성 상태를 추적하는 누산기.
///
/// # Why 단일 비트필드인가 (ADR-003 `F6=A`)
///
/// 서식 5종은 [`FormatFlags`] 하나로 표현한다. bool 필드 5개를 두면 `SpanData` 와
/// 표현이 갈라져(SSOT 위반) 전파 누락이 컴파일러에 잡히지 않는다.
#[derive(Debug, Clone, Default)]
pub(crate) struct ActiveAttrs {
    flags: FormatFlags,
    pub(crate) color: Option<ColorVal>,
    /// 현재 열린 인라인 태그의 정규화 이름 스택(열린 순서).
    /// Why: 닫는 태그가 실제로 열렸는지 검증해 `MismatchedCloseTag`를 발생시킨다(Sprint 2).
    open_tags: Vec<&'static str>,
}

/// 닫는 태그가 열린 상태와 일치하지 않을 때의 정보.
/// 파서가 줄 번호를 붙여 `ParseError::MismatchedCloseTag`로 승격한다.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CloseMismatch {
    pub(crate) expected: String,
    pub(crate) found: String,
}

/// `SpanAttr`에 대응하는 정규화 닫기 태그 이름을 반환한다.
fn attr_tag_name(attr: &SpanAttr) -> Option<&'static str> {
    match attr {
        SpanAttr::Bold => Some("B"),
        SpanAttr::Italic => Some("I"),
        SpanAttr::Underline => Some("UL"),
        SpanAttr::Strikethrough => Some("CL"),
        SpanAttr::Highlight => Some("HL"),
        SpanAttr::Color(_) => Some("C"),
        // 각주/링크/이미지는 닫기 대상이 아니다.
        SpanAttr::FootnoteRef(_) | SpanAttr::Link(_) | SpanAttr::Image { .. } => None,
    }
}

impl ActiveAttrs {
    pub(crate) fn apply_open(&mut self, attrs: &[SpanAttr]) {
        for attr in attrs {
            match attr {
                SpanAttr::Bold => self.flags.insert(FormatFlags::BOLD),
                SpanAttr::Italic => self.flags.insert(FormatFlags::ITALIC),
                SpanAttr::Underline => self.flags.insert(FormatFlags::UNDERLINE),
                SpanAttr::Strikethrough => self.flags.insert(FormatFlags::STRIKETHROUGH),
                SpanAttr::Highlight => self.flags.insert(FormatFlags::HIGHLIGHT),
                SpanAttr::Color(c) => self.color = Some(c.clone()),
                SpanAttr::FootnoteRef(_) | SpanAttr::Link(_) | SpanAttr::Image { .. } => {}
            }
            if let Some(name) = attr_tag_name(attr) {
                self.open_tags.push(name);
            }
        }
    }

    /// 닫는 태그를 적용한다. `None`(=`[/TC]`)은 모든 활성 속성과 스택을 초기화한다.
    /// 열리지 않은 태그를 닫으려 하면 [`CloseMismatch`]를 반환한다.
    pub(crate) fn apply_close(&mut self, tag: Option<&str>) -> Result<(), CloseMismatch> {
        let t = match tag {
            None => {
                *self = ActiveAttrs::default();
                return Ok(());
            }
            Some(t) => t,
        };
        let canonical = match t {
            "B" => "B",
            "I" => "I",
            "UL" | "U" => "UL",
            "CL" => "CL",
            "HL" => "HL",
            "C" => "C",
            other => other,
        };
        match self.open_tags.iter().rposition(|&n| n == canonical) {
            Some(idx) => {
                self.open_tags.remove(idx);
                match canonical {
                    "B" => self.flags.remove(FormatFlags::BOLD),
                    "I" => self.flags.remove(FormatFlags::ITALIC),
                    "UL" => self.flags.remove(FormatFlags::UNDERLINE),
                    "CL" => self.flags.remove(FormatFlags::STRIKETHROUGH),
                    "HL" => self.flags.remove(FormatFlags::HIGHLIGHT),
                    "C" => self.color = None,
                    _ => {}
                }
                Ok(())
            }
            None => Err(CloseMismatch {
                expected: self
                    .open_tags
                    .last()
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| "없음".to_string()),
                found: t.to_string(),
            }),
        }
    }

    /// 활성 속성을 [`SpanAttr`] 벡터로 낸다.
    ///
    /// # Why 순서가 고정인가 (ADR-003 §8.3)
    ///
    /// 출력 순서 `B → I → UL → CL → HL → C` 는 렌더러가 만드는 태그 문자열 순서에 직결된다.
    /// 순서를 바꾸면 렌더 결과 문자열이 달라져 기존 테스트·정본 표기가 흔들린다 — 변경 금지.
    pub(crate) fn to_vec(&self) -> Vec<SpanAttr> {
        let mut v = Vec::new();
        if self.flags.contains(FormatFlags::BOLD) {
            v.push(SpanAttr::Bold);
        }
        if self.flags.contains(FormatFlags::ITALIC) {
            v.push(SpanAttr::Italic);
        }
        if self.flags.contains(FormatFlags::UNDERLINE) {
            v.push(SpanAttr::Underline);
        }
        if self.flags.contains(FormatFlags::STRIKETHROUGH) {
            v.push(SpanAttr::Strikethrough);
        }
        if self.flags.contains(FormatFlags::HIGHLIGHT) {
            v.push(SpanAttr::Highlight);
        }
        if let Some(c) = &self.color {
            v.push(SpanAttr::Color(c.clone()));
        }
        v
    }
}

/// 한 "런"(run)의 인라인 파싱이 어떻게 종료되었는지를 나타낸다.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum StopReason {
    Newline,
    FootnoteClose,
    Eof,
    NextBlock,
}

/// 현재 텍스트 버퍼를 `ActiveAttrs`와 함께 `InlineSpan`으로 플러시한다.
fn flush(current_text: &mut String, active: &ActiveAttrs, out: &mut Vec<InlineSpan>, line_no: u32) {
    if !current_text.is_empty() {
        let span = SourceSpan {
            start_line: line_no,
            start_col: 0,
            end_line: line_no,
            end_col: 0,
        };
        out.push(
            InlineSpan::new(std::mem::take(current_text))
                .with_attrs(active.to_vec())
                .with_span(span),
        );
    }
}

impl<'a> Parser<'a> {
    /// 헤더/목록 항목/인용문 한 줄 분량의 인라인 내용을 수집한다.
    pub(crate) fn parse_inline_line(&mut self) -> Result<Vec<InlineSpan>, ParseError> {
        let mut out = Vec::new();
        self.collect_inline_run(&mut out, false)?;
        Ok(out)
    }

    /// 한 "런"의 인라인 내용을 수집한다.
    pub(crate) fn collect_inline_run(
        &mut self,
        out: &mut Vec<InlineSpan>,
        in_footnote: bool,
    ) -> Result<StopReason, ParseError> {
        let mut active = ActiveAttrs::default();
        let mut current_text = String::new();

        loop {
            let tok = self.peek().cloned();
            match tok {
                None => {
                    let ln = self.line_no;
                    flush(&mut current_text, &active, out, ln);
                    return Ok(StopReason::Eof);
                }
                Some(Token::Error(e)) => return Err(e),
                Some(Token::Newline) => {
                    if in_footnote {
                        current_text.push('\n');
                        self.bump();
                        continue;
                    }
                    let ln = self.line_no;
                    flush(&mut current_text, &active, out, ln);
                    self.bump();
                    return Ok(StopReason::Newline);
                }
                Some(Token::FootnoteClose) if in_footnote => {
                    let ln = self.line_no;
                    flush(&mut current_text, &active, out, ln);
                    self.bump();
                    return Ok(StopReason::FootnoteClose);
                }
                Some(Token::Escaped(c)) => {
                    current_text.push_str(&c);
                    self.bump();
                }
                Some(Token::Text(s)) => {
                    current_text.push_str(&s);
                    self.bump();
                }
                Some(Token::SoftLineBreak) => {
                    current_text.push('\n');
                    self.bump();
                }
                Some(Token::SpanOpen(attrs)) => {
                    let ln = self.line_no;
                    flush(&mut current_text, &active, out, ln);
                    active.apply_open(&attrs);
                    self.bump();
                }
                Some(Token::SpanClose(tag)) => {
                    let ln = self.line_no;
                    flush(&mut current_text, &active, out, ln);
                    active.apply_close(tag.as_deref()).map_err(|m| {
                        ParseError::MismatchedCloseTag {
                            expected: m.expected,
                            found: m.found,
                            line: ln,
                        }
                    })?;
                    self.bump();
                }
                Some(Token::FootnoteOpen(param)) => {
                    let ln = self.line_no;
                    flush(&mut current_text, &active, out, ln);
                    let label = param.map(|s| s.to_string());
                    self.bump();

                    let mut fn_inline = Vec::new();
                    let stop = self.collect_inline_run(&mut fn_inline, true)?;
                    if !matches!(stop, StopReason::FootnoteClose) {
                        return Err(ParseError::UnclosedTag {
                            tag: "fn".to_string(),
                            start_line: self.line_no,
                        });
                    }

                    let idx = (self.footnotes.len() + 1) as u32;
                    self.footnotes
                        .push(crate::ast::Block::new(crate::ast::BlockType::Footnote {
                            label,
                            children: vec![crate::ast::Block::new(
                                crate::ast::BlockType::Paragraph { inline: fn_inline },
                            )],
                        }));
                    out.push(
                        InlineSpan::new("")
                            .with_attrs(vec![SpanAttr::FootnoteRef(idx)])
                            .with_span(SourceSpan {
                                start_line: ln,
                                start_col: 0,
                                end_line: ln,
                                end_col: 0,
                            }),
                    );
                }
                Some(Token::Comment(_)) => {
                    self.bump();
                }
                Some(Token::CodeBlockClose)
                | Some(Token::TableClose)
                | Some(Token::FootnoteClose) => {
                    let found = match tok {
                        Some(Token::CodeBlockClose) => "[/CD]",
                        Some(Token::TableClose) => "[/TL]",
                        Some(Token::FootnoteClose) => "[/fn]",
                        _ => unreachable!(),
                    };
                    return Err(ParseError::UnexpectedToken {
                        expected: "텍스트 또는 새 블록 시작 태그".to_string(),
                        found: found.to_string(),
                        line: self.line_no,
                    });
                }
                Some(Token::HeaderOpen(_))
                | Some(Token::HorizontalRule)
                | Some(Token::UnorderedList { .. })
                | Some(Token::OrderedList { .. })
                | Some(Token::BlockQuote { .. })
                | Some(Token::CodeBlockOpen(_))
                | Some(Token::TableOpen(_)) => {
                    let ln = self.line_no;
                    flush(&mut current_text, &active, out, ln);
                    return Ok(StopReason::NextBlock);
                }
            }
        }
    }
}
