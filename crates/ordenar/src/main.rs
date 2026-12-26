//! Comando `ordenar`.

#![forbid(unsafe_code)]

use std::io::{IsTerminal, Write};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let interactivo = args.is_empty() && std::io::stdin().is_terminal();
    let stdin = std::io::stdin();
    let mut stdin = stdin.lock();
    // Con miles de archivos, escribir línea por línea cuesta más que ordenarlos.
    let mut stdout = std::io::BufWriter::new(std::io::stdout().lock());
    let mut stderr = std::io::stderr().lock();
    let codigo = {
        let mut es = ordenar::Es {
            stdin: &mut stdin,
            stdout: &mut stdout,
            stderr: &mut stderr,
        };
        ordenar::main_con(&args, interactivo, &mut es)
    };
    let _ = stdout.flush();
    let _ = stderr.flush();
    ExitCode::from(u8::try_from(codigo).unwrap_or(1))
}
