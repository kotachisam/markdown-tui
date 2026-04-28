use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier, Style},
    widgets::Widget,
};

use crate::ast::{ListKind, Node};
use crate::lexer::Lexer;
use crate::parser::Parser;

// A styled text segment
type Span = (String, Style);

// A rendered line is a list of spans
type Line = Vec<Span>;

/// Per-element styles — lets TUI-journal map its theme onto the widget.
#[derive(Debug, Clone)]
pub struct MarkdownStyles {
    pub heading: [Style; 6],
    pub bold: Style,
    pub italic: Style,
    pub bold_italic: Style,
    pub inline_code: Style,
    pub code_block: Style,
    pub block_quote: Style,
    pub rule: Style,
    pub text: Style,
}

impl Default for MarkdownStyles {
    fn default() -> Self {
        Self {
            heading: [
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
                Style::default()
                    .fg(Color::Green)
                    .add_modifier(Modifier::BOLD),
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
                Style::default()
                    .fg(Color::Magenta)
                    .add_modifier(Modifier::BOLD),
                Style::default()
                    .fg(Color::Blue)
                    .add_modifier(Modifier::BOLD),
                Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
            ],
            bold: Style::default().add_modifier(Modifier::BOLD),
            italic: Style::default().add_modifier(Modifier::ITALIC),
            bold_italic: Style::default().add_modifier(Modifier::BOLD | Modifier::ITALIC),
            inline_code: Style::default().fg(Color::Green),
            code_block: Style::default().fg(Color::Green),
            block_quote: Style::default()
                .fg(Color::DarkGray)
                .add_modifier(Modifier::ITALIC),
            rule: Style::default().fg(Color::DarkGray),
            text: Style::default(),
        }
    }
}

/// Markdown widget — parses and renders a markdown string via ratatui's Widget trait.
pub struct MarkdownWidget<'a> {
    content: &'a str,
    scroll: u16,
    styles: MarkdownStyles,
}

impl<'a> MarkdownWidget<'a> {
    pub fn new(content: &'a str) -> Self {
        Self {
            content,
            scroll: 0,
            styles: MarkdownStyles::default(),
        }
    }

    pub fn scroll(mut self, offset: u16) -> Self {
        self.scroll = offset;
        self
    }

    pub fn styles(mut self, styles: MarkdownStyles) -> Self {
        self.styles = styles;
        self
    }

    /// Returns the number of rendered lines this widget would produce when laid out at the given width, accounting for word wrap and block-level
    /// formatting (headings, paragraphs, lists, blockquotes, code blocks, horizontal rules, tables, and the trailing blank line each block produces).
    ///
    /// Useful for sizing scrollbars without performing a render. The width passed here should match the width used at render time for the count to be accurate,
    /// since wrapping decisions are width-dependent.
    pub fn line_count(&self, width: u16) -> usize {
        let mut lexer = Lexer::new(self.content.to_string());
        let tokens = lexer.tokenize();
        let mut parser = Parser::new(tokens);
        let ast = parser.parse();

        let collector = LineCollector::new(width, self.styles.clone());
        collector.collect(&ast).len()
    }
}

impl Widget for MarkdownWidget<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let mut lexer = Lexer::new(self.content.to_string());
        let tokens = lexer.tokenize();
        let mut parser = Parser::new(tokens);
        let ast = parser.parse();

        // Collect all rendered lines first, then write to buf respecting scroll.
        let collector = LineCollector::new(area.width, self.styles);
        let lines = collector.collect(&ast);

        let scroll = self.scroll as usize;
        let height = area.height as usize;

        for (i, line) in lines.iter().skip(scroll).take(height).enumerate() {
            let y = area.top() + i as u16;
            let mut x = area.left();
            for (text, style) in line {
                if x >= area.right() {
                    break;
                }
                let available = (area.right() - x) as usize;
                let truncated: String = text.chars().take(available).collect();
                buf.set_string(x, y, &truncated, *style);
                x += truncated.chars().count() as u16;
            }
        }
    }
}

/// Collects AST nodes into a flat list of styled lines.
/// Separated from writing so scroll logic stays simple.
struct LineCollector {
    width: u16,
    styles: MarkdownStyles,
}

impl LineCollector {
    fn new(width: u16, styles: MarkdownStyles) -> Self {
        Self { width, styles }
    }

    fn collect(self, root: &Node) -> Vec<Line> {
        let mut lines = Vec::new();
        self.render_node(root, &mut lines);
        lines
    }

    fn blank(&self, lines: &mut Vec<Line>) {
        lines.push(vec![]);
    }

    // ---- node rendering ----

