use crate::ast::{ListItem, ListKind, Node};
use crate::lexer::{Token, TokenType};

pub struct Parser {
    tokens: Vec<Token>,
    position: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            position: 0,
        }
    }

    pub fn parse(&mut self) -> Node {
        let mut nodes = Vec::new();
        while !self.is_at_end() {
            if let Some(node) = self.parse_block() {
                nodes.push(node);
            }
        }
        Node::Document(nodes)
    }

    fn peek(&self) -> &TokenType {
        &self.tokens[self.position].token_type
    }

    fn advance(&mut self) -> &TokenType {
        let token = &self.tokens[self.position].token_type;
        self.position += 1;
        token
    }

    fn is_at_end(&self) -> bool {
        matches!(self.peek(), TokenType::Eof)
    }

    fn consume_new_lines(&mut self) {
        while matches!(self.peek(), TokenType::NewLine | TokenType::BlankLine) {
            self.advance();
        }
    }

    fn parse_block(&mut self) -> Option<Node> {
        match self.peek() {
            TokenType::BlankLine | TokenType::NewLine => {
                self.advance();
                None
            }
            TokenType::Heading(_) => Some(self.parse_heading()),
            TokenType::BlockQuote => Some(self.parse_block_quote()),
            TokenType::CodeFence => Some(self.parse_code_block()),
            TokenType::HorizontalRule => {
                self.advance();
                Some(Node::HorizontalRule)
            }
            TokenType::ListBullet => Some(self.parse_list(ListKind::Unordered)),
            TokenType::ListOrdered(n) => {
                let start: u16 = n.parse().unwrap_or(1);
                Some(self.parse_list(ListKind::Ordered(start)))
            }
            TokenType::TablePipe => Some(self.parse_table()),
            _ => Some(self.parse_paragraph()),
        }
    }

    fn parse_heading(&mut self) -> Node {
        let level = match self.advance() {
            TokenType::Heading(l) => *l,
            _ => unreachable!(),
        };
        let children = self.parse_inlines();
        self.consume_new_lines();
        Node::Heading(level, children)
    }

    fn parse_block_quote(&mut self) -> Node {
        let mut children = Vec::new();
        while matches!(self.peek(), TokenType::BlockQuote) {
            self.advance(); // consume >
            let inlines = self.parse_inlines();
            if !inlines.is_empty() {
                children.push(Node::Paragraph(inlines));
            }
            self.consume_new_lines();
        }
        Node::BlockQuote(children)
    }

    fn parse_code_block(&mut self) -> Node {
        self.advance(); // opening CodeFence

        // optional lang
        let lang = if matches!(self.peek(), TokenType::CodeFenceLang) {
            self.advance(); // consume CodeFenceLang
            if let TokenType::Text(s) = self.advance() {
                Some(s.clone())
            } else {
                None
            }
        } else {
            None
        };

        // content is a single Text token
        let content = if let TokenType::Text(s) = self.peek() {
            let s = s.clone();
            self.advance();
            s
        } else {
            String::new()
        };

        if matches!(self.peek(), TokenType::CodeFence) {
            self.advance(); // closing CodeFence
        }

        Node::CodeBlock { lang, content }
    }

    fn parse_list(&mut self, kind: ListKind) -> Node {
        let mut items = Vec::new();
        let is_bullet = matches!(kind, ListKind::Unordered);

        loop {
            let is_same_kind = if is_bullet {
                matches!(self.peek(), TokenType::ListBullet)
            } else {
                matches!(self.peek(), TokenType::ListOrdered(_))
            };

            if !is_same_kind {
                break;
            }

            self.advance(); // consume bullet or number token
            let content = self.parse_inlines();
            self.consume_new_lines();
            items.push(ListItem {
                content,
                nested: None,
            });
        }

        Node::List(kind, items)
    }

    fn parse_table(&mut self) -> Node {
        let headers = self.parse_table_row();
        if matches!(self.peek(), TokenType::TablePipe) {
            self.parse_table_row();
        }
        let mut rows = Vec::new();
        while matches!(self.peek(), TokenType::TablePipe) {
            let row = self.parse_table_row();
            if !row.is_empty() {
                rows.push(row)
            }
        }
        Node::Table(headers, rows)
    }

    fn parse_table_row(&mut self) -> Vec<Node> {
        let mut cells = Vec::new();
        while matches!(self.peek(), TokenType::TablePipe) {
            self.advance(); // consume |
            match self.peek() {
                TokenType::Text(_) => {
                    if let TokenType::Text(s) = self.advance() {
                        cells.push(Node::Text(s.clone()));
                    }
                }
                TokenType::TableDelimiter => {
                    self.advance(); // consume and skip delimiter
                }
                TokenType::NewLine | TokenType::BlankLine | TokenType::Eof => break,
                _ => {
                    self.advance(); // consume anything else to avoid looping
                }
            }
        }
        self.consume_new_lines();
        cells
    }

    fn parse_paragraph(&mut self) -> Node {
        let children = self.parse_inlines();
        self.consume_new_lines();
        Node::Paragraph(children)
    }

    // ---- inline parsers ----

    fn parse_inlines(&mut self) -> Vec<Node> {
        self.parse_inlines_until(None)
    }

    fn parse_inlines_until(&mut self, stop_at: Option<&TokenType>) -> Vec<Node> {
        let mut nodes = Vec::new();
        loop {
            if let Some(stop) = stop_at {
                if self.peek() == stop {
                    break;
                }
            }
            match self.peek() {
                TokenType::Text(s) => {
                    let s = s.clone();
                    self.advance();
                    nodes.push(Node::Text(s));
                }
                TokenType::Bold => nodes.push(self.parse_emphasis(TokenType::Bold)),
                TokenType::Italic => nodes.push(self.parse_emphasis(TokenType::Italic)),
                TokenType::BoldItalic => nodes.push(self.parse_emphasis(TokenType::BoldItalic)),
                TokenType::InlineCode => nodes.push(self.parse_inline_code()),
                TokenType::NewLine | TokenType::BlankLine | TokenType::Eof => break,
                _ => break,
            }
        }
        nodes
    }

    fn parse_emphasis(&mut self, kind: TokenType) -> Node {
        self.advance(); // opening token
        let children = self.parse_inlines_until(Some(&kind));
        if self.peek() == &kind {
            self.advance(); // closing token
        }
        match kind {
            TokenType::Bold => Node::Bold(children),
            TokenType::Italic => Node::Italic(children),
            TokenType::BoldItalic => Node::BoldItalic(children),
            _ => unreachable!(),
        }
    }

    fn parse_inline_code(&mut self) -> Node {
        self.advance(); // opening InlineCode
        let content = if let TokenType::Text(s) = self.peek() {
            let s = s.clone();
            self.advance();
            s
        } else {
            String::new()
        };
        if matches!(self.peek(), TokenType::InlineCode) {
            self.advance(); // closing InlineCode
        }
        Node::InlineCode(content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::{ListKind, Node};
    use crate::lexer::Lexer;

    // runs the full pipeline: str -> tokens -> AST
    fn parse(input: &str) -> Node {
        let mut lexer = Lexer::new(input.to_string());
        let tokens = lexer.tokenize();
        let mut parser = Parser::new(tokens);
        parser.parse()
    }

    // ---- document ----

    #[test]
    fn test_empty_input_produces_empty_document() {
        let node = parse("");
        assert_eq!(node, Node::Document(vec![]));
    }

    // ---- headings ----

    #[test]
    fn test_heading_level_one() {
        let node = parse("# Hello");
        assert_eq!(
            node,
            Node::Document(vec![Node::Heading(1, vec![Node::Text("Hello".into())])])
        );
    }

    #[test]
    fn test_heading_level_three() {
        let node = parse("### Hello");
        assert_eq!(
            node,
            Node::Document(vec![Node::Heading(3, vec![Node::Text("Hello".into())])])
        );
    }

    #[test]
    fn test_heading_with_inline_bold() {
        let node = parse("## **bold**");
        assert_eq!(
            node,
            Node::Document(vec![Node::Heading(
                2,
                vec![Node::Bold(vec![Node::Text("bold".into())])]
            )])
        );
    }

    // ---- paragraphs ----

    #[test]
    fn test_plain_text_becomes_paragraph() {
        let node = parse("hello world");
        assert_eq!(
            node,
            Node::Document(vec![Node::Paragraph(vec![Node::Text(
                "hello world".into()
            )])])
        );
    }

    #[test]
    fn test_blank_line_separates_paragraphs() {
        let node = parse("first\n\nsecond");
        assert_eq!(
            node,
            Node::Document(vec![
                Node::Paragraph(vec![Node::Text("first".into())]),
                Node::Paragraph(vec![Node::Text("second".into())]),
            ])
        );
    }

    // ---- inline emphasis ----

    #[test]
    fn test_bold() {
        let node = parse("**hello**");
        assert_eq!(
            node,
            Node::Document(vec![Node::Paragraph(vec![Node::Bold(vec![Node::Text(
                "hello".into()
            )])])])
        );
    }

    #[test]
    fn test_italic() {
        let node = parse("*hello*");
        assert_eq!(
            node,
            Node::Document(vec![Node::Paragraph(vec![Node::Italic(vec![Node::Text(
                "hello".into()
            )])])])
        );
    }

    #[test]
    fn test_bold_italic() {
        let node = parse("***hello***");
        assert_eq!(
            node,
            Node::Document(vec![Node::Paragraph(vec![Node::BoldItalic(vec![
                Node::Text("hello".into())
            ])])])
        );
    }

    #[test]
    fn test_inline_code() {
        let node = parse("`code`");
        assert_eq!(
            node,
            Node::Document(vec![Node::Paragraph(vec![Node::InlineCode("code".into())])])
        );
    }

    #[test]
    fn test_mixed_inlines_in_paragraph() {
        let node = parse("hello **world**");
        assert_eq!(
            node,
            Node::Document(vec![Node::Paragraph(vec![
                Node::Text("hello ".into()),
                Node::Bold(vec![Node::Text("world".into())]),
            ])])
        );
    }

    // ---- block quote ----

    #[test]
    fn test_block_quote() {
        let node = parse("> quoted");
        assert_eq!(
            node,
            Node::Document(vec![Node::BlockQuote(vec![Node::Paragraph(vec![
                Node::Text("quoted".into())
            ])])])
        );
    }

    // ---- horizontal rule ----

    #[test]
    fn test_horizontal_rule() {
        let node = parse("---");
        assert_eq!(node, Node::Document(vec![Node::HorizontalRule]));
    }

    // ---- code block ----

    #[test]
    fn test_code_block_no_lang() {
        let node = parse("```\nsome code\n```\n");
        assert_eq!(
            node,
            Node::Document(vec![Node::CodeBlock {
                lang: None,
                content: "\nsome code\n".into(),
            }])
        );
    }

    #[test]
    fn test_code_block_with_lang() {
        let node = parse("```rust\nlet x = 1;\n```\n");
        assert_eq!(
            node,
            Node::Document(vec![Node::CodeBlock {
                lang: Some("rust".into()),
                content: "\nlet x = 1;\n".into(),
            }])
        );
    }

    // ---- lists ----

    #[test]
    fn test_unordered_list_single_item() {
        let node = parse("- item");
        assert_eq!(
            node,
            Node::Document(vec![Node::List(
                ListKind::Unordered,
                vec![crate::ast::ListItem {
                    content: vec![Node::Text("item".into())],
                    nested: None,
                }]
            )])
        );
    }

    #[test]
    fn test_unordered_list_multiple_items() {
        let node = parse("- one\n- two\n- three\n");
        assert_eq!(
            node,
            Node::Document(vec![Node::List(
                ListKind::Unordered,
                vec![
                    crate::ast::ListItem {
                        content: vec![Node::Text("one".into())],
                        nested: None,
                    },
                    crate::ast::ListItem {
                        content: vec![Node::Text("two".into())],
                        nested: None,
                    },
                    crate::ast::ListItem {
                        content: vec![Node::Text("three".into())],
                        nested: None,
                    },
                ]
            )])
        );
    }

    #[test]
    fn test_ordered_list() {
        let node = parse("1. first\n2. second\n");
        assert_eq!(
            node,
            Node::Document(vec![Node::List(
                ListKind::Ordered(1),
                vec![
                    crate::ast::ListItem {
                        content: vec![Node::Text("first".into())],
                        nested: None,
                    },
                    crate::ast::ListItem {
                        content: vec![Node::Text("second".into())],
                        nested: None,
                    },
                ]
            )])
        );
    }

    #[test]
    fn test_ordered_list_preserves_start_number() {
        let node = parse("3. third\n4. fourth\n");
        assert_eq!(
            node,
            Node::Document(vec![Node::List(
                ListKind::Ordered(3),
                vec![
                    crate::ast::ListItem {
                        content: vec![Node::Text("third".into())],
                        nested: None,
                    },
                    crate::ast::ListItem {
                        content: vec![Node::Text("fourth".into())],
                        nested: None,
                    },
                ]
            )])
        );
    }

    // ---- table ----

    #[test]
    fn test_table_with_delimiter_first_row() {
        let node = parse("|------|------|\n| table| table|\n");
        if let Node::Document(children) = node {
            assert!(!children.is_empty(), "expected at least one node");
            assert!(matches!(children[0], Node::Table(_, _)));
        } else {
            panic!("expected Document node");
        }
    }

    #[test]
    fn test_table_headers() {
        let node = parse("| a | b |\n| --- | --- |\n");
        if let Node::Document(children) = node {
            if let Node::Table(headers, _) = &children[0] {
                assert_eq!(headers[0], Node::Text("a".into()));
                assert_eq!(headers[1], Node::Text("b".into()));
                return;
            }
        }
        panic!("expected Table node");
    }

    #[test]
    fn test_table_with_data_row() {
        let node = parse("| a | b |\n| --- | --- |\n| 1 | 2 |\n");
        if let Node::Document(children) = node {
            if let Node::Table(_, rows) = &children[0] {
                let first_row = &rows[0];
                assert_eq!(first_row[0], Node::Text("1".into()));
                assert_eq!(first_row[1], Node::Text("2".into()));
                return;
            }
        }
        panic!("expected Table node with data rows");
    }

    // ---- multi-block documents ----

    #[test]
    fn test_heading_followed_by_paragraph() {
        let node = parse("# Title\n\nSome text");
        assert_eq!(
            node,
            Node::Document(vec![
                Node::Heading(1, vec![Node::Text("Title".into())]),
                Node::Paragraph(vec![Node::Text("Some text".into())]),
            ])
        );
    }

    #[test]
    fn test_horizontal_rule_between_paragraphs() {
        let node = parse("above\n\n---\n\nbelow");
        assert_eq!(
            node,
            Node::Document(vec![
                Node::Paragraph(vec![Node::Text("above".into())]),
                Node::HorizontalRule,
                Node::Paragraph(vec![Node::Text("below".into())]),
            ])
        );
    }
    // ---- table edge cases ----

    #[test]
    fn test_table_delimiter_only_rows_not_in_output() {
        let node = parse("| a | b |\n|---|---|\n| 1 | 2 |\n");
        if let Node::Document(children) = node {
            if let Node::Table(_, rows) = &children[0] {
                // delimiter row must not appear as a data row
                assert_eq!(rows.len(), 1);
                return;
            }
        }
        panic!("expected Table node");
    }

    #[test]
    fn test_table_multiple_data_rows() {
        let node = parse("| a |\n|---|\n| 1 |\n| 2 |\n| 3 |\n");
        if let Node::Document(children) = node {
            if let Node::Table(_, rows) = &children[0] {
                assert_eq!(rows.len(), 3);
                return;
            }
        }
        panic!("expected Table node");
    }

    #[test]
    fn test_table_does_not_consume_following_paragraph() {
        let node = parse("| a |\n|---|\n| 1 |\n\nsome text\n");
        if let Node::Document(children) = &node {
            assert_eq!(children.len(), 2);
            assert!(matches!(children[0], Node::Table(_, _)));
            assert!(matches!(children[1], Node::Paragraph(_)));
        } else {
            panic!("expected Document with two nodes");
        }
    }

    // ---- general edge cases ----

    #[test]
    fn test_empty_heading_content() {
        let node = parse("#\n");
        // no space after # so should be text, not heading
        if let Node::Document(children) = node {
            assert!(!matches!(children[0], Node::Heading(_, _)));
        }
    }

    #[test]
    fn test_multiple_blank_lines_between_paragraphs() {
        let node = parse("first\n\n\n\nsecond");
        if let Node::Document(children) = node {
            let paragraphs: Vec<_> = children
                .iter()
                .filter(|n| matches!(n, Node::Paragraph(_)))
                .collect();
            assert_eq!(paragraphs.len(), 2);
        }
    }

    #[test]
    fn test_code_block_preserves_content() {
        let node = parse("```\nline one\nline two\n```\n");
        if let Node::Document(children) = node {
            if let Node::CodeBlock { content, .. } = &children[0] {
                assert!(content.contains("line one"));
                assert!(content.contains("line two"));
                return;
            }
        }
        panic!("expected CodeBlock");
    }

    #[test]
    fn test_nested_bold_in_italic() {
        // *hello **world*** — italic containing bold
        let node = parse("*hello **world***");
        if let Node::Document(children) = node {
            assert!(matches!(children[0], Node::Paragraph(_)));
        }
    }

    #[test]
    fn test_block_quote_multiple_lines() {
        let node = parse("> line one\n> line two\n");
        if let Node::Document(children) = node {
            if let Node::BlockQuote(inner) = &children[0] {
                assert_eq!(inner.len(), 2);
                return;
            }
        }
        panic!("expected BlockQuote with two paragraphs");
    }

    #[test]
    fn test_list_with_inline_formatting() {
        let node = parse("- **bold item**\n");
        if let Node::Document(children) = node {
            if let Node::List(_, items) = &children[0] {
                assert!(matches!(items[0].content[0], Node::Bold(_)));
                return;
            }
        }
        panic!("expected List with bold item");
    }

    #[test]
    fn test_horizontal_rule_does_not_consume_following_content() {
        let node = parse("---\nsome text\n");
        if let Node::Document(children) = node {
            assert!(matches!(children[0], Node::HorizontalRule));
            assert!(matches!(children[1], Node::Paragraph(_)));
        }
    }
}
