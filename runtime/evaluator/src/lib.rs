//! EBSP AST evaluator with control flow, scopes, and collections.
use ebsp_ast::{
    BinaryOperator, Expression, ExpressionKind, Program, Statement, StatementKind, UnaryOperator,
};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Undefined,
    Boolean(bool),
    Integer(i64),
    Float(f64),
    String(String),
    Array(Vec<Value>),
    Structure(HashMap<String, Value>),
    Module(String),
    Function {
        name: String,
        parameters: Vec<String>,
        body: ebsp_ast::Block,
    },
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Undefined => write!(f, "Неопределено"),
            Value::Boolean(b) => write!(f, "{}", if *b { "Истина" } else { "Ложь" }),
            Value::Integer(i) => write!(f, "{}", i),
            Value::Float(fl) => write!(f, "{}", fl),
            Value::String(s) => write!(f, "{}", s),
            Value::Array(arr) => {
                write!(f, "[")?;
                for (i, v) in arr.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{}", v)?;
                }
                write!(f, "]")
            }
            Value::Structure(map) => {
                write!(f, "Структура{{")?;
                let mut first = true;
                for (k, v) in map {
                    if !first {
                        write!(f, ", ")?;
                    }
                    first = false;
                    write!(f, "{}: {}", k, v)?;
                }
                write!(f, "}}")
            }
            Value::Module(name) => write!(f, "<Модуль {}>", name),
            Value::Function { name, .. } => write!(f, "<Функция {}>", name),
        }
    }
}

#[derive(Debug, Clone)]
pub enum ControlFlow {
    Return(Value),
    Break,
    Continue,
}

#[derive(Debug)]
pub enum RuntimeError {
    UnknownVariable(String),
    TypeError(String),
    DivisionByZero,
    UnknownModule(String),
    UnknownProperty(String),
    UnknownFunction(String),
    IndexOutOfBounds,
}

impl std::fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownVariable(name) => write!(f, "Неизвестная переменная «{name}»"),
            Self::TypeError(message) => write!(f, "Ошибка типа: {message}"),
            Self::DivisionByZero => write!(f, "Деление на ноль"),
            Self::UnknownModule(name) => write!(f, "Неизвестный модуль «{name}»"),
            Self::UnknownProperty(name) => write!(f, "Неизвестное свойство «{name}»"),
            Self::UnknownFunction(name) => write!(f, "Неизвестная функция «{name}»"),
            Self::IndexOutOfBounds => write!(f, "Индекс находится вне границ коллекции"),
        }
    }
}

impl std::error::Error for RuntimeError {}

pub type Result<T> = std::result::Result<T, RuntimeError>;

#[derive(Clone)]
pub struct Environment {
    values: HashMap<String, Value>,
    parent: Option<Box<Environment>>,
}

impl Environment {
    pub fn new() -> Self {
        Self {
            values: HashMap::new(),
            parent: None,
        }
    }

    pub fn enclosed(parent: Environment) -> Self {
        Self {
            values: HashMap::new(),
            parent: Some(Box::new(parent)),
        }
    }

    pub fn get(&self, name: &str) -> Result<Value> {
        let key = name.to_lowercase();
        if let Some(val) = self.values.get(&key) {
            Ok(val.clone())
        } else if let Some(parent) = &self.parent {
            parent.get(name)
        } else {
            Err(RuntimeError::UnknownVariable(name.to_string()))
        }
    }

    pub fn set(&mut self, name: &str, value: Value) {
        let key = name.to_lowercase();
        // Если переменная уже есть в текущем окружении или в родительских — обновим её там
        if self.values.contains_key(&key) {
            self.values.insert(key, value);
        } else if let Some(parent) = &mut self.parent {
            if parent.has_in_chain(&key) {
                parent.update(&key, value);
                return;
            }
            self.values.insert(key, value);
        } else {
            self.values.insert(key, value);
        }
    }

    fn has_in_chain(&self, key: &str) -> bool {
        if self.values.contains_key(key) {
            true
        } else if let Some(parent) = &self.parent {
            parent.has_in_chain(key)
        } else {
            false
        }
    }

    fn update(&mut self, key: &str, value: Value) {
        if self.values.contains_key(key) {
            self.values.insert(key.to_string(), value);
        } else if let Some(parent) = &mut self.parent {
            parent.update(key, value);
        }
    }
}

