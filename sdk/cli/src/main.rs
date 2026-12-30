use ebsp_diagnostics::Source;
use ebsp_evaluator::Evaluator;
use std::{env, path::PathBuf, process::ExitCode};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();

    if args.len() == 1 || args[1] == "--help" || args[1] == "-h" {
        println!("EBSP • интерпретируемый язык с синтаксисом BSL");
        println!("Использование: ebsp run <файл.ebsp>");
        println!("       ebsp --version");
        return ExitCode::SUCCESS;
    }

    match args[1].as_str() {
        "--version" | "-V" => {
            println!("ebsp {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        "run" => {
            if args.len() < 3 {
                eprintln!("Ошибка: укажите файл .ebsp");
                return ExitCode::from(2);
            }
            let file = PathBuf::from(&args[2]);
            if !file
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("ebsp"))
            {
                eprintln!("{}: требуется файл .ebsp", file.display());
                return ExitCode::from(2);
            }
            let text = match std::fs::read_to_string(&file) {
                Ok(text) => text,
                Err(e) => {
                    eprintln!("{}: ошибка чтения файла ({e})", file.display());
                    return ExitCode::FAILURE;
                }
            };
            let source = Source::new(&text);
            let lex_out = ebsp_lexer::lex(&text);
            for error in &lex_out.errors {
                eprintln!("{}", source.render(&file, error));
            }
            if !lex_out.errors.is_empty() {
                return ExitCode::FAILURE;
            }

            let parse_out = ebsp_parser::parse(&lex_out.tokens, text.len());
            for error in &parse_out.errors {
                eprintln!("{}", source.render(&file, error));
            }
            if !parse_out.errors.is_empty() {
                return ExitCode::FAILURE;
            }

            let mut evaluator = Evaluator::new();
            match evaluator.eval_program(&parse_out.program) {
                Ok(_) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("Ошибка рантайма: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        _ => {
            eprintln!("Неизвестная команда: {}", args[1]);
            ExitCode::from(2)
        }
    }
}
