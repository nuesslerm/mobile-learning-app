fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("ask") => std::process::exit(wf_kit::cli::traced("rca-code", || rca_code::infrastructure::run(&args[1..]))),
        _ => {
            eprintln!("{}", rca_code::domain::USAGE);
            std::process::exit(2);
        }
    }
}
