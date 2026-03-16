const NULL_CHAR: char = '\0';
const NEW_LINE_CHAR: char = '\n';
const POUND_SIGN: char = '#';
const SPACE: char = ' ';
const TAB: char = '\t';
const GREATER_THAN: char = '>';
const COLON: char = ':';
const BACK_TICK: char = '`';
const ASTERIX: char = '*';
const PIPE: char = '|';
const DASH: char = '-';
const MAX_EMPHASIS_CHARACTERS: u8 = 3;

#[derive(Clone, PartialEq, Debug)]
pub enum TokenType {
    Heading(u8),
    Text(String),
    Bold,
    Italic,
    BoldItalic,
    HorizontalRule,
    BlockQuote,
    ListBullet,
    ListOrdered(String),
    TablePipe,
    TableDelimiter,
    CodeFence,
    CodeFenceLang,
    InlineCode,
    NewLine,
    BlankLine,
    Eof,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Token {
    pub token_type: TokenType,
    line: usize,
    column: usize,
}

#[derive(Debug)]
enum LexerState {
    Default,
    InCodeBlock,
    InTable,
}

#[derive(Debug)]
pub struct Lexer {
    source: Vec<char>,
    state: LexerState,
    position: usize,
    line: usize,
    column: usize,
}

impl Lexer {
    pub fn new(source: String) -> Self {
        let chars = source.chars().collect();
        Self {
            source: chars,
            position: 0,
            line: 1,
            column: 1,
            state: LexerState::Default,
        }
    }

    pub fn tokenize(&mut self) -> Vec<Token> {
        let mut tokens: Vec<Token> = Vec::new();
        while !self.is_at_end() {
            self.handle_state(&mut tokens);
        }
        tokens.push(Token {
            token_type: TokenType::Eof,
            line: self.line,
            column: self.column,
        });
        tokens
    }

    // ---- helper methods

    fn peek(&self) -> char {
        if self.is_at_end() {
            NULL_CHAR
        } else {
            self.source[self.position]
        }
    }

    fn peek_next(&self) -> char {
        if self.position + 1 >= self.source.len() {
            NULL_CHAR
        } else {
            self.source[self.position + 1]
        }
    }

    fn advance(&mut self) -> char {
        let character = self.peek();
        self.position += 1;
        // track line and column.
        if character == NEW_LINE_CHAR {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }
        character
    }

    fn is_at_end(&self) -> bool {
        self.position >= self.source.len()
    }

    fn skip_white_space(&mut self) {
        while self.peek() == SPACE || self.peek() == TAB {
            self.advance();
        }
    }

    fn is_horizontal_rule(&self) -> bool {
        self.peek() == DASH
            && self.peek_next() == DASH
            && self.position + 2 < self.source.len()
            && self.source[self.position + 2] == DASH
    }

    fn is_code_block_delimiter(&self) -> bool {
        self.column == 1
            && self.peek() == BACK_TICK
            && self.peek_next() == BACK_TICK
            && self.position + 2 < self.source.len()
            && self.source[self.position + 2] == BACK_TICK
    }

    fn make_token(&self, token_type: TokenType) -> Token {
        Token {
            token_type,
            line: self.line,
            column: self.column,
        }
    }

    // ---- state management ----

    fn handle_state(&mut self, tokens: &mut Vec<Token>) {
        match self.state {
            LexerState::Default => self.handle_default(tokens),
            LexerState::InCodeBlock => self.handle_code_block(tokens),
            LexerState::InTable => self.handle_table(tokens),
        }
    }

    fn handle_default(&mut self, tokens: &mut Vec<Token>) {
        match self.peek() {
            NEW_LINE_CHAR => self.read_new_line(tokens),
            POUND_SIGN => self.read_heading(tokens),
            GREATER_THAN => self.read_block_quote(tokens),
            BACK_TICK => {
                if self.is_code_block_delimiter() {
                    self.read_code_fence(tokens);
                } else {
                    self.read_back_tick(tokens);
                }
            }
            ASTERIX => self.read_emphasis(tokens),
            PIPE => self.read_pipe(tokens),
            DASH => self.read_dash(tokens),
            NULL_CHAR => {}
            c if c.is_ascii_digit() => self.read_ordered_list(tokens),
            _ => self.read_text(tokens),
        }
    }

