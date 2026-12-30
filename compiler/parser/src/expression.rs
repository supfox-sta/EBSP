use super::{Kind as K, Parser, Result};
use ebsp_ast::{BinaryOperator as B, Expression, ExpressionKind as E, UnaryOperator as U};

impl Parser<'_> {
    pub(super) fn expression(&mut self, depth: usize) -> Result<Expression> {
        self.pratt(0, depth, false)
    }

    fn infix(&self) -> Option<(B, u8)> {
        Some(match self.kind()? {
            K::Keyword if self.keyword() == "или" => (B::Or, 1),
            K::Keyword if self.keyword() == "и" => (B::And, 2),
            K::Equal => (B::Equal, 4),
            K::NotEqual => (B::NotEqual, 4),
            K::Greater => (B::Greater, 4),
            K::Less => (B::Less, 4),
            K::GreaterEqual => (B::GreaterEqual, 4),
            K::LessEqual => (B::LessEqual, 4),
            K::Plus => (B::Plus, 5),
            K::Minus => (B::Minus, 5),
            K::Star => (B::Star, 6),
            K::Slash => (B::Slash, 6),
            K::Percent => (B::Percent, 6),
            _ => return None,
        })
    }

    pub(super) fn pratt(
        &mut self,
        min: u8,
        mut depth: usize,
        assignment: bool,
    ) -> Result<Expression> {
        self.check_depth(depth)?;
        let start = self.here().start;
        let mut left = self.prefix(depth + 1)?;
        let mut left_depth = expression_depth(&left);
        depth = depth.max(left_depth);
        self.check_depth(depth)?;
        loop {
            if assignment && self.kind() == Some(K::Equal) {
                break;
            }
            let kind = match self.kind() {
                Some(K::LeftParen) => {
                    self.check_depth(depth + 1)?;
                    self.pos += 1;
                    let arguments = self.arguments(depth + 1)?;
                    left_depth = left_depth
                        .max(arguments.iter().map(expression_depth).max().unwrap_or(0))
                        + 1;
                    E::Call {
                        callee: Box::new(left),
                        arguments,
                    }
                }
                Some(K::Dot) => {
                    self.check_depth(depth + 1)?;
                    self.pos += 1;
                    left_depth += 1;
                    E::Property {
                        object: Box::new(left),
                        property: self.name()?,
                    }
                }
                Some(K::LeftBracket) => {
                    self.check_depth(depth + 1)?;
                    self.pos += 1;
                    let index = Box::new(self.expression(depth + 1)?);
                    if !self.take(K::RightBracket) {
                        return Err(self.error(
                            "P0007",
                            "Ожидалась закрывающая квадратная скобка",
                            "Добавьте «]» после индекса.",
                        ));
                    }
                    left_depth = left_depth.max(expression_depth(&index)) + 1;
                    E::Index {
                        object: Box::new(left),
                        index,
                    }
                }
                _ => {
                    let Some((operator, bp)) = self.infix() else {
                        break;
                    };
                    if bp < min {
                        break;
                    }
                    self.pos += 1;
                    let right = Box::new(self.pratt(bp + 1, depth + 1, assignment)?);
                    left_depth = left_depth.max(expression_depth(&right)) + 1;
                    E::Binary {
                        left: Box::new(left),
                        operator,
                        right,
                    }
                }
            };
            depth += 1;
            depth = depth.max(left_depth);
            self.check_depth(depth)?;
            left = Expression {
                span: self.span(start),
                kind,
            };
        }
        Ok(left)
    }

    fn prefix(&mut self, depth: usize) -> Result<Expression> {
        let Some(token) = self.token() else {
            return Err(self.error("P0003", "Неожиданный конец файла", "Завершите выражение."));
        };
        let start = token.span.start;
        let text = token.text;
        let kind = token.kind;
        self.pos += 1;

        let kind = match kind {
            K::Keyword if text.to_lowercase() == "не" => E::Unary {
                operator: U::Not,
                operand: Box::new(self.pratt(3, depth, false)?),
            },
            K::Keyword if text.to_lowercase() == "новый" => {
                let type_name = self.name()?;
                let mut arguments = Vec::new();
                if self.take(K::LeftParen) {
                    if !self.take(K::RightParen) {
                        loop {
                            arguments.push(self.expression(depth + 1)?);
                            if self.take(K::RightParen) {
                                break;
                            }
                            if !self.take(K::Comma) {
                                return Err(self.error(
                                    "P0013",
                                    "Некорректный список аргументов",
                                    "Разделите выражения запятыми без пропусков.",
                                ));
                            }
                        }
                    }
                }
                E::New {
                    type_name,
                    arguments,
                }
            }
            K::Keyword if text.to_lowercase() == "ввести" || text.to_lowercase() == "ввод" =>
            {
                // Infix/prefix handling: these are built-in functions that take arguments in parentheses
                // We need to handle them as a prefix call
                let mut args = Vec::new();
                if self.take(K::LeftParen) {
                    if !self.take(K::RightParen) {
                        loop {
                            args.push(self.expression(depth + 1)?);
                            if self.take(K::RightParen) {
                                break;
                            }
                            if !self.take(K::Comma) {
                                return Err(self.error(
                                    "P0013",
                                    "Некорректный список аргументов",
                                    "Разделите выражения запятыми без пропусков.",
                                ));
                            }
                        }
                    }
                }
                // Return a call expression: we'll handle it in the evaluator
                // For now, create a generic Call with the keyword as callee name
                E::Call {
                    callee: Box::new(Expression {
                        span: start..start,
                        kind: E::Identifier {
                            name: ebsp_ast::Identifier {
                                name: text.into(),
                                span: start..self.span(start).end,
                            },
                        },
                    }),
                    arguments: args,
                }
            }
            K::Keyword
                if text.to_lowercase() == "длина"
                    || text.to_lowercase() == "стрдлина"
                    || text.to_lowercase() == "верхрегистр"
                    || text.to_lowercase() == "внизрегистр"
                    || text.to_lowercase() == "внижнийрегистр"
                    || text.to_lowercase() == "макс"
                    || text.to_lowercase() == "мин" =>
            {
                let mut args = Vec::new();
                if self.take(K::LeftParen) {
                    if !self.take(K::RightParen) {
                        loop {
                            args.push(self.expression(depth + 1)?);
                            if self.take(K::RightParen) {
                                break;
                            }
                            if !self.take(K::Comma) {
                                return Err(self.error(
                                    "P0013",
                                    "Некорректный список аргументов",
                                    "Разделите выражения запятыми без пропусков.",
                                ));
                            }
                        }
                    }
                }
                E::Call {
                    callee: Box::new(Expression {
                        span: start..start,
                        kind: E::Identifier {
                            name: ebsp_ast::Identifier {
                                name: text.into(),
                                span: start..self.span(start).end,
                            },
                        },
                    }),
                    arguments: args,
                }
            }
            K::Minus => E::Unary {
                operator: U::Minus,
                operand: Box::new(self.pratt(7, depth, false)?),
            },
            K::Plus => E::Unary {
                operator: U::Plus,
                operand: Box::new(self.pratt(7, depth, false)?),
            },
            K::LeftParen => {
                self.check_depth(depth)?;
                let expr = self.expression(depth)?;
                if !self.take(K::RightParen) {
                    return Err(self.error(
                        "P0001",
                        "Ожидалась закрывающая скобка",
                        "Добавьте «)» после выражения.",
                    ));
                }
                return Ok(expr);
            }
            K::Identifier => E::Identifier {
                name: ebsp_ast::Identifier {
                    name: text.into(),
                    span: start..self.span(start).end,
                },
            },
            K::Integer => E::IntegerLiteral {
                value: text.parse().map_err(|_| {
                    self.error("P0020", "Число слишком велико", "Уменьшите значение.")
                })?,
            },
            K::Float => E::FloatLiteral {
                value: text.parse().map_err(|_| {
                    self.error("P0020", "Число слишком велико", "Уменьшите значение.")
                })?,
            },
            K::String => E::StringLiteral {
                value: text
                    .strip_prefix('"')
                    .and_then(|s| s.strip_suffix('"'))
                    .unwrap_or(text)
                    .replace("\"\"", "\""),
            },
            K::Boolean => E::BooleanLiteral {
                value: text.to_lowercase() == "истина",
            },
            K::Undefined => E::UndefinedLiteral,
            _ => {
                return Err(self.error(
                    "P0002",
                    "Неожиданный токен",
                    "Ожидалось выражение или начало инструкции.",
                ));
            }
        };
        Ok(Expression {
            span: self.span(start),
            kind,
        })
    }

    fn arguments(&mut self, depth: usize) -> Result<Vec<Expression>> {
        let mut args = Vec::new();
        if self.take(K::RightParen) {
            return Ok(args);
        }
        loop {
            if matches!(self.kind(), Some(K::Comma | K::RightParen)) {
                return Err(self.error(
                    "P0013",
                    "Некорректный список аргументов",
                    "Разделите выражения запятыми без пропусков.",
                ));
            }
            args.push(self.expression(depth)?);
            if !self.take(K::Comma) {
                if matches!(
                    self.kind(),
                    Some(
                        K::Identifier
                            | K::Integer
                            | K::Float
                            | K::Boolean
                            | K::Undefined
                            | K::String
                    )
                ) {
                    return Err(self.error(
                        "P0013",
                        "Некорректный список аргументов",
                        "Разделите выражения запятыми без пропусков.",
                    ));
                }
                if !self.take(K::RightParen) {
                    return Err(self.error(
                        "P0001",
                        "Ожидалась закрывающая скобка",
                        "Добавьте «)» после выражения.",
                    ));
                }
                return Ok(args);
            }
        }
    }
}

fn expression_depth(expression: &Expression) -> usize {
    match &expression.kind {
        E::Unary { operand, .. } => expression_depth(operand) + 1,
        E::Binary { left, right, .. } => expression_depth(left).max(expression_depth(right)) + 1,
        E::Call { callee, arguments } => {
            arguments
                .iter()
                .map(expression_depth)
                .fold(expression_depth(callee), usize::max)
                + 1
        }
        E::Property { object, .. } => expression_depth(object) + 1,
        E::Index { object, index } => expression_depth(object).max(expression_depth(index)) + 1,
        E::New { arguments, .. } => arguments.iter().map(expression_depth).max().unwrap_or(0) + 1,
        _ => 1,
    }
}
