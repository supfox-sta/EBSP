use super::{Output, parse};
use ebsp_ast::{BinaryOperator as BinaryOp, ExpressionKind, StatementKind};
use serde_json::Value;

fn run(src: &str) -> Output {
    let tokens = ebsp_lexer::lex(src);
    assert!(tokens.errors.is_empty(), "{:?}", tokens.errors);
    parse(&tokens.tokens, src.len())
}

fn statements(src: &str) -> Value {
    let output = run(src);
    assert!(output.errors.is_empty(), "{:?}", output.errors);
    let mut json = serde_json::to_value(&output.program).unwrap();
    json["module"]["body"]["statements"].take()
}

#[test]
fn arithmetic_associativity() {
    let out = run("X = 1 - 2 - 3 * 4;");
    let StatementKind::Assignment { value, .. } = &out.program.module.body.statements[0].kind
    else {
        panic!()
    };
    let ExpressionKind::Binary {
        operator: BinaryOp::Minus,
        left,
        right,
    } = &value.kind
    else {
        panic!()
    };
    assert!(matches!(
        left.kind,
        ExpressionKind::Binary {
            operator: BinaryOp::Minus,
            ..
        }
    ));
    assert!(matches!(
        right.kind,
        ExpressionKind::Binary {
            operator: BinaryOp::Star,
            ..
        }
    ));
}

#[test]
fn grouping_and_prefixes() {
    let s = statements("Y = -(+X + 15) / 5 % 2;");
    let v = &s[0]["value"];
    assert_eq!(v["operator"], "%");
    assert_eq!(v["left"]["operator"], "/");
    let neg = &v["left"]["left"];
    assert_eq!(neg["operator"], "-");
    assert_eq!(neg["operand"]["kind"], "Binary");
    assert_eq!(neg["operand"]["left"]["operator"], "+");
}

#[test]
fn comparison_boolean_and_assignment() {
    let s = statements("Готов = Не A = B И Истина ИЛИ Ложь;");
    assert_eq!(s[0]["kind"], "Assignment");
    let v = &s[0]["value"];
    assert_eq!(v["operator"], "Или");
    assert_eq!(v["right"]["value"], false);
    assert_eq!(v["left"]["operator"], "И");
    assert_eq!(v["left"]["right"]["value"], true);
    assert_eq!(v["left"]["left"]["operator"], "Не");
    assert_eq!(v["left"]["left"]["operand"]["operator"], "=");
}

#[test]
fn strings_numbers_and_constructor() {
    let s = statements("a = Новый Тип(\"Знак \"\"строка\"\"\", 2.5, Неопределено);");
    assert_eq!(s[0]["value"]["kind"], "New");
    let args = &s[0]["value"]["arguments"];
    assert_eq!(args[0]["value"], "Знак \"строка\"");
    assert_eq!(args[1]["value"], 2.5);
    assert_eq!(args[2]["kind"], "UndefinedLiteral");
}

#[test]
fn nested_calls_member_and_index() {
    let s = statements("Объект.Поле[Индекс(1)].Имя = Ф(А.Б(7));");
    let t = &s[0]["target"];
    assert_eq!(t["member"]["name"], "Имя");
    assert_eq!(t["object"]["kind"], "IndexAccess");
    assert_eq!(t["object"]["index"]["callee"]["name"], "Индекс");
    assert_eq!(t["object"]["object"]["member"]["name"], "Поле");
    let c = &s[0]["value"]["arguments"][0];
    assert_eq!(c["callee"]["member"]["name"], "Б");
    assert_eq!(c["arguments"][0]["value"], 7);
}

#[test]
fn declarations_parameters_and_return() {
    let s = statements(
        "пЕрЕм Скорость; Процедура П() ЭКСПОРТ КонецПроцедуры Функция Ф(А,Б) Возврат А+Б; КонецФункции",
    );
    assert_eq!(s[0]["name"]["name"], "Скорость");
    assert_eq!(s[1]["kind"], "ProcedureDeclaration");
    assert_eq!(s[1]["export"], true);
    assert!(s[1]["body"]["statements"].as_array().unwrap().is_empty());
    assert_eq!(s[2]["kind"], "FunctionDeclaration");
    assert_eq!(s[2]["parameters"][1]["name"]["name"], "Б");
    let ret = &s[2]["body"]["statements"][0];
    assert_eq!(ret["kind"], "ReturnStatement");
    assert_eq!(ret["value"]["operator"], "+");
}

