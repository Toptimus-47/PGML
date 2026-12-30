//! 블록 파싱 — [`Parser`](super::Parser)의 개별 블록 타입별 파싱 메서드.

use super::Parser;
use super::inline::{ActiveAttrs, StopReason};
use crate::ast::{Block, BlockType, InlineSpan, ListItem, SourceSpan, TableCell, TableRow};
use crate::error::ParseError;
use crate::lexer::Token;

impl<'a> Parser<'a> {
    /// 다음 블록 하나를 파싱한다. 빈 줄이나 주석은 `None`을 반환한다.
    pub(crate) fn parse_block(&mut self) -> Result<Option<Block>, ParseError> {
        match self.peek() {
            None => Ok(None),
            Some(Token::Newline) => {
                self.bump();
                Ok(None)
            }
            Some(Token::Comment(_)) => {
                self.bump();
                self.consume_optional_newline();
                Ok(None)
            }
            Some(Token::HeaderOpen(level)) => {
                let level = *level;
                let start_line = self.line_no;
                self.bump();
                let inline = self.parse_inline_line()?;
                Ok(Some(
                    Block::new(BlockType::Heading { level, inline })
                        .with_span(self.span_from(start_line)),
                ))
            }
            Some(Token::HorizontalRule) => {
                let start_line = self.line_no;
                self.bump();
                self.consume_optional_newline();
                Ok(Some(
                    Block::new(BlockType::HorizontalRule).with_span(self.span_from(start_line)),
                ))
            }
            Some(Token::CodeBlockOpen(_)) => self.parse_code_block(),
            Some(Token::TableOpen(_)) => self.parse_table(),
            Some(Token::UnorderedList { indent }) => {
                let indent = *indent;
                self.parse_list(false, indent)
            }
            Some(Token::OrderedList { indent }) => {
                let indent = *indent;
                self.parse_list(true, indent)
            }
            Some(Token::BlockQuote { indent }) => {
                let indent = *indent;
                self.parse_blockquote(indent)
            }
            Some(Token::Error(e)) => Err(e.clone()),
            _ => self.parse_paragraph(),
        }
    }

    /// `[CD]` ~ `[/CD]` 코드 블록.
    fn parse_code_block(&mut self) -> Result<Option<Block>, ParseError> {
        let start_line = self.line_no;
        let language = match self.bump() {
            Some(Token::CodeBlockOpen(lang)) => lang,
            _ => unreachable!("parse_code_block은 CodeBlockOpen에서만 호출된다"),
        };

        let mut buf = String::new();
        loop {
            match self.peek() {
                None => {
                    return Err(ParseError::UnclosedTag {
                        tag: "CD".to_string(),
                        start_line,
                    });
                }
                Some(Token::CodeBlockClose) => {
                    self.bump();
                    break;
                }
                Some(Token::Newline) => {
                    buf.push('\n');
                    self.bump();
                }
                Some(Token::Text(_)) => {
                    if let Some(Token::Text(s)) = self.bump() {
                        buf.push_str(&s);
                    }
                }
                Some(_) => {
                    self.bump();
                }
            }
        }

        if let Some(stripped) = buf.strip_prefix('\n') {
            buf = stripped.to_string();
        }
        if let Some(stripped) = buf.strip_suffix('\n') {
            buf = stripped.to_string();
        }

        self.consume_optional_newline();
        Ok(Some(
            Block::new(BlockType::CodeBlock {
                language,
                code: buf,
            })
            .with_span(self.span_from(start_line)),
        ))
    }