pub struct Evaluator {
    env: Environment,
}

impl Evaluator {
    pub fn new() -> Self {
        Self {
            env: Environment::new(),
        }
    }

    pub fn eval_program(&mut self, program: &Program) -> Result<Value> {
        let last = Value::Undefined;
        for stmt in &program.module.body.statements {
            match self.eval_statement(stmt)? {
                Some(ControlFlow::Return(v)) => return Ok(v),
                Some(ControlFlow::Break) | Some(ControlFlow::Continue) => {
                    return Err(RuntimeError::TypeError(
                        "Прервать или Продолжить вне цикла".into(),
                    ));
                }
                None => {}
            }
        }
        Ok(last)
    }

    fn eval_statement(&mut self, stmt: &Statement) -> Result<Option<ControlFlow>> {
        match &stmt.kind {
            StatementKind::VariableDeclaration { name } => {
                self.env.set(&name.name, Value::Undefined);
                Ok(None)
            }
            StatementKind::ImportStatement { module_name } => {
                let name = &module_name.name;
                if name.eq_ignore_ascii_case("SQL") {
                    self.env.set("SQL", Value::Module("SQL".into()));
                    Ok(None)
                } else if name.eq_ignore_ascii_case("HTTP") {
                    self.env.set("HTTP", Value::Module("HTTP".into()));
                    Ok(None)
                } else {
                    Err(RuntimeError::UnknownModule(name.clone()))
                }
            }
            StatementKind::Assignment { target, value } => {
                let val = self.eval_expression(value)?;
                self.assign_target(target, val)?;
                Ok(None)
            }
            StatementKind::ExpressionStatement { expression } => {
                self.eval_expression(expression)?;
                Ok(None)
            }
            StatementKind::ReturnStatement { value } => {
                let val = match value {
                    Some(expr) => self.eval_expression(expr)?,
                    None => Value::Undefined,
                };
                Ok(Some(ControlFlow::Return(val)))
            }
            StatementKind::BreakStatement => Ok(Some(ControlFlow::Break)),
            StatementKind::ContinueStatement => Ok(Some(ControlFlow::Continue)),
            StatementKind::ProcedureDeclaration {
                name,
                parameters,
                body,
                ..
            } => {
                let params: Vec<String> = parameters.iter().map(|p| p.name.name.clone()).collect();
                self.env.set(
                    &name.name,
                    Value::Function {
                        name: name.name.clone(),
                        parameters: params,
                        body: body.clone(),
                    },
                );
                Ok(None)
            }
            StatementKind::FunctionDeclaration {
                name,
                parameters,
                body,
                ..
            } => {
                let params: Vec<String> = parameters.iter().map(|p| p.name.name.clone()).collect();
                self.env.set(
                    &name.name,
                    Value::Function {
                        name: name.name.clone(),
                        parameters: params,
                        body: body.clone(),
                    },
                );
                Ok(None)
            }
            StatementKind::IfStatement {
                condition,
                body,
                else_if,
                otherwise,
            } => {
                let cond_val = self.eval_expression(condition)?;
                if is_truthy(&cond_val) {
                    return self.eval_block(body);
                }
                let mut executed = false;
                for branch in else_if {
                    let branch_cond = self.eval_expression(&branch.condition)?;
                    if is_truthy(&branch_cond) {
                        let res = self.eval_block(&branch.body)?;
                        executed = true;
                        if res.is_some() {
                            return Ok(res);
                        }
                        break;
                    }
                }
                if !executed {
                    if let Some(alt) = otherwise {
                        return self.eval_block(&alt.body);
                    }
                }
                Ok(None)
            }
            StatementKind::WhileStatement { condition, body } => {
                loop {
                    let cond = self.eval_expression(condition)?;
                    if !is_truthy(&cond) {
                        break;
                    }
                    match self.eval_block(body)? {
                        Some(ControlFlow::Return(v)) => return Ok(Some(ControlFlow::Return(v))),
                        Some(ControlFlow::Break) => break,
                        Some(ControlFlow::Continue) => continue,
                        None => {}
                    }
                }
                Ok(None)
            }
            StatementKind::ForStatement {
                variable,
                start,
                end,
                body,
            } => {
                let start_val = self.eval_expression(start)?;
                let end_val = self.eval_expression(end)?;
                let (Value::Integer(mut curr), Value::Integer(limit)) = (start_val, end_val) else {
                    return Err(RuntimeError::TypeError(
                        "Счётчик цикла 'Для' должен быть числом".into(),
                    ));
                };
                while curr <= limit {
                    self.env.set(&variable.name, Value::Integer(curr));
                    match self.eval_block(body)? {
                        Some(ControlFlow::Return(v)) => return Ok(Some(ControlFlow::Return(v))),
                        Some(ControlFlow::Break) => break,
                        Some(ControlFlow::Continue) => {
                            curr += 1;
                            continue;
                        }
                        None => {}
                    }
                    curr += 1;
                }
                Ok(None)
            }
        }
    }

