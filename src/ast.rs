#[derive(Debug, PartialEq)]
pub struct ListItem {
    pub content: Vec<Node>,
    pub nested: Option<Box<Node>>,
}

#[derive(Debug, PartialEq)]
pub enum ListKind {
    Ordered(u16),
    Unordered,
}

#[derive(Debug, PartialEq)]
pub enum Node {
    Document(Vec<Node>),
    Heading(u8, Vec<Node>),
    Paragraph(Vec<Node>),
    BlockQuote(Vec<Node>),
    CodeBlock {
        lang: Option<String>,
        content: String,
    },
    HorizontalRule,
    List(ListKind, Vec<ListItem>),
    Table(Vec<Node>, Vec<Vec<Node>>),
    Text(String),
    Bold(Vec<Node>),
    Italic(Vec<Node>),
    BoldItalic(Vec<Node>),
    InlineCode(String),
}
