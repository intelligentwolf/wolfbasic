use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use wb_compiler::ProgramBundle;

/// 8-byte trailer magic identifying an appended Wolf Basic bundle inside a standalone executable.
pub const BUNDLE_MAGIC: &[u8; 8] = b"WBPK0001";

/// Appends a serialized `ProgramBundle` onto `stub_path` and writes the standalone binary to `out_path`.
pub fn pack_executable(
    stub_path: &Path,
    bundle: &ProgramBundle,
    out_path: &Path,
) -> std::io::Result<()> {
    let mut stub_bytes = std::fs::read(stub_path)?;
    let payload = serde_json::to_vec(bundle)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    let payload_len = payload.len() as u64;

    if let Some(parent) = out_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    let mut out = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(out_path)?;
    stub_bytes.extend_from_slice(&payload);
    stub_bytes.extend_from_slice(&payload_len.to_le_bytes());
    stub_bytes.extend_from_slice(BUNDLE_MAGIC);
    out.write_all(&stub_bytes)?;
    out.flush()?;
    drop(out);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(out_path)?.permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(out_path, perms)?;
    }

    #[cfg(target_os = "macos")]
    {
        // Re-sign ad-hoc on Apple Silicon so modified Mach-O binaries pass Gatekeeper execution.
        let _ = std::process::Command::new("codesign")
            .args(["--force", "--sign", "-"])
            .arg(out_path)
            .status();
    }

    Ok(())
}

/// Reads an embedded `ProgramBundle` from the currently running executable.
pub fn read_embedded_bundle_from_current_exe() -> std::io::Result<ProgramBundle> {
    let exe_path = std::env::current_exe()?;
    read_embedded_bundle_from_file(&exe_path)
}

fn find_embedded_payload_span(f: &mut File, file_len: u64) -> std::io::Result<Option<(u64, usize)>> {
    f.seek(SeekFrom::End(-16))?;
    let mut footer = [0u8; 16];
    f.read_exact(&mut footer)?;

    if &footer[8..16] == BUNDLE_MAGIC {
        let payload_len = u64::from_le_bytes(footer[..8].try_into().unwrap());
        if payload_len.checked_add(16).is_none_or(|n| n > file_len) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Corrupt bundle length in executable",
            ));
        }
        let payload_len_usize = usize::try_from(payload_len)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        return Ok(Some((file_len - 16 - payload_len, payload_len_usize)));
    }

    // Fallback: macOS `codesign` may append signature data after the WBPK0001 trailer.
    let scan_len = file_len.min(262_144);
    let scan_start = file_len - scan_len;
    f.seek(SeekFrom::Start(scan_start))?;
    let mut tail = vec![0u8; scan_len as usize];
    f.read_exact(&mut tail)?;

    let Some(magic_rel) = tail.windows(8).rposition(|w| w == BUNDLE_MAGIC) else {
        return Ok(None);
    };
    if magic_rel < 8 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Corrupt bundle length in executable",
        ));
    }
    let payload_len = u64::from_le_bytes(tail[magic_rel - 8..magic_rel].try_into().unwrap());
    let len_offset = scan_start + (magic_rel - 8) as u64;
    if payload_len > len_offset {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Corrupt bundle length in executable",
        ));
    }
    let payload_len_usize = usize::try_from(payload_len)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    Ok(Some((len_offset - payload_len, payload_len_usize)))
}

pub fn read_embedded_bundle_from_file(path: &Path) -> std::io::Result<ProgramBundle> {
    let mut f = File::open(path)?;
    let file_len = f.metadata()?.len();
    if file_len < 16 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Executable does not contain a Wolf Basic bundle",
        ));
    }

    let Some((payload_start, payload_len)) = find_embedded_payload_span(&mut f, file_len)? else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Missing WBPK0001 bundle magic in executable",
        ));
    };

    f.seek(SeekFrom::Start(payload_start))?;
    let mut payload = vec![0u8; payload_len];
    f.read_exact(&mut payload)?;

    serde_json::from_slice(&payload)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wb_compiler::StartupTarget;

    #[test]
    fn read_embedded_bundle_handles_trailing_signature_bytes() {
        let dir = std::env::temp_dir().join(format!("wb_bundle_io_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let stub = dir.join("fake_stub");
        let out = dir.join("packed_app");
        std::fs::write(&stub, b"STUB_HEADER_BYTES").unwrap();

        let bundle = ProgramBundle {
            project_name: "PackTest".to_string(),
            project_title: "Pack Test".to_string(),
            is_console: true,
            startup: StartupTarget::SubMain,
            forms: Vec::new(),
            modules: Vec::new(),
            classes: Vec::new(),
            udts: Vec::new(),
            enums: Vec::new(),
            procs: Vec::new(),
            total_static_slots: 0,
        };

        pack_executable(&stub, &bundle, &out).unwrap();
        let loaded = read_embedded_bundle_from_file(&out).unwrap();
        assert_eq!(loaded.project_name, "PackTest");

        // Simulate trailing signature bytes appended after WBPK0001
        let mut f = OpenOptions::new().append(true).open(&out).unwrap();
        f.write_all(&[0xFAu8; 128]).unwrap();
        drop(f);

        let loaded_signed = read_embedded_bundle_from_file(&out).unwrap();
        assert_eq!(loaded_signed.project_name, "PackTest");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
