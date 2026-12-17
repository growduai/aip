fn main() -> std::process::ExitCode {
    let runtime = tokio::runtime::Runtime::new().expect("tokio runtime");
    let code = runtime.block_on(vpeople::cli::run());
    if code == 0 {
        std::process::ExitCode::SUCCESS
    } else {
        std::process::ExitCode::from(code.clamp(0, 255) as u8)
    }
}
