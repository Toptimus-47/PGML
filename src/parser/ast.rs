#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyleNode<'a> {
    pub tag_name: &'a str,
    pub css_class: &'a str,
}

#[derive(Debug, Default)]
pub struct StyleStack<'a> {
    pub nodes: Vec<StyleNode<'a>>,
}

impl<'a> StyleStack<'a> {
    pub fn push(&mut self, node: StyleNode<'a>) {
        self.nodes.push(node);
    }

    pub fn pop(&mut self) -> Option<StyleNode<'a>> {
        self.nodes.pop()
    }
}