    fn handle_code_block(&mut self, tokens: &mut Vec<Token>) {
        let mut code = String::new();

        while !self.is_at_end() {
            if self.is_code_block_delimiter() {
                self.advance();
                self.advance();
                self.advance();
                while self.peek() != NEW_LINE_CHAR && !self.is_at_end() {
                    self.advance();
                }
                tokens.push(self.make_token(TokenType::Text(code)));
                tokens.push(self.make_token(TokenType::CodeFence));
                self.state = LexerState::Default;
                return;
            }
            code.push(self.advance());
        }

        if !code.is_empty() {
            tokens.push(Token {
                token_type: TokenType::Text(code),
                line: self.line,
                column: self.column,
            });
        }

        tokens.push(Token {
            token_type: TokenType::CodeFence,
            line: self.line,
            column: self.column,
        });

        self.state = LexerState::Default;
    }

    fn handle_table(&mut self, tokens: &mut Vec<Token>) {
        self.skip_white_space();
        match self.peek() {
            NULL_CHAR => self.state = LexerState::Default,
            NEW_LINE_CHAR => self.handle_newline_intable(tokens),
            PIPE => self.handle_pipe_in_table(tokens),
            DASH | COLON => self.read_table_delimiter(tokens),
            _ => self.read_table_cell(tokens),
        }
    }

    // ---- table helpers ----

    fn handle_newline_intable(&mut self, tokens: &mut Vec<Token>) {
        self.advance();
        if self.peek() == NEW_LINE_CHAR {
            self.advance();
            tokens.push(Token {
                token_type: TokenType::BlankLine,
                line: self.line,
                column: self.column,
            });
            self.state = LexerState::Default;
            return;
        }
        tokens.push(Token {
            token_type: TokenType::NewLine,
            line: self.line,
            column: self.column,
        });

        let saved_position = self.position;
        let saved_line = self.line;
        let saved_col = self.column;
        self.skip_white_space();

        if self.peek() != PIPE {
            self.position = saved_position;
            self.line = saved_line;
            self.column = saved_col;
            self.state = LexerState::Default;
        }
    }

    fn handle_pipe_in_table(&mut self, tokens: &mut Vec<Token>) {
        self.advance();
        tokens.push(self.make_token(TokenType::TablePipe));
        self.skip_white_space();
        if self.peek() == NEW_LINE_CHAR || self.is_at_end() {
            return;
        }
        if self.peek() == DASH || self.peek() == COLON {
            self.read_table_delimiter(tokens);
        } else {
            self.read_table_cell(tokens);
        }
    }

    // ---- read methods ----

    fn read_new_line(&mut self, tokens: &mut Vec<Token>) {
        if self.is_at_end() || self.peek() == NULL_CHAR {
            return;
        }
        self.advance();
        if self.peek() == NEW_LINE_CHAR {
            self.advance();
            tokens.push(self.make_token(TokenType::BlankLine));
            self.state = LexerState::Default;
            return;
        }
        tokens.push(self.make_token(TokenType::NewLine));
    }

    fn read_heading(&mut self, tokens: &mut Vec<Token>) {
        let mut level = 0;

        while self.peek() == POUND_SIGN {
            self.advance();
            level += 1;
        }

        if self.peek() != SPACE {
            tokens.push(self.make_token(TokenType::Text("#".repeat(level))));
            self.state = LexerState::Default;
            return;
        }

        match level {
            1 => tokens.push(self.make_token(TokenType::Heading(1))),
            2 => tokens.push(self.make_token(TokenType::Heading(2))),
            3 => tokens.push(self.make_token(TokenType::Heading(3))),
            4 => tokens.push(self.make_token(TokenType::Heading(4))),
            5 => tokens.push(self.make_token(TokenType::Heading(5))),
            6 => tokens.push(self.make_token(TokenType::Heading(6))),
            _ => tokens.push(self.make_token(TokenType::Text("#".repeat(level)))),
        }

        self.advance();
    }

