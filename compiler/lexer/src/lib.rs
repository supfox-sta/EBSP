//! EBSP lexer.
use ebsp_diagnostics::{Diagnostic, Span};

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Kind {
    Identifier,
    Keyword,
    Boolean,
    Undefined,
    Integer,
    Float,
    String,
    Comment,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Equal,
    Less,
    Greater,
    LessEqual,
    GreaterEqual,
    NotEqual,
    LeftParen,
    RightParen,
    LeftBracket,
    RightBracket,
    Comma,
    Dot,
    Semicolon,
    Colon,
}

#[derive(Debug)]
pub struct Token<'a> {
    pub kind: Kind,
    pub text: &'a str,
    pub span: Span,
}

#[derive(Default, Debug)]
pub struct Output<'a> {
    pub tokens: Vec<Token<'a>>,
    pub errors: Vec<Diagnostic>,
}

fn word(text: &str) -> Kind {
    match text.to_lowercase().as_str() {
        "истина" | "ложь" => Kind::Boolean,
        "неопределено" => Kind::Undefined,
        "перем"
        | "процедура"
        | "конецпроцедуры"
        | "функция"
        | "конецфункции"
        | "возврат"
        | "если"
        | "тогда"
        | "иначе"
        | "иначеесли"
        | "конецесли"
        | "для"
        | "по"
        | "каждого"
        | "из"
        | "пока"
        | "цикл"
        | "конеццикла"
        | "прервать"
        | "продолжить"
        | "новый"
        | "экспорт"
        | "импорт"
        | "и"
        | "или"
        | "не" => Kind::Keyword,
        "ввести"
        | "ввод"
        | "длина"
        | "стрдлина"
        | "верхрегистр"
        | "внизрегистр"
        | "макс"
        | "мин" => Kind::Keyword,
        _ => Kind::Identifier,
    }
}

pub fn lex(input: &str) -> Output<'_> {
    use Kind::*;
    let mut out = Output::default();
    let mut it = input.char_indices().peekable();
    while let Some((start, c)) = it.next() {
        if c.is_whitespace() || (start == 0 && c == '\u{feff}') {
            continue;
        }
        let kind = match c {
            '_' => Identifier,
            c if c.is_alphabetic() => Identifier,
            '0'..='9' => {
                while it.next_if(|(_, c)| c.is_ascii_digit()).is_some() {}
                let mut look = it.clone();
                if matches!(look.next(), Some((_, '.')))
                    && matches!(look.next(), Some((_, '0'..='9')))
                {
                    it.next();
                    while it.next_if(|(_, c)| c.is_ascii_digit()).is_some() {}
                    Float
                } else {
                    Integer
                }
            }
            '"' => {
                let mut closed = false;
                while let Some((_, ch)) = it.next_if(|(_, ch)| !matches!(ch, '\r' | '\n')) {
                    if ch == '"' && it.next_if(|(_, ch)| *ch == '"').is_none() {
                        closed = true;
                        break;
                    }
                }
                if !closed {
                    let end = it.peek().map_or(input.len(), |p| p.0);
                    out.errors.push(Diagnostic {
                        code: "E0002",
                        message: "Незакрытая строка",
                        span: start..end,
                        hint: "Добавьте закрывающую кавычку до конца строки.",
                    });
                    continue;
                }
                String
            }
            '/' if it.next_if(|(_, c)| *c == '/').is_some() => {
                while it.next_if(|(_, ch)| !matches!(ch, '\r' | '\n')).is_some() {}
                Comment
            }
            '<' if it.next_if(|(_, c)| *c == '=').is_some() => LessEqual,
            '<' if it.next_if(|(_, c)| *c == '>').is_some() => NotEqual,
            '>' if it.next_if(|(_, c)| *c == '=').is_some() => GreaterEqual,
            '+' => Plus,
            '-' => Minus,
            '*' => Star,
            '/' => Slash,
            '%' => Percent,
            '=' => Equal,
            '<' => Less,
            '>' => Greater,
            '(' => LeftParen,
            ')' => RightParen,
            '[' => LeftBracket,
            ']' => RightBracket,
            ',' => Comma,
            '.' => Dot,
            ';' => Semicolon,
            ':' => Colon,
            _ => {
                out.errors.push(Diagnostic {
                    code: "E0001",
                    message: "Неизвестный символ",
                    span: start..start + c.len_utf8(),
                    hint: "Удалите символ или замените его допустимым оператором.",
                });
                continue;
            }
        };
        if kind == Identifier {
            while it
                .next_if(|(_, c)| *c == '_' || c.is_alphanumeric())
                .is_some()
            {}
        }
        let end = it.peek().map_or(input.len(), |p| p.0);
        let text = &input[start..end];
        let kind = if kind == Identifier { word(text) } else { kind };
        out.tokens.push(Token {
            kind,
            text,
            span: start..end,
        });
    }
    out
}