    /// `[TL]`/`[TB]`/`[TBL]` ~ `[/TL]` 등 표.
    fn parse_table(&mut self) -> Result<Option<Block>, ParseError> {
        let start_line = self.line_no;
        let name = match self.bump() {
            Some(Token::TableOpen(n)) => n,
            _ => unreachable!("parse_table은 TableOpen에서만 호출된다"),
        };

        let mut rows: Vec<TableRow> = Vec::new();
        let mut current_row_cells: Vec<Vec<InlineSpan>> = Vec::new();
        let mut current_cell_inlines: Vec<InlineSpan> = Vec::new();
        let mut current_text: String = String::new();
        let mut active = ActiveAttrs::default();

        let flush_text = |current_text: &mut String,
                          active: &ActiveAttrs,
                          inlines: &mut Vec<InlineSpan>,
                          line_no: u32| {
            if !current_text.is_empty() {
                let text = std::mem::take(current_text);
                let span =
                    InlineSpan::new(text)
                        .with_attrs(active.to_vec())
                        .with_span(SourceSpan {
                            start_line: line_no,
                            start_col: 0,
                            end_line: line_no,
                            end_col: 0,
                        });
                inlines.push(span);
            }
        };

        let finish_cell = |current_text: &mut String,
                           active: &ActiveAttrs,
                           current_cell_inlines: &mut Vec<InlineSpan>,
                           current_row_cells: &mut Vec<Vec<InlineSpan>>,
                           line_no: u32| {
            flush_text(current_text, active, current_cell_inlines, line_no);
            // Why: 셀 경계가 이미 있었거나(=current_row_cells 비어있지 않음) 내용이 있으면
            //      말미 빈 셀도 보존한다. 완전히 빈 줄(경계·내용 모두 없음)은 셀을 만들지 않는다 (G3, WS2-b).
            if !current_cell_inlines.is_empty() || !current_row_cells.is_empty() {
                current_row_cells.push(std::mem::take(current_cell_inlines));
            }
        };

        loop {
            match self.peek() {
                None => {
                    return Err(ParseError::UnclosedTag {
                        tag: "TL/TB/TBL".to_string(),
                        start_line,
                    });
                }
                Some(Token::TableClose) => {
                    self.bump();
                    finish_cell(
                        &mut current_text,
                        &active,
                        &mut current_cell_inlines,
                        &mut current_row_cells,
                        self.line_no,
                    );
                    if !current_row_cells.is_empty() {
                        rows.push(Self::build_table_row_from_spans(&current_row_cells));
                        current_row_cells.clear();
                    }
                    break;
                }
                Some(Token::Newline) => {
                    finish_cell(
                        &mut current_text,
                        &active,
                        &mut current_cell_inlines,
                        &mut current_row_cells,
                        self.line_no,
                    );
                    if !current_row_cells.is_empty() {
                        rows.push(Self::build_table_row_from_spans(&current_row_cells));
                        current_row_cells.clear();
                    }
                    active = ActiveAttrs::default();
                    self.bump();
                }
                Some(Token::Text(_)) => {
                    if let Some(Token::Text(s)) = self.bump() {
                        let sep = if s.contains('\t') { "\t" } else { "    " };
                        let parts: Vec<&str> = s.split(sep).collect();
                        for (i, part) in parts.iter().enumerate() {
                            let trimmed = part.trim();
                            if i > 0 {
                                flush_text(
                                    &mut current_text,
                                    &active,
                                    &mut current_cell_inlines,
                                    self.line_no,
                                );
                                // Why: 구분자를 만날 때마다 빈 셀도 push해 열 위치를 보존한다 (G3, WS2-b).
                                //      기존 `!is_empty()` 가드는 연속 구분자 사이의 빈 셀을 소실시켰다.
                                current_row_cells.push(std::mem::take(&mut current_cell_inlines));
                            }
                            if !trimmed.is_empty() {
                                current_text.push_str(trimmed);
                            }
                        }
                    }
                }
                Some(Token::SpanOpen(attrs)) => {
                    flush_text(
                        &mut current_text,
                        &active,
                        &mut current_cell_inlines,
                        self.line_no,
                    );
                    active.apply_open(attrs);
                    self.bump();
                }
                Some(Token::SpanClose(tag)) => {
                    let ln = self.line_no;
                    flush_text(&mut current_text, &active, &mut current_cell_inlines, ln);
                    if let Err(m) = active.apply_close(tag.as_deref()) {
                        return Err(ParseError::MismatchedCloseTag {
                            expected: m.expected,
                            found: m.found,
                            line: ln,
                        });
                    }
                    self.bump();
                }
                Some(Token::Escaped(c)) => {
                    current_text.push_str(c);
                    self.bump();
                }
                Some(Token::SoftLineBreak) => {
                    current_text.push(' ');
                    self.bump();
                }
                Some(Token::Error(e)) => return Err(e.clone()),
                _ => {
                    self.bump();
                }
            }
        }

        // Normalize: pad all rows to the max cell count across the table
        Self::normalize_table_rows(&mut rows);

        self.consume_optional_newline();
        Ok(Some(
            Block::new(BlockType::Table { name, rows }).with_span(self.span_from(start_line)),
        ))
    }

    /// Pad all rows to the maximum number of cells found in the table.
    /// Rows with fewer cells get empty `TableCell` entries appended.
    fn normalize_table_rows(rows: &mut [TableRow]) {
        let max_cells = rows.iter().map(|r| r.cells.len()).max().unwrap_or(0);
        for row in rows.iter_mut() {
            while row.cells.len() < max_cells {
                row.cells.push(TableCell::new(Vec::new()));
            }
        }
    }

    fn build_table_row_from_spans(cells: &[Vec<InlineSpan>]) -> TableRow {
        let table_cells = cells
            .iter()
            .map(|spans| TableCell::new(spans.clone()))
            .collect();
        TableRow::new(table_cells)
    }

