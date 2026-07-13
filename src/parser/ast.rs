use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};
use std::collections::HashMap;

/// 문서의 최상위 구조
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Document {
    pub metadata: DocumentMetadata,
    pub root: AstNode,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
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
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AstNode {
    pub id: NodeId,
    pub node_type: NodeType,
    pub content: String,
    pub children: Vec<AstNode>,
    pub properties: NodeProperties,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NodeProperties {
    pub last_modified: DateTime<Utc>,
    pub modification_count: u32,
    pub attributes: HashMap<String, String>,
}

/// 노드 타입 정의
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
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
    fn test_ast_serialization_deserialization() {
        let mut doc = Document::new("Test Document".to_string());
        
        let p_node = AstNode::new(NodeType::Paragraph)
            .with_child(AstNode::new(NodeType::Text).with_content("Hello, PGML!".to_string()));
            
        doc.root = doc.root.with_child(p_node);

        let serialized = serde_json::to_string(&doc).expect("Serialization failed");
        let deserialized: Document = serde_json::from_str(&serialized).expect("Deserialization failed");

        assert_eq!(doc.metadata.title, deserialized.metadata.title);
        assert_eq!(doc.root.children.len(), deserialized.root.children.len());
        assert_eq!(deserialized.root.children[0].node_type, NodeType::Paragraph);
    }
}
