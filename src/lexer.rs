use std::iter;
use std::iter::Peekable;
use std::rc::Rc;
use std::vec;

#[derive(Debug, Clone, Eq, PartialEq, strum_macros::AsRefStr)]
pub enum TokenType {
    #[strum(serialize = "??")]
    UNKNOWN,
    IDENTIFIER(String),
    NUMBER(u64),
    #[strum(serialize = "(")]
    LPAREN,
    #[strum(serialize = ")")]
    RPAREN,
    #[strum(serialize = "[")]
    LBRACKET,
    #[strum(serialize = "]")]
    RBRACKET,
    #[strum(serialize = "{")]
    LBRACE,
    #[strum(serialize = "}")]
    RBRACE,
    #[strum(serialize = ";")]
    SEMICOLON,
    #[strum(serialize = ":")]
    COLON,
    // operators
    #[strum(serialize = "+")]
    PLUS,
    #[strum(serialize = "-")]
    DASH,
    #[strum(serialize = "*")]
    ASTERISK,
    #[strum(serialize = "/")]
    SLASH,
    #[strum(serialize = "=")]
    ASSIGN,
    #[strum(serialize = "!")]
    BANG,
    #[strum(serialize = "~")]
    TILDE,
    #[strum(serialize = "<")]
    LT,
    #[strum(serialize = ">")]
    GT,
    #[strum(serialize = "<=")]
    LEQ,
    #[strum(serialize = ">=")]
    GEQ,
    #[strum(serialize = "==")]
    EQ,
    #[strum(serialize = "!=")]
    NEQ,
    #[strum(serialize = "?")]
    QUESTION,
    #[strum(serialize = "&")]
    AMPERSAND,
    // Keywords
    #[strum(serialize = "fn")]
    FN,
    #[strum(serialize = "return")]
    RETURN,
    #[strum(serialize = "var")]
    VAR,
    #[strum(serialize = "for")]
    FOR,
    #[strum(serialize = "if")]
    IF,
    #[strum(serialize = "else")]
    ELSE,
    #[strum(serialize = "true")]
    TRUE,
    #[strum(serialize = "false")]
    FALSE,
    #[strum(serialize = "break")]
    BREAK,
    #[strum(serialize = "continue")]
    CONTINUE,
    EOF,
}

impl std::fmt::Display for TokenType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UNKNOWN => write!(f, "(UNKNOWN, )"),
            Self::NUMBER(num) => write!(f, "(NUMBER, {})", num),
            Self::IDENTIFIER(ident) => write!(f, "(IDENTIFIER, {})", ident),
            Self::LPAREN => write!(f, "(LPAREN, ()"),
            Self::RPAREN => write!(f, "(RPAREN, ))"),
            Self::LBRACKET => write!(f, "(LBRACKET, [)"),
            Self::RBRACKET => write!(f, "(RBRACKET, ])"),
            Self::RBRACE => write!(f, "(RBRACE, }})"),
            Self::LBRACE => write!(f, "(LBRACE, {{)"),
            Self::SEMICOLON => write!(f, "(SEMICOLON, ;)"),
            Self::COLON => write!(f, "(COLON, :)"),
            Self::PLUS => write!(f, "(PLUS, +)"),
            Self::DASH => write!(f, "(DASH, -)"),
            Self::ASTERISK => write!(f, "(ASTERISK, *)"),
            Self::SLASH => write!(f, "(SLASH, /)"),
            Self::ASSIGN => write!(f, "(ASSIGN, =)"),
            Self::BANG => write!(f, "(BANG, !)"),
            Self::TILDE => write!(f, "(TILDE, ~)"),
            Self::LT => write!(f, "(LT, <)"),
            Self::GT => write!(f, "(GT, >)"),
            Self::LEQ => write!(f, "(LEQ, <=)"),
            Self::GEQ => write!(f, "(GEQ, >=)"),
            Self::EQ => write!(f, "(EQ, ==)"),
            Self::NEQ => write!(f, "(NEQ, !=)"),
            Self::QUESTION => write!(f, "(QUESTION, ?)"),
            Self::AMPERSAND => write!(f, "(AMPERSAND, &)"),
            Self::FN => write!(f, "(FN, fn)"),
            Self::IF => write!(f, "(IF, if)"),
            Self::RETURN => write!(f, "(RETURN, return)"),
            Self::VAR => write!(f, "(VAR, var)"),
            Self::FOR => write!(f, "(FOR, for)"),
            Self::ELSE => write!(f, "(ELSE, else)"),
            Self::TRUE => write!(f, "(TRUE, true)"),
            Self::FALSE => write!(f, "(FALSE, false)"),
            Self::BREAK => write!(f, "(BREAK, break)"),
            Self::CONTINUE => write!(f, "(CONTINUE, continue)"),
            Self::EOF => write!(f, "(EOF, )"),
        }
    }
}

