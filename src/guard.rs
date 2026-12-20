use super::{CALL, Result, call, decode, request, verify_machine};
use std::{fs, io::Write, path::Path, process::Command, thread::sleep, time::Duration};

const POLICY: &str = "/var/lib/conchy-battery/limit";
const STATE: &str = "/run/conchy-battery/confirmed";
fn save(path: &Path, value: u8) -> Result<()> {
    let dir = path.parent().ok_or("no parent")?;
    fs::create_dir_all(dir)?;
    let temp = path.with_extension("new");
    let mut file = fs::File::create(&temp)?;
    writeln!(file, "{value}")?;
    file.sync_all()?;
    fs::rename(temp, path)?;
    Ok(())
}

fn read_policy(path: &Path) -> Result<u8> {
    let target = fs::read_to_string(path)?.trim().parse()?;
    request(Some(target))?;
    Ok(target)
}

fn enforce(target: Option<u8>, mut io: impl FnMut(Option<u8>) -> Result<u8>) -> Result<(u8, u8)> {
    request(target)?;
    let old = io(None)?;
    if let Some(target) = target
        && target != old
    {
        let readback = io(Some(target))?;
        if readback != target {
            return Err("threshold not confirmed".into());
        }
        return Ok((old, readback));
    }
    Ok((old, old))
}

pub fn update(goal: Option<u8>, restore: bool) -> Result<()> {
    verify_machine()?;
    if !Path::new(CALL).exists()
        && !Command::new("/usr/bin/modprobe")
            .arg("acpi_call")
            .status()?
            .success()
    {
        return Err("acpi_call unavailable".into());
    }
    // Serialize the entire read/modify/verify, including policy changes.
    let lock = fs::File::open(CALL)?;
    lock.lock()?;
    let target = if restore {
        Some(read_policy(Path::new(POLICY))?)
    } else {
        goal
    };
    let (old, current) = enforce(target, |set| {
        if set.is_some() {
            call(set)?;
            sleep(Duration::from_millis(500));
        }
        decode(call(None)?)
    })?;
    if goal.is_some() {
        save(Path::new(POLICY), current)?;
    }
    save(Path::new(STATE), current)?;
    if !restore || old != current {
        println!("Charge limit: {old}%");
        if old != current {
            println!("Readback: {current}%");
        }
    }
    Ok(())
}

/// A short settling delay only on power transitions, never a polling loop.
pub fn restore(settle: bool) -> Result<()> {
    if settle {
        sleep(Duration::from_millis(1200));
    }
    let result = update(None, true);
    if result.is_err() && Path::new(STATE).exists() {
        let _ = fs::write(STATE, "unknown\n");
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reset_restores_only_once() {
        let mut writes = vec![];
        let mut firmware = 100;
        for _ in 0..3 {
            enforce(Some(80), |set| {
                if let Some(v) = set {
                    writes.push(v);
                    firmware = v;
                }
                Ok(firmware)
            })
            .unwrap();
        }
        assert_eq!(writes, [80]);
    }
    #[test]
    fn a_check_never_sets_and_a_rejected_limit_never_succeeds() {
        assert_eq!(
            enforce(None, |set| {
                assert_eq!(set, None);
                Ok(100)
            })
            .unwrap(),
            (100, 100)
        );
        assert!(enforce(Some(60), |_| Ok(100)).is_err());
    }
    #[test]
    fn policy_roundtrip_and_reject_invalid_values() {
        let dir = std::env::temp_dir().join(format!("conchy-guard-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let file = dir.join("limit");
        for goal in [60, 80, 100] {
            save(&file, goal).unwrap();
            assert_eq!(read_policy(&file).unwrap(), goal);
        }
        save(&file, 90).unwrap();
        assert!(read_policy(&file).is_err());
        fs::remove_file(file).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
