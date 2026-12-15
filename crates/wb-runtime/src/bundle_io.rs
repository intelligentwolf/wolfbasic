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

    Ok(())
}

/// Reads an embedded `ProgramBundle` from the currently running executable.
pub fn read_embedded_bundle_from_current_exe() -> std::io::Result<ProgramBundle> {
    let exe_path = std::env::current_exe()?;
    read_embedded_bundle_from_file(&exe_path)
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

    f.seek(SeekFrom::End(-16))?;
    let mut footer = [0u8; 16];
    f.read_exact(&mut footer)?;

    if &footer[8..16] != BUNDLE_MAGIC {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Missing WBPK0001 bundle magic in executable",
        ));
    }

    let payload_len = u64::from_le_bytes(footer[..8].try_into().unwrap());
    if payload_len + 16 > file_len {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Corrupt bundle length in executable",
        ));
    }

    f.seek(SeekFrom::End(-(16 + payload_len as i64)))?;
    let mut payload = vec![0u8; payload_len as usize];
    f.read_exact(&mut payload)?;

    serde_json::from_slice(&payload)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}
