//! 인라인 파싱 — [`Parser`](super::Parser)의 `collect_inline_run` 및 관련 로직.
//!
//! `ActiveAttrs`와 `StopReason`은 인라인 파싱 중 스타일 상태와 종료 원인을 추적한다.

use crate::error::ParseError;
use crate::ast::{InlineSpan, SourceSpan};
use crate::lexer::{ColorVal, SpanAttr, Token};
use super::Parser;

/// 인라인 서식(Bold/Italic/...)의 현재 활성 상태를 추적하는 누산기.
#[derive(Debug, Clone, Default)]
pub(crate) struct ActiveAttrs {
    pub(crate) bold: bool,
    pub(crate) italic: bool,
    pub(crate) underline: bool,
    pub(crate) strikethrough: bool,
    pub(crate) highlight: bool,
    pub(crate) color: Option<ColorVal>,
}

impl ActiveAttrs {
    pub(crate) fn apply_open(&mut self, attrs: &[SpanAttr]) {
        for attr in attrs {
            match attr {
                SpanAttr::Bold => self.bold = true,
                SpanAttr::Italic => self.italic = true,
                SpanAttr::Underline => self.underline = true,
                SpanAttr::Strikethrough => self.strikethrough = true,
                SpanAttr::Highlight => self.highlight = true,
                SpanAttr::Color(c) => self.color = Some(c.clone()),
                SpanAttr::FootnoteRef(_) | SpanAttr::Link(_) | SpanAttr::Image { .. } => {}
            }
        }
    }

    pub(crate) fn apply_close(&mut self, tag: Option<&str>) {
        match tag {
            None => *self = ActiveAttrs::default(),
            Some(t) => match t {
                "B" => self.bold = false,
                "I" => self.italic = false,
                "UL" => self.underline = false,
                "CL" => self.strikethrough = false,
                "HL" => self.highlight = false,
                "C" => self.color = None,
                _ => {}
            },
        }
    }

    pub(crate) fn to_vec(&self) -> Vec<SpanAttr> {
        let mut v = Vec::new();
        if self.bold { v.push(SpanAttr::Bold); }
        if self.italic { v.push(SpanAttr::Italic); }
        if self.underline { v.push(SpanAttr::Underline); }
        if self.strikethrough { v.push(SpanAttr::Strikethrough); }
        if self.highlight { v.push(SpanAttr::Highlight); }
        if let Some(c) = &self.color { v.push(SpanAttr::Color(c.clone())); }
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
        let span = SourceSpan { start_line: line_no, start_col: 0, end_line: line_no, end_col: 0 };
        out.push(InlineSpan::new(std::mem::take(current_text)).with_attrs(active.to_vec()).with_span(span));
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
                    active.apply_close(tag.as_deref());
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
                        return Err(ParseError::UnclosedTag { tag: "fn".to_string(), start_line: self.line_no });
                    }

                    let idx = (self.footnotes.len() + 1) as u32;
                    self.footnotes.push(
                        crate::ast::Block::new(
                            crate::ast::BlockType::Footnote {
                                label,
                                children: vec![
                                    crate::ast::Block::new(
                                        crate::ast::BlockType::Paragraph { inline: fn_inline },
                                    ),
                                ],
                            },
                        ),
                    );
                    out.push(
                        InlineSpan::new("")
                            .with_attrs(vec![SpanAttr::FootnoteRef(idx)])
                            .with_span(SourceSpan { start_line: ln, start_col: 0, end_line: ln, end_col: 0 }),
                    );
                }
                Some(Token::Comment(_)) => {
                    self.bump();
                }
                Some(Token::CodeBlockClose) | Some(Token::TableClose) | Some(Token::FootnoteClose) => {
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
                | Some(Token::UnorderedList)
                | Some(Token::OrderedList)
                | Some(Token::BlockQuote)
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