    fn read_code_fence(&mut self, tokens: &mut Vec<Token>) {
        self.advance();
        self.advance();
        self.advance();
        let mut lang = String::new();
        while self.peek() != NEW_LINE_CHAR && !self.is_at_end() {
            lang.push(self.advance());
        }
        tokens.push(self.make_token(TokenType::CodeFence));
        if !lang.is_empty() {
            tokens.push(self.make_token(TokenType::CodeFenceLang));
            tokens.push(self.make_token(TokenType::Text(lang)));
        }
        self.state = LexerState::InCodeBlock;
    }

    fn read_block_quote(&mut self, tokens: &mut Vec<Token>) {
        tokens.push(self.make_token(TokenType::BlockQuote));
        self.advance();
        self.skip_white_space();
    }

    fn read_back_tick(&mut self, tokens: &mut Vec<Token>) {
        self.advance();
        let mut code = String::new();
        while !self.is_at_end() && self.peek() != BACK_TICK && self.peek() != NEW_LINE_CHAR {
            code.push(self.advance());
        }
        if self.is_at_end() || self.peek() == NEW_LINE_CHAR {
            // treat as plain text if closing back tick is not found.
            tokens.push(self.make_token(TokenType::Text(format!("{}", code))));
            return;
        }
        self.advance();
        tokens.push(self.make_token(TokenType::InlineCode));
        tokens.push(self.make_token(TokenType::Text(code)));
        tokens.push(self.make_token(TokenType::InlineCode));
    }

    fn count_asterix(&mut self) -> u8 {
        let mut count = 0;
        while self.peek() == ASTERIX && count < MAX_EMPHASIS_CHARACTERS {
            self.advance();
            count += 1;
        }
        count
    }

    fn read_emphasis(&mut self, tokens: &mut Vec<Token>) {
        let opening_count = self.count_asterix();
        let opening_type = match opening_count {
            1 => TokenType::Italic,
            2 => TokenType::Bold,
            3 => TokenType::BoldItalic,
            _ => {
                tokens.push(self.make_token(TokenType::Text("*".repeat(opening_count.into()))));
                return;
            }
        };

        let mut content = String::new();
        while self.peek() != ASTERIX && self.peek() != NEW_LINE_CHAR && !self.is_at_end() {
            content.push(self.advance());
        }

        let closing_count = self.count_asterix();
        if closing_count != opening_count || content.is_empty() {
            tokens.push(self.make_token(TokenType::Text(format!(
                "{}{}{}",
                "*".repeat(opening_count.into()),
                content,
                "*".repeat(closing_count.into())
            ))));
            return;
        }

        tokens.push(self.make_token(opening_type.clone()));
        tokens.push(self.make_token(TokenType::Text(content)));
        tokens.push(self.make_token(opening_type));
    }

    fn read_pipe(&mut self, tokens: &mut Vec<Token>) {
        self.advance();
        tokens.push(self.make_token(TokenType::TablePipe));
        self.state = LexerState::InTable;
    }

    fn read_dash(&mut self, tokens: &mut Vec<Token>) {
        if self.is_horizontal_rule() {
            loop {
                self.advance();
                if self.peek() == NEW_LINE_CHAR || self.is_at_end() {
                    break;
                }
            }
            tokens.push(self.make_token(TokenType::HorizontalRule));
            tokens.push(self.make_token(TokenType::NewLine));
            return;
        }

        if self.peek() == DASH && self.peek_next() == SPACE {
            self.advance();
            self.advance();
            tokens.push(self.make_token(TokenType::ListBullet));
            return;
        }
        self.read_text(tokens);
    }

    fn read_ordered_list(&mut self, tokens: &mut Vec<Token>) {
        let saved_position = self.position;
        let saved_line = self.line;
        let saved_col = self.column;
        let mut number = String::new();
        while self.peek().is_ascii_digit() {
            number.push(self.advance());
        }
        if self.peek() != '.' || self.peek_next() != SPACE {
            // go back and read it as text instead
            // of an ordered list.
            self.position = saved_position;
            self.line = saved_line;
            self.column = saved_col;
            self.read_text(tokens);
            return;
        }
        self.advance();
        self.advance();
        tokens.push(self.make_token(TokenType::ListOrdered(number)));
    }