// This struct tracks where in the source code 
// a token/ast node is for debugging purposes.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct Span {
    pub start_line: u64,
    pub end_line: u64,
    pub start_col: u64,
    pub end_col: u64,
}

impl Span {
    pub fn to(self, end: Span) -> Span {
        Span { end_line: end.end_line, end_col: end.end_col, ..self }
    }
}

impl TokenType {
    pub fn literal(&self) -> &str {
        self.as_ref()
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Token {
    pub token_type: TokenType,
    pub span: Span,
    pub file_path: Rc<String>,
}

impl std::fmt::Display for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "<{}, {}, {}>",
            self.token_type, self.span.start_line, self.span.start_col
        )
    }
}

pub struct Lexer {
    tokens: Vec<Token>,
    // The line of the input file
    line: u64,
    // The horizontal position from the start of the line
    col: u64,
    file_path: Rc<String>,
}

impl Lexer {
    pub fn new(file_path: &str) -> Self {
        Self {
            tokens: Vec::new(),
            line: 1,
            col: 1,
            file_path: Rc::new(file_path.to_string()),
        }
    }

    fn new_token(&self, token_type: TokenType, lexeme_length: u64) -> Token {
        Token {
            token_type,
            span: Span {
                start_line: self.line,
                end_line: self.line,
                start_col: self.col - lexeme_length,
                end_col: self.col,
            },
            file_path: Rc::clone(&self.file_path),
        }
    }

    fn is_punctuator(&self, c: char) -> bool {
        match c {
            '(' => true,
            ')' => true,
            '[' => true,
            ']' => true,
            '{' => true,
            '}' => true,
            '+' => true,
            '-' => true,
            '/' => true,
            '*' => true,
            '=' => true,
            '<' => true,
            '>' => true,
            '?' => true,
            '&' => true,
            '!' => true,
            '~' => true,
            ':' => true,
            ';' => true,
            _ => false,
        }
    }

    fn is_digit(&self, c: char) -> bool {
        '0' <= c && c <= '9'
    }

    fn is_alpha(&self, c: char) -> bool {
        ('a' <= c && c <= 'z') || ('A' <= c && c <= 'Z')
    }

    fn is_alphanumeric(&self, c: char) -> bool {
        self.is_digit(c) || self.is_alpha(c) || c == '_'
    }

    fn punctuator_eq<I: Iterator<Item = char>>(&self, c: char, chars: &mut Peekable<I>) -> Token {
        let peeked: char = match chars.peek() {
            Some(x) => x.clone(),
            None => '\0',
        };

        if peeked == '=' {
            let peeked = chars.next().unwrap();
            let lexeme: String = format!("{c}{peeked}");
            return self.token_from(lexeme.as_str());
        } else {
            let lexeme: String = c.to_string();
            return self.token_from(lexeme.as_str());
        }
    }

