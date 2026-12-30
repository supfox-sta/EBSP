//! Typed EBSP syntax. All ranges refer to UTF-8 bytes in one source.
use ebsp_diagnostics::Span;

/// Root of a single-file compilation.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(tag = "kind")]
pub struct Program {
    pub module: Module,
    pub span: Span,
}

/// Source unit with declarations and executable statements in source order.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(tag = "kind")]
pub struct Module {
    pub body: Block,
    pub span: Span,
}

/// Statements between delimiters, excluding the delimiters.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Block {
    pub statements: Vec<Statement>,
    pub span: Span,
}

/// A named declaration or property, with its original spelling.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Identifier {
    pub name: String,
    pub span: Span,
}

/// One formal parameter.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Parameter {
    pub name: Identifier,
    pub span: Span,
}

/// A conditional continuation, including its body.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ElseIfBranch {
    pub condition: Expression,
    pub body: Block,
    pub span: Span,
}

/// Fallback branch.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ElseBranch {
    pub body: Block,
    pub span: Span,
}

/// Common location wrapper.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Node<T> {
    pub span: Span,
    #[serde(flatten)]
    pub kind: T,
}

/// One declaration or instruction.
pub type Statement = Node<StatementKind>;

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(tag = "kind")]
pub enum StatementKind {
    VariableDeclaration {
        name: Identifier,
    },
    ImportStatement {
        module_name: Identifier,
    },
    ProcedureDeclaration {
        name: Identifier,
        parameters: Vec<Parameter>,
        export: bool,
        body: Block,
    },
    FunctionDeclaration {
        name: Identifier,
        parameters: Vec<Parameter>,
        export: bool,
        body: Block,
    },
    Assignment {
        target: Expression,
        value: Expression,
    },
    ExpressionStatement {
        expression: Expression,
    },
    ReturnStatement {
        value: Option<Expression>,
    },
    IfStatement {
        condition: Expression,
        body: Block,
        else_if: Vec<ElseIfBranch>,
        otherwise: Option<ElseBranch>,
    },
    WhileStatement {
        condition: Expression,
        body: Block,
    },
    ForStatement {
        variable: Identifier,
        start: Expression,
        end: Expression,
        body: Block,
    },
    BreakStatement,
    ContinueStatement,
}

/// One expression.
pub type Expression = Node<ExpressionKind>;

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(tag = "kind")]
pub enum ExpressionKind {
    Identifier {
        #[serde(serialize_with = "serialize_identifier_name")]
        name: Identifier,
    },
    IntegerLiteral {
        value: i64,
    },
    FloatLiteral {
        value: f64,
    },
    StringLiteral {
        value: String,
    },
    BooleanLiteral {
        value: bool,
    },
    UndefinedLiteral,
    Unary {
        operator: UnaryOperator,
        operand: Box<Expression>,
    },
    Binary {
        left: Box<Expression>,
        operator: BinaryOperator,
        right: Box<Expression>,
    },
    Call {
        callee: Box<Expression>,
        arguments: Vec<Expression>,
    },
    Property {
        object: Box<Expression>,
        #[serde(rename = "member")]
        property: Identifier,
    },
    #[serde(rename = "IndexAccess")]
    Index {
        object: Box<Expression>,
        index: Box<Expression>,
    },
    New {
        type_name: Identifier,
        arguments: Vec<Expression>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum UnaryOperator {
    #[serde(rename = "+")]
    Plus,
    #[serde(rename = "-")]
    Minus,
    #[serde(rename = "Не")]
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum BinaryOperator {
    #[serde(rename = "+")]
    Plus,
    #[serde(rename = "-")]
    Minus,
    #[serde(rename = "*")]
    Star,
    #[serde(rename = "/")]
    Slash,
    #[serde(rename = "%")]
    Percent,
    #[serde(rename = "=")]
    Equal,
    #[serde(rename = "<>")]
    NotEqual,
    #[serde(rename = "<")]
    Less,
    #[serde(rename = "<=")]
    LessEqual,
    #[serde(rename = ">")]
    Greater,
    #[serde(rename = ">=")]
    GreaterEqual,
    #[serde(rename = "И")]
    And,
    #[serde(rename = "Или")]
    Or,
}

fn serialize_identifier_name<S>(identifier: &Identifier, serializer: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    serializer.serialize_str(&identifier.name)
}