#[test]
fn loops_and_branches() {
    let s = statements(
        "Для X=1 По 10 Цикл Пока X<>2 Цикл Если X>=3 Тогда Прервать; ИначеЕсли X<2 Тогда Продолжить; Иначе Возврат; КонецЕсли; КонецЦикла; КонецЦикла;",
    );
    assert_eq!(s[0]["kind"], "ForStatement");
    assert_eq!(s[0]["end"]["value"], 10);
    let w = &s[0]["body"]["statements"][0];
    assert_eq!(w["condition"]["operator"], "<>");
    let i = &w["body"]["statements"][0];
    assert_eq!(i["condition"]["operator"], ">=");
    assert_eq!(i["body"]["statements"][0]["kind"], "BreakStatement");
    assert_eq!(
        i["else_if"][0]["body"]["statements"][0]["kind"],
        "ContinueStatement"
    );
    assert_eq!(
        i["otherwise"]["body"]["statements"][0]["kind"],
        "ReturnStatement"
    );
}

#[test]
fn utf8_spans_and_comments() {
    let src = "// Тест\r\nШаг = Модель.Х + 1; // 2";
    let out = run(src);
    let stmt = &out.program.module.body.statements[0];
    assert_eq!(&src[stmt.span.clone()], "Шаг = Модель.Х + 1;");
    let StatementKind::Assignment { target, value } = &stmt.kind else {
        panic!()
    };
    assert_eq!(&src[target.span.clone()], "Шаг");
    assert_eq!(&src[value.span.clone()], "Модель.Х + 1");
    assert_eq!(out.program.span, 0..src.len());
}

#[test]
fn recovery_does_not_consume_next_instruction() {
    let out = run("Перем ; X = ; Ф(1,); 12=3; V=4 Z=7;");
    let codes: Vec<_> = out.errors.iter().map(|d| d.code).collect();
    assert_eq!(codes, ["P0005", "P0002", "P0012", "P0004"]);
    assert_eq!(out.program.module.body.statements.len(), 2);
    let extra = run("; X=1;");
    assert_eq!(extra.errors.len(), 1);
    assert_eq!(extra.program.module.body.statements.len(), 1);
}

#[test]
fn incomplete_constructs() {
    for (src, code) in [
        ("F(1;", "P0001"),
        (":", "P0002"),
        ("X + ", "P0003"),
        ("X[3;", "P0007"),
        ("Функция А()", "P0008"),
        ("Процедура Б()", "P0009"),
        ("Пока X Цикл", "P0010"),
        ("Если X Тогда", "P0011"),
        ("Процедура А(,)", "P0014"),
        ("9999999999999999999999;", "P0020"),
    ] {
        assert_eq!(run(src).errors[0].code, code, "{src}");
    }
    let eof = "X = // Шаг";
    assert_eq!(run(eof).errors[0].span, eof.len()..eof.len());
    assert!(statements("").as_array().unwrap().is_empty());
}

#[test]
fn bounded_recursion_and_iterative_chains() {
    for src in [
        "(".repeat(10000),
        "-".repeat(10000),
        "Ф(".repeat(10000),
        "Если X Тогда ".repeat(1000),
        "X+".repeat(10000),
        format!("X{};", "[1]().Y".repeat(10000)),
        format!("(X{}){};", ".Y".repeat(20), "+1".repeat(20)),
    ] {
        let out = run(&src);
        assert!(out.errors.iter().any(|d| d.code == "P0015"), "{src}");
        assert!(serde_json::to_value(&out.program).is_ok());
    }
}

#[test]
fn valid_deep_tree_serialization() {
    for (open, close) in [("Ф(", ")"), ("(", " )"), ("X[", "]")] {
        let src = format!("{}1{};", open.repeat(29), close.repeat(29));
        assert_eq!(statements(&src)[0]["kind"], "ExpressionStatement");
    }
    let src = format!(
        "{}X=1;{}",
        "Если X Тогда ".repeat(29),
        "КонецЕсли;".repeat(29)
    );
    assert_eq!(statements(&src)[0]["kind"], "IfStatement");
}