    fn token_from(&self, lexeme: &str) -> Token {
        match lexeme {
            "<=" => self.new_token(TokenType::LEQ, 2),
            ">=" => self.new_token(TokenType::GEQ, 2),
            "!=" => self.new_token(TokenType::NEQ, 2),
            "==" => self.new_token(TokenType::EQ, 2),
            "<" => self.new_token(TokenType::LT, 1),
            ">" => self.new_token(TokenType::GT, 1),
            "!" => self.new_token(TokenType::BANG, 1),
            "~" => self.new_token(TokenType::TILDE, 1),
            ":" => self.new_token(TokenType::COLON, 1),
            "+" => self.new_token(TokenType::PLUS, 1),
            "-" => self.new_token(TokenType::DASH, 1),
            "/" => self.new_token(TokenType::SLASH, 1),
            "*" => self.new_token(TokenType::ASTERISK, 1),
            "{" => self.new_token(TokenType::LBRACE, 1),
            "}" => self.new_token(TokenType::RBRACE, 1),
            ")" => self.new_token(TokenType::RPAREN, 1),
            "(" => self.new_token(TokenType::LPAREN, 1),
            "[" => self.new_token(TokenType::LBRACKET, 1),
            "]" => self.new_token(TokenType::RBRACKET, 1),
            "?" => self.new_token(TokenType::QUESTION, 1),
            "&" => self.new_token(TokenType::AMPERSAND, 1),
            ";" => self.new_token(TokenType::SEMICOLON, 1),
            "=" => self.new_token(TokenType::ASSIGN, 1),
            _ => self.new_token(TokenType::UNKNOWN, 0),
        }
    }

    fn handle_punctuator<I: Iterator<Item = char>>(
        &self,
        c: char,
        chars: &mut Peekable<I>,
    ) -> Token {
        match c {
            '>' | '<' | '!' | '=' => self.punctuator_eq(c, chars),
            _ => {
                let lexeme: String = c.to_string();
                self.token_from(lexeme.as_str())
            }
        }
    }

    fn handle_number<I: Iterator<Item = char>>(
        &mut self,
        c: char,
        chars: &mut Peekable<I>,
    ) -> Token {
        let mut number: String = String::from(c);
        self.col += 1;
        while self.is_digit(self.peek(chars)) {
            let n = chars.next().unwrap();
            if !self.is_digit(n) {
                break;
            }
            number.push(n);
            self.col += 1;
        }
        self.new_token(
            TokenType::NUMBER(number.parse::<u64>().unwrap()),
            number.len() as u64,
        )
    }

    fn handle_keyword(&self, word: &str) -> Option<Token> {
        match word {
            "if" => Some(self.new_token(TokenType::IF, 2)),
            "return" => Some(self.new_token(TokenType::RETURN, 6)),
            "fn" => Some(self.new_token(TokenType::FN, 2)),
            "var" => Some(self.new_token(TokenType::VAR, 3)),
            "for" => Some(self.new_token(TokenType::FOR, 3)),
            "else" => Some(self.new_token(TokenType::ELSE, 4)),
            "true" => Some(self.new_token(TokenType::TRUE, 4)),
            "false" => Some(self.new_token(TokenType::FALSE, 5)),
            "break" => Some(self.new_token(TokenType::BREAK, 5)),
            "continue" => Some(self.new_token(TokenType::CONTINUE, 8)),
            _ => None,
        }
    }

    fn peek<I: Iterator<Item = char>>(&self, chars: &mut Peekable<I>) -> char {
        match chars.peek() {
            Some(x) => *x,
            None => '\0',
        }
    }

    pub fn lex(&mut self, input: &str) -> Vec<Token> {
        let mut tokens = Vec::new();

        let mut chars = input.chars().peekable();
        while let Some(c) = chars.next() {
            if self.is_punctuator(c) {
                self.col += 1;
                tokens.push(self.handle_punctuator(c, &mut chars));
                continue;
            }

            if self.is_digit(c) {
                tokens.push(self.handle_number(c, &mut chars));
                continue;
            }

            if self.is_alpha(c) {
                let mut word = String::from(c);
                self.col += 1;
                while self.is_alphanumeric(self.peek(&mut chars)) {
                    let c = chars.next().unwrap();
                    word.push(c);
                    self.col += 1;
                }
                let word_len = word.len();
                tokens.push(match self.handle_keyword(word.as_str()) {
                    Some(tok) => tok,
                    None => self.new_token(TokenType::IDENTIFIER(word), word_len as u64),
                });
                continue;
            }
            // catch whitespace
            self.col += 1;
            if c == '\n' {
                self.line += 1;
                self.col = 1;
            }
        }

        tokens.push(self.new_token(TokenType::EOF, 0));
        tokens
    }
}
