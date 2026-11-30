//! Native program used by the portable PTY argv test (compiled with rustc).
use std::io::{BufRead, IsTerminal, Write};
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut fields = vec![
        std::env::current_dir()
            .unwrap()
            .to_string_lossy()
            .into_owned(),
        std::io::stdin().is_terminal().to_string(),
    ];
    fields.extend(args.iter().skip(1).cloned());
    println!("NATIVE_TERMINAL_READY");
    std::io::stdout().flush().unwrap();
    let mut input = String::new();
    std::io::stdin().lock().read_line(&mut input).unwrap();
    fields.push(input.trim_end_matches(['\r', '\n']).into());
    let mut file = std::fs::File::create(&args[0]).unwrap();
    for field in fields {
        file.write_all(&(field.len() as u32).to_le_bytes()).unwrap();
        file.write_all(field.as_bytes()).unwrap();
    }
    println!("NATIVE_TERMINAL_FINISHED");
}
