//! Ported from Assemble.cs — concatenates segment parts into the final file,
//! verifying the expected byte total when known.

pub fn assemble(
    parts: &[std::path::PathBuf],
    final_path: &std::path::Path,
    expected_total: Option<i64>,
) -> Result<u64, String> {
    use std::io::{BufWriter, Read as _, Write as _};
    if let Some(parent) = final_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = final_path.with_extension("a72tmp");
    let io_tmp = crate::paths::for_io(&tmp);
    let mut writer = BufWriter::new(
        std::fs::File::create(&io_tmp).map_err(|e| format!("create {}: {e}", tmp.display()))?,
    );
    let mut total: u64 = 0;
    for p in parts {
        let mut f = std::fs::File::open(crate::paths::for_io(p))
            .map_err(|e| format!("missing part {}: {e}", p.display()))?;
        let mut buf = vec![0u8; 256 * 1024];
        loop {
            let n = f.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            writer.write_all(&buf[..n]).map_err(|e| e.to_string())?;
            total += n as u64;
        }
    }
    writer.flush().map_err(|e| e.to_string())?;
    // fsync BEFORE the rename: a rename that lands while the bytes are still in the page
    // cache hands the user a short or empty file after a cut, even though the rename
    // itself succeeded (audit item 13, data path).
    writer
        .get_ref()
        .sync_all()
        .map_err(|e| format!("sync {}: {e}", tmp.display()))?;
    drop(writer);
    if let Some(expected) = expected_total {
        if expected > 0 && total != expected as u64 {
            std::fs::remove_file(&tmp).ok();
            return Err(format!(
                "assembled {total} bytes but the server reported {expected}"
            ));
        }
    }
    std::fs::rename(crate::paths::for_io(&tmp), crate::paths::for_io(final_path))
        .map_err(|e| e.to_string())?;
    // remove parts after a successful assembly
    for p in parts {
        std::fs::remove_file(p).ok();
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_concatenate_in_order_and_parts_are_removed() {
        let d = std::env::temp_dir().join(format!("a72-asm-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        let p1 = d.join("f.a72s0");
        let p2 = d.join("f.a72s1");
        std::fs::write(&p1, b"AFRA").unwrap();
        std::fs::write(&p2, b"IM72").unwrap();
        let out = d.join("f.bin");
        let n = assemble(&[p1.clone(), p2.clone()], &out, Some(8)).unwrap();
        assert_eq!(n, 8);
        assert_eq!(std::fs::read(&out).unwrap(), b"AFRAIM72");
        assert!(!p1.exists() && !p2.exists());
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn a_size_mismatch_is_refused_and_the_tmp_is_cleaned() {
        let d = std::env::temp_dir().join(format!("a72-asm2-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        let p1 = d.join("x.a72s0");
        std::fs::write(&p1, b"abc").unwrap();
        let out = d.join("x.bin");
        assert!(assemble(&[p1], &out, Some(9)).is_err());
        assert!(!out.with_extension("a72tmp").exists());
        std::fs::remove_dir_all(d).ok();
    }
}
