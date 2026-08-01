use std::env;
use std::fs;
use std::path::PathBuf;
use sub2api_tauri_converter_lib::protocol_codegen::generated_typescript_contract;

fn main() {
    let generated = generated_typescript_contract();
    if env::args().any(|argument| argument == "--stdout") {
        print!("{generated}");
        return;
    }

    let output = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("src")
        .join("generated")
        .join("tauri-contract.ts");
    if env::args().any(|argument| argument == "--check") {
        let current = fs::read_to_string(&output)
            .unwrap_or_default()
            .replace("\r\n", "\n");
        if current != generated {
            eprintln!("Rust/TypeScript 协议字段不一致，请运行 pnpm generate:protocol");
            std::process::exit(1);
        }
        return;
    }

    fs::create_dir_all(output.parent().expect("generated output parent")).unwrap();
    fs::write(&output, generated).unwrap();
    println!("已生成 {}", output.display());
}
