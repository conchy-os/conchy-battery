use std::{
    fs,
    io::{Read, Write},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
mod guard;
const CALL: &str = "/proc/acpi/call";

fn verify_machine() -> Result<()> {
    for (field, expected) in [
        ("sys_vendor", "XIAOMI"),
        ("board_name", "TM2424"),
        ("bios_version", "XMAPT4B0P0A0A"),
    ] {
        if fs::read_to_string(format!("/sys/class/dmi/id/{field}"))?.trim() != expected {
            return Err("unsupported hardware or BIOS".into());
        }
    }
    Ok(())
}

fn request(set: Option<u8>) -> Result<String> {
    let (op, code) = match set {
        None => (0xfa, 0),
        Some(60) => (0xfb, 6),
        Some(80) => (0xfb, 1),
        Some(100) => (0xfb, 0),
        _ => return Err("only 60, 80 and 100 are supported".into()),
    };
    Ok(format!(
        r"\_SB.PC00.WMID.WMAA 0 1 b00{op:02x}00100200{code:02x}{}",
        "00".repeat(25)
    ))
}

fn parse(s: &str) -> Result<[u8; 32]> {
    let bytes = s
        .trim_end_matches('\0')
        .trim()
        .strip_prefix('{')
        .and_then(|s| s.strip_suffix('}'))
        .ok_or("invalid ACPI result")?
        .split(", ")
        .map(|n| u8::from_str_radix(n.trim_start_matches("0x"), 16))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let buf: [u8; 32] = bytes.try_into().map_err(|_| "wrong response length")?;
    if buf[..2] != [0, 128] {
        return Err("firmware rejected request".into());
    }
    Ok(buf)
}

fn call(set: Option<u8>) -> Result<[u8; 32]> {
    let cmd = request(set)?;
    if fs::OpenOptions::new()
        .write(true)
        .open(CALL)?
        .write(cmd.as_bytes())?
        != cmd.len()
    {
        return Err("short ACPI write".into());
    }
    let mut buf = [0; 4096];
    let len = fs::File::open(CALL)?.read(&mut buf)?;
    parse(std::str::from_utf8(&buf[..len])?)
}

fn decode(buf: [u8; 32]) -> Result<u8> {
    if buf[..6] != [0, 128, 0, 16, 2, 0] {
        return Err("unexpected MIFS response".into());
    }
    match &buf[6..10] {
        [0, 0, 0, 0] => Ok(100),
        [1, 0, 0, 0] => Ok(80),
        [4, 0, 0, 0] => Ok(90),
        [5, 0, 0, 0] => Ok(70),
        [6, 0, 0, 0] => Ok(60),
        [7, 0, 0, 0] => Ok(50),
        [8, 0, 0, 0] => Ok(40),
        _ => Err("unknown threshold".into()),
    }
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let goal = match args.as_slice() {
        [s] if s == "restore" => return guard::restore(false),
        [s] if s == "power-event" => return guard::restore(true),
        [] => None,
        [s] if s == "status" => None,
        [s] => Some(s.parse::<u8>()?),
        _ => return Err("usage: conchy-battery [status|60|80|100]".into()),
    };
    request(goal)?;
    guard::update(goal, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn commands() {
        for (arg, prefix) in [
            (None, "00fa0010020000"),
            (Some(60), "00fb0010020006"),
            (Some(80), "00fb0010020001"),
            (Some(100), "00fb0010020000"),
        ] {
            assert_eq!(
                request(arg).unwrap().split_once(" b").unwrap().1,
                format!("{prefix}{}", "00".repeat(25))
            );
        }
        assert!(request(Some(90)).is_err());
    }
    #[test]
    fn results() {
        let s = format!(
            "{{0x00, 0x80, 0x00, 0x10, 0x02, 0x00, 0x01{}}}\0",
            ", 0x00".repeat(25)
        );
        assert_eq!(decode(parse(&s).unwrap()).unwrap(), 80);
        assert!(parse(&s.replace("0x80", "0x00")).is_err());
        assert!(decode(parse(&s.replace("0x02", "0x06")).unwrap()).is_err());
        assert!(decode(parse(&s.replace("0x01", "0xff")).unwrap()).is_err());
        assert!(parse("{}").is_err());
    }
}