    fn eval_block(&mut self, block: &ebsp_ast::Block) -> Result<Option<ControlFlow>> {
        let mut flow = None;
        for stmt in &block.statements {
            if let Some(cf) = self.eval_statement(stmt)? {
                flow = Some(cf);
                break;
            }
        }
        Ok(flow)
    }

    fn assign_target(&mut self, target: &Expression, value: Value) -> Result<()> {
        match &target.kind {
            ExpressionKind::Identifier { name } => {
                self.env.set(&name.name, value);
                Ok(())
            }
            ExpressionKind::Property { object, property } => {
                let current = self.eval_expression(object)?;
                let updated = set_property(current, &property.name, value)?;
                self.assign_target(object, updated)
            }
            ExpressionKind::Index { object, index } => {
                let current = self.eval_expression(object)?;
                let index_value = self.eval_expression(index)?;
                let updated = set_index(current, index_value, value)?;
                self.assign_target(object, updated)
            }
            _ => Err(RuntimeError::TypeError(
                "Недопустимая цель присваивания".into(),
            )),
        }
    }

    fn eval_expression(&mut self, expr: &Expression) -> Result<Value> {
        match &expr.kind {
            ExpressionKind::Identifier { name } => self.env.get(&name.name),
            ExpressionKind::IntegerLiteral { value } => Ok(Value::Integer(*value)),
            ExpressionKind::FloatLiteral { value } => Ok(Value::Float(*value)),
            ExpressionKind::StringLiteral { value } => Ok(Value::String(value.clone())),
            ExpressionKind::BooleanLiteral { value } => Ok(Value::Boolean(*value)),
            ExpressionKind::UndefinedLiteral => Ok(Value::Undefined),
            ExpressionKind::New {
                type_name,
                arguments,
            } => {
                let values = arguments
                    .iter()
                    .map(|argument| self.eval_expression(argument))
                    .collect::<Result<Vec<_>>>()?;
                match type_name.name.to_lowercase().as_str() {
                    "массив" | "список" => Ok(Value::Array(values)),
                    "структура" => {
                        if values.len() % 2 != 0 {
                            return Err(RuntimeError::TypeError(
                                "Конструктор Структура ожидает пары «ключ, значение»".into(),
                            ));
                        }
                        let mut map = HashMap::new();
                        for pair in values.chunks_exact(2) {
                            let Value::String(key) = &pair[0] else {
                                return Err(RuntimeError::TypeError(
                                    "Ключ структуры должен быть строкой".into(),
                                ));
                            };
                            map.insert(key.clone(), pair[1].clone());
                        }
                        Ok(Value::Structure(map))
                    }
                    name => Err(RuntimeError::TypeError(format!(
                        "Неизвестный тип для конструктора Новый: {name}"
                    ))),
                }
            }
            ExpressionKind::Property { object, property } => {
                let value = self.eval_expression(object)?;
                get_property(value, &property.name)
            }
            ExpressionKind::Index { object, index } => {
                let value = self.eval_expression(object)?;
                let index = self.eval_expression(index)?;
                get_index(value, index)
            }
            ExpressionKind::Unary { operator, operand } => {
                let val = self.eval_expression(operand)?;
                match (operator, val) {
                    (UnaryOperator::Not, Value::Boolean(b)) => Ok(Value::Boolean(!b)),
                    (UnaryOperator::Minus, Value::Integer(i)) => i
                        .checked_neg()
                        .map(Value::Integer)
                        .ok_or_else(|| RuntimeError::TypeError("Переполнение целого числа".into())),
                    (UnaryOperator::Minus, Value::Float(f)) => Ok(Value::Float(-f)),
                    (UnaryOperator::Plus, Value::Integer(i)) => Ok(Value::Integer(i)),
                    (UnaryOperator::Plus, Value::Float(f)) => Ok(Value::Float(f)),
                    _ => Err(RuntimeError::TypeError(
                        "Неподдерживаемый тип для унарной операции".into(),
                    )),
                }
            }
            ExpressionKind::Binary {
                left,
                operator,
                right,
            } => {
                let l = self.eval_expression(left)?;
                if (*operator == BinaryOperator::And && l == Value::Boolean(false))
                    || (*operator == BinaryOperator::Or && l == Value::Boolean(true))
                {
                    return Ok(l);
                }
                let r = self.eval_expression(right)?;
                if let Some(numeric_result) = eval_numeric(&l, *operator, &r) {
                    return numeric_result;
                }
                match (l, operator, r) {
                    (Value::String(a), BinaryOperator::Plus, Value::String(b)) => {
                        Ok(Value::String(a + &b))
                    }
                    (Value::String(a), BinaryOperator::Plus, b) => {
                        Ok(Value::String(format!("{}{}", a, b)))
                    }
                    (a, BinaryOperator::Plus, Value::String(b)) => {
                        Ok(Value::String(format!("{}{}", a, b)))
                    }
                    (Value::Boolean(a), BinaryOperator::And, Value::Boolean(b)) => {
                        Ok(Value::Boolean(a && b))
                    }
                    (Value::Boolean(a), BinaryOperator::Or, Value::Boolean(b)) => {
                        Ok(Value::Boolean(a || b))
                    }
                    (Value::String(a), BinaryOperator::Equal, Value::String(b)) => {
                        Ok(Value::Boolean(a == b))
                    }
                    (Value::String(a), BinaryOperator::NotEqual, Value::String(b)) => {
                        Ok(Value::Boolean(a != b))
                    }
                    (Value::String(a), BinaryOperator::Less, Value::String(b)) => {
                        Ok(Value::Boolean(a < b))
                    }
                    (Value::String(a), BinaryOperator::LessEqual, Value::String(b)) => {
                        Ok(Value::Boolean(a <= b))
                    }
                    (Value::String(a), BinaryOperator::Greater, Value::String(b)) => {
                        Ok(Value::Boolean(a > b))
                    }
                    (Value::String(a), BinaryOperator::GreaterEqual, Value::String(b)) => {
                        Ok(Value::Boolean(a >= b))
                    }
                    (a, BinaryOperator::Equal, b) => Ok(Value::Boolean(a == b)),
                    (a, BinaryOperator::NotEqual, b) => Ok(Value::Boolean(a != b)),
                    _ => Err(RuntimeError::TypeError(
                        "Неподдерживаемые типы для бинарной операции".into(),
                    )),
                }
            }
            ExpressionKind::Call { callee, arguments } => {
                if let ExpressionKind::Identifier { name } = &callee.kind {
                    let fn_name = name.name.to_lowercase();
                    match fn_name.as_str() {
                        "сообщить" => {
                            if let Some(arg) = arguments.first() {
                                let val = self.eval_expression(arg)?;
                                println!("{val}");
                                return Ok(val);
                            }
                            return Ok(Value::Undefined);
                        }
                        "ввести" | "ввод" => {
                            if let Some(arg) = arguments.first() {
                                let prompt = self.eval_expression(arg)?;
                                print!("{}", prompt);
                                std::io::Write::flush(&mut std::io::stdout()).unwrap();
                            }
                            let mut input = String::new();
                            std::io::stdin().read_line(&mut input).unwrap();
                            if input.ends_with('\n') {
                                input.pop();
                            }
                            if input.ends_with('\r') {
                                input.pop();
                            }
                            return Ok(Value::String(input));
                        }
                        "длина" | "стрдлина" => {
                            if let Some(arg) = arguments.first() {
                                let val = self.eval_expression(arg)?;
                                let len = val.to_string().chars().count() as i64;
                                return Ok(Value::Integer(len));
                            }
                            return Ok(Value::Integer(0));
                        }
                        "вверхрегистр" => {
                            if let Some(arg) = arguments.first() {
                                let val = self.eval_expression(arg)?;
                                return Ok(Value::String(val.to_string().to_uppercase()));
                            }
                            return Ok(Value::String("".into()));
                        }
                        "внизрегистр" => {
                            if let Some(arg) = arguments.first() {
                                let val = self.eval_expression(arg)?;
                                return Ok(Value::String(val.to_string().to_lowercase()));
                            }
                            return Ok(Value::String("".into()));
                        }
                        "верхрегистр" => {
                            if let Some(arg) = arguments.first() {
                                let val = self.eval_expression(arg)?;
                                return Ok(Value::String(val.to_string().to_uppercase()));
                            }
                            return Ok(Value::String("".into()));
                        }
                        "внижнийрегистр" => {
                            if let Some(arg) = arguments.first() {
                                let val = self.eval_expression(arg)?;
                                return Ok(Value::String(val.to_string().to_lowercase()));
                            }
                            return Ok(Value::String("".into()));
                        }
                        "макс" => {
                            if arguments.len() >= 2 {
                                let a = self.eval_expression(&arguments[0])?;
                                let b = self.eval_expression(&arguments[1])?;
                                match (a, b) {
                                    (Value::Integer(x), Value::Integer(y)) => {
                                        return Ok(Value::Integer(x.max(y)));
                                    }
                                    (Value::Float(x), Value::Float(y)) => {
                                        return Ok(Value::Float(x.max(y)));
                                    }
                                    (Value::Integer(x), Value::Float(y)) => {
                                        return Ok(Value::Float((x as f64).max(y)));
                                    }
                                    (Value::Float(x), Value::Integer(y)) => {
                                        return Ok(Value::Float(x.max(y as f64)));
                                    }
                                    (Value::String(x), Value::String(y)) => {
                                        return Ok(Value::String(if x > y { x } else { y }));
                                    }
                                    _ => {}
                                }
                            }
                            return Ok(Value::Undefined);
                        }
                        "мин" => {
                            if arguments.len() >= 2 {
                                let a = self.eval_expression(&arguments[0])?;
                                let b = self.eval_expression(&arguments[1])?;
                                match (a, b) {
                                    (Value::Integer(x), Value::Integer(y)) => {
                                        return Ok(Value::Integer(x.min(y)));
                                    }
                                    (Value::Float(x), Value::Float(y)) => {
                                        return Ok(Value::Float(x.min(y)));
                                    }
                                    (Value::Integer(x), Value::Float(y)) => {
                                        return Ok(Value::Float((x as f64).min(y)));
                                    }
                                    (Value::Float(x), Value::Integer(y)) => {
                                        return Ok(Value::Float(x.min(y as f64)));
                                    }
                                    (Value::String(x), Value::String(y)) => {
                                        return Ok(Value::String(if x < y { x } else { y }));
                                    }
                                    _ => {}
                                }
                            }
                            return Ok(Value::Undefined);
                        }
                        "строка" => {
                            if let Some(arg) = arguments.first() {
                                let val = self.eval_expression(arg)?;
                                return Ok(Value::String(val.to_string()));
                            }
                            return Ok(Value::String("".into()));
                        }
                        "число" => {
                            if let Some(arg) = arguments.first() {
                                let val = self.eval_expression(arg)?;
                                match val {
                                    Value::Integer(i) => return Ok(Value::Integer(i)),
                                    Value::Float(f) => return Ok(Value::Float(f)),
                                    Value::String(s) => {
                                        if let Ok(i) = s.parse::<i64>() {
                                            return Ok(Value::Integer(i));
                                        } else if let Ok(f) = s.parse::<f64>() {
                                            return Ok(Value::Float(f));
                                        }
                                    }
                                    _ => {}
                                }
                            }
                            return Ok(Value::Integer(0));
                        }
                        _ => {
                            if let Ok(Value::Function {
                                parameters, body, ..
                            }) = self.env.get(&name.name)
                            {
                                if arguments.len() != parameters.len() {
                                    return Err(RuntimeError::TypeError(
                                        "Неверное количество аргументов функции".into(),
                                    ));
                                }
                                let arg_values: Vec<Value> = arguments
                                    .iter()
                                    .map(|a| self.eval_expression(a))
                                    .collect::<Result<_>>()?;
                                let mut child_env = Environment::enclosed(self.env.clone());
                                for (param, arg) in parameters.iter().zip(arg_values) {
                                    child_env.set(param, arg);
                                }
                                let old_env = std::mem::replace(&mut self.env, child_env);
                                let result = self.eval_block(&body);
                                self.env = old_env;
                                let result = result?;
                                match result {
                                    Some(ControlFlow::Return(v)) => return Ok(v),
                                    _ => return Ok(Value::Undefined),
                                }
                            }
                            return Err(RuntimeError::UnknownFunction(name.name.clone()));
                        }
                    }
                }
                Ok(Value::Undefined)
            }
        }
    }
}

