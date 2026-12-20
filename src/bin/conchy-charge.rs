use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let arg = std::env::args().nth(1).unwrap_or_else(|| "status".into());
    if !matches!(arg.as_str(), "status" | "60" | "80" | "100") {
        eprintln!("Usage: conchy-charge [status|60|80|100]");
        return ExitCode::FAILURE;
    }
    let output = Command::new("/usr/bin/pkexec")
        .args(["/usr/local/bin/conchy-battery", &arg])
        .output();
    let (msg, code) = match output {
        Ok(out) if out.status.success() => {
            let report = String::from_utf8_lossy(&out.stdout);
            let value = report.split_whitespace().last().unwrap_or("?");
            (format!("Лимит заряда — {value}"), ExitCode::SUCCESS)
        }
        Ok(out) if out.status.code() == Some(126) => return ExitCode::FAILURE,
        Ok(out) => {
            eprintln!("{}", String::from_utf8_lossy(&out.stderr));
            (
                "Не удалось подтвердить лимит заряда".to_string(),
                ExitCode::FAILURE,
            )
        }
        Err(err) => (err.to_string(), ExitCode::FAILURE),
    };
    println!("{msg}");
    let _ = Command::new("/usr/bin/notify-send")
        .args(["-i", "battery", "Conchy Battery", &msg])
        .status();
    code
}
