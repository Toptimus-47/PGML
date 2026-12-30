//! PGML 추상 구문 트리 (AST) 데이터 구조.
//!
//! v2.0 — `Documents/SDD_Revision_AST_v2.md` 승인안을 따른다.
//! 문서를 블록(Block/BlockType) 트리와 평탄화된 인라인 스팬(InlineSpan)으로 분리하고,
//! 원본 소스 위치 추적을 위한 SourceSpan을 도입한다.
//!
//! 편집 이력(수정 시각/횟수 등)은 AST의 책임이 아니므로 포함하지 않는다
//! (별도 형상관리/이력 모듈에서 다룰 예정, `pgml-editor-adapter-001`).

use crate::lexer::SpanAttr;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};

/// 문서의 최상위 구조.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Document {
    pub metadata: DocumentMetadata,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DocumentMetadata {
    pub title: String,
    pub author: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub version: u32,
}

/// 고유 노드 ID. 애플리케이션 생애 주기 내에서 자동 증가하는 전역 카운터로 발급한다.
///
/// 역직렬화 시에도 카운터를 로드된 최대값 이후로 전진시켜 신규 ID 충돌을 방지한다
/// (`Deserialize` 수동 구현 참조 — Sprint 1 T3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, PartialOrd, Ord)]
pub struct NodeId(u64);

/// NodeId 전역 카운터 — 값 발급(`new`)과 역직렬화(max 동기화)가 공유한다.
static NODE_ID_COUNTER: AtomicU64 = AtomicU64::new(0);

impl NodeId {
    pub fn new() -> Self {
        NodeId(NODE_ID_COUNTER.fetch_add(1, Ordering::SeqCst))
    }
}

impl<'de> Deserialize<'de> for NodeId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = u64::deserialize(deserializer)?;
        // 로드된 최대 ID 이후로 카운터를 전진 — Why: 역직렬화된 AST와 신규 노드의 ID 충돌 방지
        NODE_ID_COUNTER.fetch_max(value.saturating_add(1), Ordering::SeqCst);
        Ok(NodeId(value))
    }
}

impl Default for NodeId {
    fn default() -> Self {
        Self::new()
    }
}

/// 원본 소스(라인/컬럼) 위치. 파서 에러 리포팅과 에디터 커서 ↔ AST 노드 역매핑에 사용한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceSpan {
    pub start_line: u32,
    pub start_col: u32,
    pub end_line: u32,
    pub end_col: u32,
}

impl SourceSpan {
    /// 위치 정보가 아직 없는 경우(예: 프로그램에서 직접 생성한 노드)를 위한 기본값.
    pub fn unknown() -> Self {
        Self {
            start_line: 0,
            start_col: 0,
            end_line: 0,
            end_col: 0,
        }
    }
}

impl Default for SourceSpan {
    fn default() -> Self {
        Self::unknown()
    }
}

/// 블록 레벨 노드 — 문서 구조를 이루는 요소.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Block {
    pub id: NodeId,
    pub span: SourceSpan,
    pub kind: BlockType,
}

impl Block {
    pub fn new(kind: BlockType) -> Self {
        Self {
            id: NodeId::new(),
            span: SourceSpan::unknown(),
            kind,
        }
    }