    fn read_text(&mut self, tokens: &mut Vec<Token>) {
        let mut text = String::new();
        while !self.is_at_end() {
            let c = self.peek();
            match c {
                NEW_LINE_CHAR | NULL_CHAR | ASTERIX | BACK_TICK | PIPE => break,
                _ => text.push(self.advance()),
            }
        }
        if !text.is_empty() {
            tokens.push(self.make_token(TokenType::Text(text)));
        }
    }

    fn read_table_cell(&mut self, tokens: &mut Vec<Token>) {
        let mut cell = String::new();
        while !self.is_at_end() && self.peek() != PIPE && self.peek() != NEW_LINE_CHAR {
            cell.push(self.advance());
        }
        let cell = cell.trim_end().to_string();
        if !cell.is_empty() {
            tokens.push(self.make_token(TokenType::Text(cell)));
        }
    }

    fn read_table_delimiter(&mut self, tokens: &mut Vec<Token>) {
        let mut delimiter = String::new();
        while !self.is_at_end() && self.peek() != PIPE && self.peek() != NEW_LINE_CHAR {
            delimiter.push(self.advance());
        }
        let delimiter = delimiter.trim().to_string();
        tokens.push(self.make_token(TokenType::TableDelimiter));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    //  ---- helper tests ----

    #[test]
    fn test_is_at_end() {
        let lexer = Lexer::new("".to_string());
        assert!(lexer.is_at_end());
    }

    #[test]
    fn test_peek_returns_null_if_at_end() {
        let lexer = Lexer::new("".to_string());
        assert!(lexer.is_at_end());
        assert_eq!(lexer.peek(), NULL_CHAR);
    }

    #[test]
    fn test_advance_increments_position() {
        let mut lexer = Lexer::new("test".to_string());
        assert_eq!(lexer.position, 0);
        lexer.advance();
        assert_eq!(lexer.position, 1);
    }

    #[test]
    fn test_skip_white_space() {
        let mut lexer = Lexer::new("   T".to_string());
        lexer.skip_white_space();
        assert_eq!(lexer.position, 3);
        assert_eq!(lexer.source[lexer.position], 'T');
    }

    // --- read new line tests ---

    #[test]
    fn test_reads_new_line() {
        let mut lexer = Lexer::new("\n".to_string());
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0].token_type, TokenType::NewLine);
    }