    fn render_node(&self, node: &Node, lines: &mut Vec<Line>) {
        match node {
            Node::Document(children) => {
                for child in children {
                    self.render_node(child, lines);
                }
            }
            Node::Heading(level, children) => {
                let style = self.styles.heading[(*level as usize).saturating_sub(1)];
                let prefix = format!("{} ", "#".repeat(*level as usize));
                let mut spans = vec![(prefix, style)];
                spans.extend(self.inline_spans(children, style));
                for line in self.wrap(spans) {
                    lines.push(line);
                }
                self.blank(lines);
            }
            Node::Paragraph(children) => {
                let spans = self.inline_spans(children, self.styles.text);
                for line in self.wrap(spans) {
                    lines.push(line);
                }
                self.blank(lines);
            }
            Node::BlockQuote(children) => {
                for child in children {
                    if let Node::Paragraph(inlines) = child {
                        let mut spans = vec![("│ ".to_string(), self.styles.block_quote)];
                        spans.extend(self.inline_spans(inlines, self.styles.block_quote));
                        for line in self.wrap(spans) {
                            lines.push(line);
                        }
                    }
                }
                self.blank(lines);
            }
            Node::CodeBlock { content, .. } => {
                for text_line in content.lines() {
                    lines.push(vec![(text_line.to_string(), self.styles.code_block)]);
                }
                self.blank(lines);
            }
            Node::HorizontalRule => {
                let rule = "─".repeat(self.width as usize);
                lines.push(vec![(rule, self.styles.rule)]);
                self.blank(lines);
            }
            Node::List(kind, items) => {
                for (i, item) in items.iter().enumerate() {
                    let bullet = match kind {
                        ListKind::Unordered => "• ".to_string(),
                        ListKind::Ordered(start) => format!("{}. ", *start as usize + i),
                    };
                    let indent = " ".repeat(bullet.len());
                    let mut spans = vec![(bullet, self.styles.text)];
                    spans.extend(self.inline_spans(&item.content, self.styles.text));
                    let wrapped = self.wrap(spans);
                    for (j, line) in wrapped.into_iter().enumerate() {
                        if j == 0 {
                            lines.push(line);
                        } else {
                            // continuation lines get indent to align under bullet
                            let mut indented = vec![(indent.clone(), self.styles.text)];
                            indented.extend(line);
                            lines.push(indented);
                        }
                    }
                }
                self.blank(lines);
            }
            Node::Table(headers, rows) => {
                self.render_table(headers, rows, lines);
                self.blank(lines);
            }
            // inline nodes are only reached via inline_spans
            _ => {}
        }
    }

    // ---- inline span collection ----

    fn inline_spans(&self, nodes: &[Node], base_style: Style) -> Vec<Span> {
        let mut spans = Vec::new();
        for node in nodes {
            match node {
                Node::Text(s) => spans.push((s.clone(), base_style)),
                Node::Bold(children) => {
                    let style = base_style.patch(self.styles.bold);
                    spans.extend(self.inline_spans(children, style));
                }
                Node::Italic(children) => {
                    let style = base_style.patch(self.styles.italic);
                    spans.extend(self.inline_spans(children, style));
                }
                Node::BoldItalic(children) => {
                    let style = base_style.patch(self.styles.bold_italic);
                    spans.extend(self.inline_spans(children, style));
                }
                Node::InlineCode(s) => {
                    spans.push((s.clone(), self.styles.inline_code));
                }
                _ => {}
            }
        }
        spans
    }

    // ---- word wrap ----

    fn wrap(&self, spans: Vec<Span>) -> Vec<Line> {
        let width = self.width as usize;
        let mut lines: Vec<Line> = Vec::new();
        let mut current: Line = Vec::new();
        let mut current_len: usize = 0;

        for (text, style) in spans {
            // split on spaces, preserving the ability to re-join
            let mut words = text.split(' ').peekable();
            while let Some(word) = words.next() {
                let has_next = words.peek().is_some();
                // the text to actually push (with trailing space if not last in span)
                let chunk = if has_next {
                    format!("{} ", word)
                } else {
                    word.to_string()
                };
                let chunk_len = chunk.chars().count();

                if current_len + chunk_len > width && current_len > 0 {
                    lines.push(current);
                    current = Vec::new();
                    current_len = 0;
                }

                if !chunk.is_empty() {
                    current_len += chunk_len;
                    current.push((chunk, style));
                }
            }
        }

        if !current.is_empty() {
            lines.push(current);
        }
        if lines.is_empty() {
            lines.push(vec![]);
        }
        lines
    }

    // ---- table ----

