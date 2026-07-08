/// PGML 인라인 스타일 정의
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InlineStyle {
    Bold,
    Italic,
    Underline,
    Strikethrough, // CL (가운뎃줄)
    Highlight,     // HL (강조/형광펜)
    Color(String), // 정규화된 색상 표현 (예: "RED", "#FF0000", "RGB(255,0,0)", "CMYK(0,100,100,0)")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyleNode {
    pub style: InlineStyle,
}

/// 인라인 스타일 스택
/// [B I] 같이 여러 스타일이 동시에 열리고 [/TC]로 한 번에 닫히는 구조를 추적합니다.
/// Lenient: 잘못된 중첩이나 닫기 태그 불일치 시에도 패닉하지 않고 자동 보정합니다.
#[derive(Debug, Default)]
pub struct StyleStack {
    pub nodes: Vec<StyleNode>,
}

impl StyleStack {
    pub fn push(&mut self, style: InlineStyle) {
        // 중복 방지 (동일 스타일이 이미 열려있으면 중복 push 하지 않음)
        if !self.nodes.iter().any(|n| n.style == style) {
            self.nodes.push(StyleNode { style });
        }
    }

    /// 특정 스타일 하나만 개별적으로 닫습니다 (예: [/B])
    /// 스택에서 해당 스타일을 찾아 제거하고, 그 위에 쌓여있던 스타일을 반환합니다.
    pub fn close(&mut self, style: &InlineStyle) -> Vec<StyleNode> {
        let mut closed = Vec::new();
        if let Some(pos) = self.nodes.iter().rposition(|n| &n.style == style) {
            // 대상 스타일 위의 모든 노드를 일단 닫음 (LIFO 순서대로 pop)
            let mut temp = Vec::new();
            while self.nodes.len() > pos {
                temp.push(self.nodes.pop().unwrap());
            }
            // temp[0]은 닫으려는 대상 style 노드임
            // 닫으려는 스타일을 제외한 나머지 상위 노드들(temp[1..])은
            // Lenient 처리를 위해 closed 리스트에 역순으로 쌓거나 필요한 곳에서 활용 가능하도록 순서 보존
            closed = temp;
        }
        closed
    }

    /// [/TC] — 스타일 전체 초기화
    /// 현재 스택에 열려있는 모든 스타일을 역순으로 닫고 반환합니다.
    pub fn reset(&mut self) -> Vec<StyleNode> {
        let mut drained: Vec<StyleNode> = self.nodes.drain(..).collect();
        drained.reverse();
        drained
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_push_and_close() {
        let mut stack = StyleStack::default();
        stack.push(InlineStyle::Bold);
        stack.push(InlineStyle::Italic);

        // [/I] 개별 닫기
        let closed = stack.close(&InlineStyle::Italic);
        assert_eq!(closed.len(), 1);
        assert_eq!(closed[0].style, InlineStyle::Italic);
        assert_eq!(stack.nodes.len(), 1);
        assert_eq!(stack.nodes[0].style, InlineStyle::Bold);
    }

    #[test]
    fn test_cross_nesting_auto_correct() {
        let mut stack = StyleStack::default();
        stack.push(InlineStyle::Bold);
        stack.push(InlineStyle::Italic);

        // [/B] 개별 닫기 -> Bold 위에 올라와있던 Italic도 같이 닫힘 (closed[0] = Italic, closed[1] = Bold)
        let closed = stack.close(&InlineStyle::Bold);
        assert_eq!(closed.len(), 2);
        assert_eq!(closed[0].style, InlineStyle::Italic);
        assert_eq!(closed[1].style, InlineStyle::Bold);
        assert!(stack.is_empty());
    }

    #[test]
    fn test_reset_all() {
        let mut stack = StyleStack::default();
        stack.push(InlineStyle::Bold);
        stack.push(InlineStyle::Color("RED".to_string()));
        
        let closed = stack.reset();
        assert_eq!(closed.len(), 2);
        assert_eq!(closed[0].style, InlineStyle::Color("RED".to_string()));
        assert_eq!(closed[1].style, InlineStyle::Bold);
        assert!(stack.is_empty());
    }

    #[test]
    fn test_duplicate_push_ignored() {
        let mut stack = StyleStack::default();
        stack.push(InlineStyle::Bold);
        stack.push(InlineStyle::Bold);
        assert_eq!(stack.nodes.len(), 1);
    }
}