    pub fn with_span(mut self, span: SourceSpan) -> Self {
        self.span = span;
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum BlockType {
    /// `[H1]`~`[H6]` 헤더. level 은 1~6 범위.
    Heading { level: u8, inline: Vec<InlineSpan> },
    /// 일반 단락.
    Paragraph { inline: Vec<InlineSpan> },
    /// `[CD]` 코드 블록. 내부 텍스트는 인라인 스타일이 적용되지 않는 순수 문자열이다.
    CodeBlock {
        language: Option<String>,
        code: String,
    },
    /// `> ` 인용문. 중첩 블록(문단/목록 등)을 포함할 수 있다.
    BlockQuote { children: Vec<Block> },
    /// `- `/`#. ` 순서 없는/있는 목록.
    List { ordered: bool, items: Vec<ListItem> },
    /// `[TL]`/`[TB]`/`[TBL]` 표.
    Table {
        name: Option<String>,
        rows: Vec<TableRow>,
    },
    /// `[HR]`/`[HZ]`/`[HRZ]` 가로줄.
    HorizontalRule,
    /// `[fn]` 각주 내용(문서 하단에 별도 표시). 참조 마커는 `SpanAttr::FootnoteRef`로 본문에 남는다.
    Footnote {
        label: Option<String>,
        children: Vec<Block>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ListItem {
    pub id: NodeId,
    pub span: SourceSpan,
    /// 중첩 목록/문단을 허용하기 위해 자식을 블록으로 둔다.
    pub children: Vec<Block>,
}

impl ListItem {
    pub fn new(children: Vec<Block>) -> Self {
        Self {
            id: NodeId::new(),
            span: SourceSpan::unknown(),
            children,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TableRow {
    pub id: NodeId,
    pub cells: Vec<TableCell>,
}

impl TableRow {
    pub fn new(cells: Vec<TableCell>) -> Self {
        Self {
            id: NodeId::new(),
            cells,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TableCell {
    pub id: NodeId,
    pub span: SourceSpan,
    pub inline: Vec<InlineSpan>,
}

impl TableCell {
    pub fn new(inline: Vec<InlineSpan>) -> Self {
        Self {
            id: NodeId::new(),
            span: SourceSpan::unknown(),
            inline,
        }
    }
}

/// 인라인 레벨 노드 — 텍스트 서식. 평탄화(flat) 구조로,
/// 굵게+기울임처럼 여러 스타일이 겹치는 구간은 하나의 InlineSpan에 속성을 모아 담는다.
/// (SDD_Revision_AST_v2.md §3.1 — PGML 명세에 중첩 인라인 요소가 없어 평탄 구조로 확정)
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct InlineSpan {
    pub id: NodeId,
    pub span: SourceSpan,
    pub text: String,
    pub attrs: Vec<SpanAttr>,
}

impl InlineSpan {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            id: NodeId::new(),
            span: SourceSpan::unknown(),
            text: text.into(),
            attrs: Vec::new(),
        }
    }

    pub fn with_attrs(mut self, attrs: Vec<SpanAttr>) -> Self {
        self.attrs = attrs;
        self
    }

    pub fn with_span(mut self, span: SourceSpan) -> Self {
        self.span = span;
        self
    }
}

impl Document {
    pub fn new(title: String) -> Self {
        let now = Utc::now();
        Self {
            metadata: DocumentMetadata {
                title,
                author: None,
                created_at: now,
                updated_at: now,
                version: 0,
            },
            blocks: Vec::new(),
        }
    }

    pub fn with_blocks(mut self, blocks: Vec<Block>) -> Self {
        self.blocks = blocks;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_node_id_increment() {
        let id1 = NodeId::new();
        let id2 = NodeId::new();
        assert_ne!(id1, id2);
    }

    #[test]
    fn test_node_id_deserialization_advances_counter() {
        // Why: 역직렬화된 큰 ID 이후로 전역 카운터가 전진해야 신규 발급이 충돌하지 않는다.
        let loaded: NodeId = serde_json::from_str("1000000000").expect("deserialize NodeId");
        assert_eq!(loaded.0, 1000000000);
        let next = NodeId::new();
        assert!(
            next.0 > 1000000000,
            "카운터가 역직렬화 값 이후로 전진해야 함: next={}",
            next.0
        );
    }

    #[test]
    fn test_ast_serialization_deserialization() {
        let inline = vec![InlineSpan::new("Hello, PGML!")];
        let paragraph = Block::new(BlockType::Paragraph { inline });
        let doc = Document::new("Test Document".to_string()).with_blocks(vec![paragraph]);

        let serialized = serde_json::to_string(&doc).expect("Serialization failed");
        let deserialized: Document =
            serde_json::from_str(&serialized).expect("Deserialization failed");

        assert_eq!(doc.metadata.title, deserialized.metadata.title);
        assert_eq!(doc.blocks.len(), deserialized.blocks.len());
        match &deserialized.blocks[0].kind {
            BlockType::Paragraph { inline } => {
                assert_eq!(inline.len(), 1);
                assert_eq!(inline[0].text, "Hello, PGML!");
            }
            other => panic!("unexpected block type: {:?}", other),
        }
    }

    #[test]
    fn test_inline_span_flat_attrs() {
        // "굵고 기울인" 텍스트는 하나의 InlineSpan에 속성 2개로 표현된다 (평탄화 확정 사항).
        let span = InlineSpan::new("굵고 기울인 텍스트")
            .with_attrs(vec![SpanAttr::Bold, SpanAttr::Italic]);
        assert_eq!(span.attrs.len(), 2);
        assert!(span.attrs.contains(&SpanAttr::Bold));
        assert!(span.attrs.contains(&SpanAttr::Italic));
    }

    #[test]
    fn test_heading_block() {
        let heading = Block::new(BlockType::Heading {
            level: 1,
            inline: vec![InlineSpan::new("최상위 헤더")],
        });
        match heading.kind {
            BlockType::Heading { level, .. } => assert_eq!(level, 1),
            other => panic!("unexpected block type: {:?}", other),
        }
    }

    #[test]
    fn test_list_with_nested_children() {
        let item = ListItem::new(vec![Block::new(BlockType::Paragraph {
            inline: vec![InlineSpan::new("첫 번째 항목")],
        })]);
        let list = Block::new(BlockType::List {
            ordered: false,
            items: vec![item],
        });
        match list.kind {
            BlockType::List { ordered, items } => {
                assert!(!ordered);
                assert_eq!(items.len(), 1);
            }
            other => panic!("unexpected block type: {:?}", other),
        }
    }

    #[test]
    fn test_table_structure() {
        let cell = TableCell::new(vec![InlineSpan::new("데이터1")]);
        let row = TableRow::new(vec![cell]);
        let table = Block::new(BlockType::Table {
            name: Some("테이블 이름".to_string()),
            rows: vec![row],
        });
        match table.kind {
            BlockType::Table { name, rows } => {
                assert_eq!(name.as_deref(), Some("테이블 이름"));
                assert_eq!(rows.len(), 1);
                assert_eq!(rows[0].cells.len(), 1);
            }
            other => panic!("unexpected block type: {:?}", other),
        }
    }

    #[test]
    fn test_footnote_reference_and_content_split() {
        // 참조 마커는 인라인 속성으로, 내용은 별도 블록으로 표현한다 (SDD §3 확정 사항).
        let reference = InlineSpan::new("본문 텍스트").with_attrs(vec![SpanAttr::FootnoteRef(1)]);
        let footnote = Block::new(BlockType::Footnote {
            label: None,
            children: vec![Block::new(BlockType::Paragraph {
                inline: vec![InlineSpan::new("각주 내용")],
            })],
        });

        assert!(reference.attrs.contains(&SpanAttr::FootnoteRef(1)));
        match footnote.kind {
            BlockType::Footnote { children, .. } => assert_eq!(children.len(), 1),
            other => panic!("unexpected block type: {:?}", other),
        }
    }

    #[test]
    fn test_source_span_default_is_unknown() {
        let span = SourceSpan::default();
        assert_eq!(span, SourceSpan::unknown());
    }
}