fn eval_numeric(left: &Value, operator: BinaryOperator, right: &Value) -> Option<Result<Value>> {
    use BinaryOperator::*;
    if let (Value::Integer(a), Value::Integer(b)) = (left, right) {
        let overflow = || RuntimeError::TypeError("Переполнение целого числа".into());
        return Some(match operator {
            Plus => a.checked_add(*b).map(Value::Integer).ok_or_else(overflow),
            Minus => a.checked_sub(*b).map(Value::Integer).ok_or_else(overflow),
            Star => a.checked_mul(*b).map(Value::Integer).ok_or_else(overflow),
            Slash if *b == 0 => Err(RuntimeError::DivisionByZero),
            Slash => a.checked_div(*b).map(Value::Integer).ok_or_else(overflow),
            Percent if *b == 0 => Err(RuntimeError::DivisionByZero),
            Percent => a.checked_rem(*b).map(Value::Integer).ok_or_else(overflow),
            Equal => Ok(Value::Boolean(a == b)),
            NotEqual => Ok(Value::Boolean(a != b)),
            Less => Ok(Value::Boolean(a < b)),
            LessEqual => Ok(Value::Boolean(a <= b)),
            Greater => Ok(Value::Boolean(a > b)),
            GreaterEqual => Ok(Value::Boolean(a >= b)),
            _ => return None,
        });
    }
    let (a, b) = match (left, right) {
        (Value::Integer(a), Value::Float(b)) => (*a as f64, *b),
        (Value::Float(a), Value::Integer(b)) => (*a, *b as f64),
        (Value::Float(a), Value::Float(b)) => (*a, *b),
        _ => return None,
    };
    Some(match operator {
        Plus => Ok(Value::Float(a + b)),
        Minus => Ok(Value::Float(a - b)),
        Star => Ok(Value::Float(a * b)),
        Slash if b == 0.0 => Err(RuntimeError::DivisionByZero),
        Slash => Ok(Value::Float(a / b)),
        Percent if b == 0.0 => Err(RuntimeError::DivisionByZero),
        Percent => Ok(Value::Float(a % b)),
        Equal => Ok(Value::Boolean(a == b)),
        NotEqual => Ok(Value::Boolean(a != b)),
        Less => Ok(Value::Boolean(a < b)),
        LessEqual => Ok(Value::Boolean(a <= b)),
        Greater => Ok(Value::Boolean(a > b)),
        GreaterEqual => Ok(Value::Boolean(a >= b)),
        _ => return None,
    })
}

