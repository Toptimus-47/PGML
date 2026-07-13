# PGML Data Structure & Diff System Specification

**문서 버전**: 1.0  
**작성일**: 2026-07-13  
**대상**: LLM IDE 개발팀

---

## 1. PGML 데이터 구조

### 1.1 핵심 타입 정의

```rust
use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};
use std::collections::HashMap;

/// 문서의 최상위 구조
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Document {
    pub metadata: DocumentMetadata,
    pub root: AstNode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentMetadata {
    pub title: String,
    pub author: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub version: u32,
}

/// 고유 노드 ID
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
pub struct NodeId(u64);

impl NodeId {
    pub fn new() -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        NodeId(COUNTER.fetch_add(1, Ordering::SeqCst))
    }
}

/// 추상 구문 트리 노드
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AstNode {
    pub id: NodeId,
    pub node_type: NodeType,
    pub content: String,
    pub children: Vec<AstNode>,
    pub properties: NodeProperties,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeProperties {
    pub last_modified: DateTime<Utc>,
    pub modification_count: u32,
    pub attributes: HashMap<String, String>,
}

/// 노드 타입 정의
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum NodeType {
    Document,
    Heading(u8),           // 1-6
    Paragraph,
    Text,
    Bold,
    Italic,
    CodeBlock { language: String },
    InlineCode,
    List { ordered: bool },
    ListItem,
    BlockQuote,
    Link { url: String },
    Image { src: String, alt: String },
    HorizontalRule,
    Table { rows: u32, cols: u32 },
    TableRow,
    TableCell,
}

impl AstNode {
    pub fn new(node_type: NodeType) -> Self {
        Self {
            id: NodeId::new(),
            node_type,
            content: String::new(),
            children: Vec::new(),
            properties: NodeProperties {
                last_modified: Utc::now(),
                modification_count: 0,
                attributes: HashMap::new(),
            },
        }
    }

    pub fn with_content(mut self, content: String) -> Self {
        self.content = content;
        self
    }

    pub fn with_child(mut self, child: AstNode) -> Self {
        self.children.push(child);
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
            root: AstNode::new(NodeType::Document),
        }
    }
}