    fn render_table(&self, headers: &[Node], rows: &[Vec<Node>], lines: &mut Vec<Line>) {
        let col_count = headers.len();

        // measure column widths from content
        let text_of = |n: &Node| match n {
            Node::Text(s) => s.clone(),
            _ => String::new(),
        };

        let mut col_widths: Vec<usize> = headers.iter().map(|h| text_of(h).len().max(1)).collect();

        for row in rows {
            for (i, cell) in row.iter().enumerate() {
                if i < col_widths.len() {
                    col_widths[i] = col_widths[i].max(text_of(cell).len());
                }
            }
        }

        let make_row = |cells: &[Node], style: Style| -> Line {
            let mut line = vec![("│".to_string(), style)];
            for (i, w) in col_widths.iter().enumerate().take(col_count) {
                let text = cells.get(i).map(text_of).unwrap_or_default();
                line.push((format!(" {:<w$} │", text, w = w), style));
            }
            line
        };

        let separator: String = std::iter::once("├".to_string())
            .chain(col_widths.iter().map(|w| format!("─{:─<w$}─┼", "", w = w)))
            .collect::<Vec<_>>()
            .join("");
        // trim trailing ┼
        let separator = separator.trim_end_matches('┼').to_string();

        lines.push(make_row(headers, self.styles.bold));
        lines.push(vec![(separator, self.styles.rule)]);
        for row in rows {
            lines.push(make_row(row, self.styles.text));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_content_has_zero_lines() {
        let widget = MarkdownWidget::new("");
        assert_eq!(widget.line_count(80), 0);
    }

    #[test]
    fn single_paragraph_fits_within_width() {
        // One wrapped content line + one trailing blank line per block.
        let widget = MarkdownWidget::new("Hello world");
        assert_eq!(widget.line_count(80), 2);
    }

    #[test]
    fn paragraph_wraps_when_width_is_smaller_than_content() {
        let widget = MarkdownWidget::new("the quick brown fox jumps over");
        assert!(widget.line_count(10) > widget.line_count(80));
    }

    #[test]
    fn single_heading_produces_two_lines() {
        // "# Title" wraps to one line at width 80 plus the trailing blank.
        let widget = MarkdownWidget::new("# Title");
        assert_eq!(widget.line_count(80), 2);
    }

    #[test]
    fn multiple_blocks_sum_correctly() {
        // Two paragraphs, each: 1 content + 1 blank = 4 lines total.
        let widget = MarkdownWidget::new("First.\n\nSecond.");
        assert_eq!(widget.line_count(80), 4);
    }

    #[test]
    fn code_block_grows_with_more_lines() {
        let three = MarkdownWidget::new("```\nline one\nline two\nline three\n```");
        let five =
            MarkdownWidget::new("```\nline one\nline two\nline three\nline four\nline five\n```");
        assert!(five.line_count(80) > three.line_count(80));
    }

    #[test]
    fn line_count_does_not_consume_widget() {
        let widget = MarkdownWidget::new("Hello world");
        let first = widget.line_count(80);
        let second = widget.line_count(80);
        assert_eq!(first, second);
    }

    #[test]
    fn line_count_is_independent_of_scroll() {
        let a = MarkdownWidget::new("Hello world").scroll(0);
        let b = MarkdownWidget::new("Hello world").scroll(100);
        assert_eq!(a.line_count(80), b.line_count(80));
    }

    #[test]
    fn line_count_is_independent_of_styles() {
        // Custom styles only affect rendering colors, never wrapping decisions.
        let custom = MarkdownStyles {
            text: Style::default().fg(Color::Red),
            ..MarkdownStyles::default()
        };
        let plain = MarkdownWidget::new("the quick brown fox").line_count(15);
        let styled = MarkdownWidget::new("the quick brown fox")
            .styles(custom)
            .line_count(15);
        assert_eq!(plain, styled);
    }

    #[test]
    fn line_count_matches_actual_render_height() {
        // Functional check: line_count must be at least as large as the
        // number of non-blank rows produced by an actual render at the same
        // width, so it can size a scrollbar without clipping content.
        let content =
            "# Title\n\nSome paragraph that might wrap when narrow.\n\n- item one\n- item two";
        let width: u16 = 30;
        let predicted = MarkdownWidget::new(content).line_count(width);

        let area = Rect::new(0, 0, width, 200);
        let mut buf = Buffer::empty(area);
        MarkdownWidget::new(content).render(area, &mut buf);

        let actual_non_blank_rows = (0..area.height)
            .filter(|y| (0..width).any(|x| buf[(x, *y)].symbol() != " "))
            .count();

        assert!(
            predicted >= actual_non_blank_rows,
            "line_count {predicted} must cover at least {actual_non_blank_rows} non-blank rendered rows",
        );
    }
}