fn is_truthy(val: &Value) -> bool {
    match val {
        Value::Boolean(b) => *b,
        Value::Undefined => false,
        Value::Integer(i) => *i != 0,
        Value::Float(f) => *f != 0.0,
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

fn get_property(value: Value, property: &str) -> Result<Value> {
    match value {
        Value::Structure(map) => map
            .iter()
            .find(|(key, _)| key.to_lowercase() == property.to_lowercase())
            .map(|(_, value)| value.clone())
            .ok_or_else(|| RuntimeError::UnknownProperty(property.to_string())),
        _ => Err(RuntimeError::TypeError(format!(
            "Нельзя получить свойство «{property}» у значения этого типа"
        ))),
    }
}

fn set_property(value: Value, property: &str, replacement: Value) -> Result<Value> {
    match value {
        Value::Structure(mut map) => {
            let key = map
                .keys()
                .find(|key| key.to_lowercase() == property.to_lowercase())
                .cloned()
                .unwrap_or_else(|| property.to_string());
            map.insert(key, replacement);
            Ok(Value::Structure(map))
        }
        _ => Err(RuntimeError::TypeError(format!(
            "Нельзя присвоить свойство «{property}» значению этого типа"
        ))),
    }
}

fn get_index(value: Value, index: Value) -> Result<Value> {
    match (value, index) {
        (Value::Array(items), Value::Integer(i)) if i >= 0 => items
            .get(i as usize)
            .cloned()
            .ok_or(RuntimeError::IndexOutOfBounds),
        (Value::Structure(map), Value::String(key)) => map
            .iter()
            .find(|(candidate, _)| candidate.to_lowercase() == key.to_lowercase())
            .map(|(_, value)| value.clone())
            .ok_or(RuntimeError::IndexOutOfBounds),
        (Value::Array(_), Value::Integer(_)) => Err(RuntimeError::IndexOutOfBounds),
        (_, _) => Err(RuntimeError::TypeError(
            "Индекс массива должен быть целым числом, индекс структуры — строкой".into(),
        )),
    }
}

fn set_index(value: Value, index: Value, replacement: Value) -> Result<Value> {
    match (value, index) {
        (Value::Array(mut items), Value::Integer(i)) if i >= 0 => {
            let slot = items
                .get_mut(i as usize)
                .ok_or(RuntimeError::IndexOutOfBounds)?;
            *slot = replacement;
            Ok(Value::Array(items))
        }
        (Value::Structure(mut map), Value::String(key)) => {
            let actual_key = map
                .keys()
                .find(|candidate| candidate.to_lowercase() == key.to_lowercase())
                .cloned()
                .unwrap_or(key);
            map.insert(actual_key, replacement);
            Ok(Value::Structure(map))
        }
        (Value::Array(_), Value::Integer(_)) => Err(RuntimeError::IndexOutOfBounds),
        (_, _) => Err(RuntimeError::TypeError(
            "Индекс массива должен быть целым числом, индекс структуры — строкой".into(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::{Evaluator, Result, RuntimeError, Value};

    fn run(source: &str) -> Result<Value> {
        let lexed = ebsp_lexer::lex(source);
        assert!(lexed.errors.is_empty(), "{:?}", lexed.errors);
        let parsed = ebsp_parser::parse(&lexed.tokens, source.len());
        assert!(parsed.errors.is_empty(), "{:?}", parsed.errors);
        Evaluator::new().eval_program(&parsed.program)
    }

    #[test]
    fn arrays_support_index_reads_writes_and_nested_properties() {
        let value = run(
            "Перем Данные; Данные = Новый Структура(\"Имя\", \"Аня\", \"Оценки\", Новый Массив(3, 4)); Данные.Оценки[1] = 9; Возврат Данные[\"имя\"] + \" \" + Данные.Оценки[1];",
        )
        .unwrap();
        assert_eq!(value, Value::String("Аня 9".into()));
    }

    #[test]
    fn invalid_array_index_returns_bounds_error() {
        assert!(matches!(
            run("Перем А; А = Новый Массив(1); Возврат А[2];"),
            Err(RuntimeError::IndexOutOfBounds)
        ));
    }

    #[test]
    fn division_by_zero_is_reported() {
        assert!(matches!(
            run("Возврат 5 / 0;"),
            Err(RuntimeError::DivisionByZero)
        ));
    }

    #[test]
    fn unknown_function_is_not_silently_undefined() {
        assert!(matches!(
            run("Возврат НетТакойФункции();"),
            Err(RuntimeError::UnknownFunction(name)) if name == "НетТакойФункции"
        ));
    }

    #[test]
    fn mixed_integer_float_arithmetic_and_comparison_work() {
        assert_eq!(run("Возврат 1.5 + 2;").unwrap(), Value::Float(3.5));
        assert_eq!(run("Возврат 3.5 > 3;").unwrap(), Value::Boolean(true));
    }

    #[test]
    fn logical_operators_short_circuit() {
        assert_eq!(
            run("Возврат Ложь И НеСуществует();").unwrap(),
            Value::Boolean(false)
        );
        assert_eq!(
            run("Возврат Истина ИЛИ НеСуществует();").unwrap(),
            Value::Boolean(true)
        );
    }
}