    #[test]
    fn test_two_new_lines_create_blank_line() {
        let mut lexer = Lexer::new("\n\n".to_string());
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0].token_type, TokenType::BlankLine);
    }

    //  ---- heading tests ----

    #[test]
    fn test_heading_level_one() {
        let mut lexer = Lexer::new("# test".to_string());
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0].token_type, TokenType::Heading(1));
    }

    #[test]
    fn test_heading_level_two() {
        let mut lexer = Lexer::new("## test".to_string());
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0].token_type, TokenType::Heading(2));
    }

    #[test]
    fn test_heading_level_three() {
        let mut lexer = Lexer::new("### test".to_string());
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0].token_type, TokenType::Heading(3));
    }

    #[test]
    fn test_heading_level_four() {
        let mut lexer = Lexer::new("#### test".to_string());
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0].token_type, TokenType::Heading(4));
    }

    #[test]
    fn test_heading_level_five() {
        let mut lexer = Lexer::new("##### test".to_string());
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0].token_type, TokenType::Heading(5));
    }

    #[test]
    fn test_heading_level_six() {
        let mut lexer = Lexer::new("###### test".to_string());
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0].token_type, TokenType::Heading(6));
    }

    #[test]
    fn test_more_than_6_poundsigns_doesnt_create_heading_token() {
        let mut lexer = Lexer::new("####### test".to_string());
        let tokens = lexer.tokenize();
        assert_ne!(tokens[0].token_type, TokenType::Heading(1));
        assert_ne!(tokens[0].token_type, TokenType::Heading(2));
        assert_ne!(tokens[0].token_type, TokenType::Heading(3));
        assert_ne!(tokens[0].token_type, TokenType::Heading(4));
        assert_ne!(tokens[0].token_type, TokenType::Heading(5));
        assert_ne!(tokens[0].token_type, TokenType::Heading(6));
    }

    #[test]
    fn test_no_space_after_pound_sign_is_text() {
        let mut lexer = Lexer::new("#test".to_string());
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0].token_type, TokenType::Text("#".to_string()));
        assert_eq!(tokens[1].token_type, TokenType::Text("test".to_string()));
    }

    // ---- block quote tests ----

    #[test]
    fn test_block_quote() {
        let mut lexer = Lexer::new("> quote".to_string());
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0].token_type, TokenType::BlockQuote);
        assert_eq!(tokens[1].token_type, TokenType::Text("quote".to_string()));
    }

    #[test]
    fn test_block_quote_with_extra_whitespace() {
        let mut lexer = Lexer::new(">   quote".to_string());
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0].token_type, TokenType::BlockQuote);
        assert_eq!(tokens[1].token_type, TokenType::Text("quote".to_string()));
    }

    // ---- emphasis tests ----

    #[test]
    fn test_italic() {
        let mut lexer = Lexer::new("*hello*".to_string());
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0].token_type, TokenType::Italic);
        assert_eq!(tokens[1].token_type, TokenType::Text("hello".to_string()));
        assert_eq!(tokens[2].token_type, TokenType::Italic);
    }

    #[test]
    fn test_bold() {
        let mut lexer = Lexer::new("**hello**".to_string());
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0].token_type, TokenType::Bold);
        assert_eq!(tokens[1].token_type, TokenType::Text("hello".to_string()));
        assert_eq!(tokens[2].token_type, TokenType::Bold);
    }

    #[test]
    fn test_bold_italic() {
        let mut lexer = Lexer::new("***hello***".to_string());
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0].token_type, TokenType::BoldItalic);
        assert_eq!(tokens[1].token_type, TokenType::Text("hello".to_string()));
        assert_eq!(tokens[2].token_type, TokenType::BoldItalic);
    }

    #[test]
    fn test_mismatched_emphasis_is_text() {
        // opening * closing **
        let mut lexer = Lexer::new("*hello**".to_string());
        let tokens = lexer.tokenize();
        assert_eq!(
            tokens[0].token_type,
            TokenType::Text("*hello**".to_string())
        );
    }

    #[test]
    fn test_empty_emphasis_is_text() {
        let mut lexer = Lexer::new("**".to_string());
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0].token_type, TokenType::Text("**".to_string()));
    }

    #[test]
    fn test_emphasis_broken_by_newline_is_text() {
        let mut lexer = Lexer::new("*hello\n*".to_string());
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0].token_type, TokenType::Text("*hello".to_string()));
    }

    // ---- horizontal rule tests ----

    #[test]
    fn test_horizontal_rule() {
        let mut lexer = Lexer::new("---".to_string());
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0].token_type, TokenType::HorizontalRule);
    }

    #[test]
    fn test_horizontal_rule_with_trailing_content() {
        let mut lexer = Lexer::new("--- \n".to_string());
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0].token_type, TokenType::HorizontalRule);
    }

    #[test]
    fn test_double_dash_is_not_horizontal_rule() {
        let mut lexer = Lexer::new("-- text".to_string());
        let tokens = lexer.tokenize();
        assert_ne!(tokens[0].token_type, TokenType::HorizontalRule);
    }

    // ---- inline code tests ----

    #[test]
    fn test_inline_code() {
        let mut lexer = Lexer::new("`code`".to_string());
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0].token_type, TokenType::InlineCode);
        assert_eq!(tokens[1].token_type, TokenType::Text("code".to_string()));
        assert_eq!(tokens[2].token_type, TokenType::InlineCode);
    }

    #[test]
    fn test_unclosed_inline_code_is_text() {
        let mut lexer = Lexer::new("`code".to_string());
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0].token_type, TokenType::Text("code".to_string()));
    }

    #[test]
    fn test_inline_code_broken_by_newline_is_text() {
        let mut lexer = Lexer::new("`code\n`".to_string());
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0].token_type, TokenType::Text("code".to_string()));
    }

    // ---- code fence tests ----

    #[test]
    fn test_code_fence_open_and_close() {
        let mut lexer = Lexer::new("```\nsome code\n```\n".to_string());
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0].token_type, TokenType::CodeFence);
        assert_eq!(
            tokens[1].token_type,
            TokenType::Text("\nsome code\n".to_string())
        );
        assert_eq!(tokens[2].token_type, TokenType::CodeFence);
    }

    #[test]
    fn test_code_fence_with_language() {
        let mut lexer = Lexer::new("```rust\nlet x = 1;\n```\n".to_string());
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0].token_type, TokenType::CodeFence);
        assert_eq!(tokens[1].token_type, TokenType::CodeFenceLang);
    }

    // ---- list tests ----

    #[test]
    fn test_bullet_list_item() {
        let mut lexer = Lexer::new("- item".to_string());
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0].token_type, TokenType::ListBullet);
        assert_eq!(tokens[1].token_type, TokenType::Text("item".to_string()));
    }

    #[test]
    fn test_dash_without_space_is_not_bullet() {
        let mut lexer = Lexer::new("-item".to_string());
        let tokens = lexer.tokenize();
        assert_ne!(tokens[0].token_type, TokenType::ListBullet);
    }

    #[test]
    fn test_ordered_list_item() {
        let mut lexer = Lexer::new("1. item".to_string());
        let tokens = lexer.tokenize();
        assert_eq!(
            tokens[0].token_type,
            TokenType::ListOrdered("1".to_string())
        );
        assert_eq!(tokens[1].token_type, TokenType::Text("item".to_string()));
    }

    #[test]
    fn test_ordered_list_multi_digit() {
        let mut lexer = Lexer::new("42. item".to_string());
        let tokens = lexer.tokenize();
        assert_eq!(
            tokens[0].token_type,
            TokenType::ListOrdered("42".to_string())
        );
    }

    #[test]
    fn test_number_without_period_is_not_ordered_list() {
        let mut lexer = Lexer::new("1 item".to_string());
        let tokens = lexer.tokenize();
        assert_ne!(
            tokens[0].token_type,
            TokenType::ListOrdered("1".to_string())
        );
    }

    // ---- table tests ----

    #[test]
    fn test_table_pipe_enters_table_state() {
        let mut lexer = Lexer::new("| cell |".to_string());
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0].token_type, TokenType::TablePipe);
    }

    #[test]
    fn test_table_row() {
        let mut lexer = Lexer::new("| a | b |\n".to_string());
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0].token_type, TokenType::TablePipe);
        assert_eq!(tokens[1].token_type, TokenType::Text("a".to_string()));
        assert_eq!(tokens[2].token_type, TokenType::TablePipe);
        assert_eq!(tokens[3].token_type, TokenType::Text("b".to_string()));
        assert_eq!(tokens[4].token_type, TokenType::TablePipe);
    }

    #[test]
    fn test_table_delimiter_row() {
        let mut lexer = Lexer::new("| --- | --- |\n".to_string());
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0].token_type, TokenType::TablePipe);
        assert_eq!(tokens[1].token_type, TokenType::TableDelimiter);
        assert_eq!(tokens[2].token_type, TokenType::TablePipe);
        assert_eq!(tokens[3].token_type, TokenType::TableDelimiter);
    }

    #[test]
    fn test_table_exits_on_blank_line() {
        let mut lexer = Lexer::new("| a |\n\n".to_string());
        let tokens = lexer.tokenize();
        let has_blank_line = tokens.iter().any(|t| t.token_type == TokenType::BlankLine);
        assert!(has_blank_line);
    }

    // ---- text tests ----

    #[test]
    fn test_plain_text() {
        let mut lexer = Lexer::new("hello world".to_string());
        let tokens = lexer.tokenize();
        assert_eq!(
            tokens[0].token_type,
            TokenType::Text("hello world".to_string())
        );
    }

    // ---- eof tests ----

    #[test]
    fn test_eof_token_is_always_last() {
        let mut lexer = Lexer::new("hello".to_string());
        let tokens = lexer.tokenize();
        assert_eq!(tokens.last().unwrap().token_type, TokenType::Eof);
    }

    #[test]
    fn test_empty_input_produces_only_eof() {
        let mut lexer = Lexer::new("".to_string());
        let tokens = lexer.tokenize();
        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0].token_type, TokenType::Eof);
    }
}