    /// `- `/`#. ` 목록. `indent` 는 이 목록의 들여쓰기 깊이(0-based)다.
    fn parse_list(&mut self, ordered: bool, indent: u8) -> Result<Option<Block>, ParseError> {
        let start_line = self.line_no;
        let mut items = Vec::new();

        loop {
            self.bump();
            let item_start_line = self.line_no;
            let inline = self.parse_inline_line()?;
            let paragraph = Block::new(BlockType::Paragraph { inline })
                .with_span(self.span_from(item_start_line));

            // Why: 중첩 블록은 항목 본문(children[0] = Paragraph) 뒤에 등장 순서대로 붙는다 (ADR-S6 §2.1-2).
            //      같은 깊이 = 다음 항목, 더 깊음 = 자식, 그 외 = 상위로 제어 반환.
            let mut children = vec![paragraph];
            while let Some(child) = self.parse_nested_child(indent)? {
                children.push(child);
            }
            items.push(ListItem::new(children));

            match self.peek().cloned() {
                Some(Token::UnorderedList { indent: i }) if !ordered && i == indent => continue,
                Some(Token::OrderedList { indent: i }) if ordered && i == indent => continue,
                _ => break,
            }
        }

        Ok(Some(
            Block::new(BlockType::List { ordered, items }).with_span(self.span_from(start_line)),
        ))
    }

    /// `> ` 인용문. `indent` 는 이 인용문의 들여쓰기 깊이(0-based)다.
    fn parse_blockquote(&mut self, indent: u8) -> Result<Option<Block>, ParseError> {
        let start_line = self.line_no;
        let mut children = Vec::new();

        loop {
            self.bump();
            let line_start = self.line_no;
            let inline = self.parse_inline_line()?;
            children.push(
                Block::new(BlockType::Paragraph { inline }).with_span(self.span_from(line_start)),
            );

            while let Some(child) = self.parse_nested_child(indent)? {
                children.push(child);
            }

            match self.peek().cloned() {
                Some(Token::BlockQuote { indent: i }) if i == indent => continue,
                _ => break,
            }
        }

        Ok(Some(
            Block::new(BlockType::BlockQuote { children }).with_span(self.span_from(start_line)),
        ))
    }

    /// `parent_indent` 보다 깊은 표식이 있으면 자식 블록으로 파싱한다.
    ///
    /// Why: 깊이 비교 판정은 parser 단일 책임이다 — lexer 는 수치만 전달한다(ADR-S6 §2.1).
    ///      같은 깊이의 다른 종류 표식은 §1.5.4 "혼합 시 새 목록" 규칙에 따라 자식이 아니라 형제다.
    ///      `peek()` 불변 차용과 `&mut self` 충돌을 피하려고 `cloned()` 로 값을 먼저 확정한다.
    fn parse_nested_child(&mut self, parent_indent: u8) -> Result<Option<Block>, ParseError> {
        match self.peek().cloned() {
            Some(Token::UnorderedList { indent }) if indent > parent_indent => {
                self.parse_list(false, indent)
            }
            Some(Token::OrderedList { indent }) if indent > parent_indent => {
                self.parse_list(true, indent)
            }
            Some(Token::BlockQuote { indent }) if indent > parent_indent => {
                self.parse_blockquote(indent)
            }
            _ => Ok(None),
        }
    }

    /// 일반 단락.
    fn parse_paragraph(&mut self) -> Result<Option<Block>, ParseError> {
        let start_line = self.line_no;
        let mut inline = Vec::new();

        loop {
            let stop = self.collect_inline_run(&mut inline, false)?;
            match stop {
                StopReason::Eof | StopReason::NextBlock => break,
                StopReason::Newline => {
                    // Why: 주석 라인은 문서 구조(AST)에 포함되지 않는다(§3). 주석을 먼저 소비하지 않으면
                    //      주석 자리마다 이어붙임 구분 공백이 span 으로 누적된다 (L2-7).
                    self.skip_comment_lines();
                    if self.peek().is_none() {
                        break;
                    }
                    if self.peek_is_blank_line() {
                        self.bump();
                        break;
                    }
                    if self.peek_starts_new_block() {
                        break;
                    }
                    let ended_line = self.line_no.saturating_sub(1);
                    let span = SourceSpan {
                        start_line: ended_line,
                        start_col: 0,
                        end_line: ended_line,
                        end_col: 0,
                    };
                    inline.push(InlineSpan::new(" ").with_span(span));
                }
                StopReason::FootnoteClose => {
                    unreachable!("최상위 문단 파싱은 FootnoteClose로 멈추지 않는다")
                }
            }
        }

        if inline.is_empty() {
            return Ok(None);
        }
        Ok(Some(
            Block::new(BlockType::Paragraph { inline }).with_span(self.span_from(start_line)),
        ))
    }
}
