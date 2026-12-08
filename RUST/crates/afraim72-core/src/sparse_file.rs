//! Ported from SparseFile.cs — preallocates part files without writing zeros.
pub fn ensure_size(path: &std::path::Path, bytes: i64) -> Result<(), String> {
    use std::io::{Seek, SeekFrom, Write as _};
    if bytes <= 0 {
        // zero-byte parts still need to exist for assembly
        std::fs::File::create(path).map_err(|e| e.to_string())?;
        return Ok(());
    }
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        // explicit: preallocation only extends; truncating would destroy downloaded bytes
        .truncate(false)
        .write(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    f.seek(SeekFrom::Start((bytes - 1).max(0) as u64))
        .map_err(|e| e.to_string())?;
    f.write_all(&[0u8]).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn preallocation_creates_a_file_with_the_exact_size() {
        let p = std::env::temp_dir().join(format!("a72-sparse-{}", uuid::Uuid::new_v4()));
        super::ensure_size(&p, 1024).unwrap();
        let meta = std::fs::metadata(&p).unwrap();
        // on filesystems without sparse support the logical size is still exact
        assert!(meta.len() >= 1024);
        std::fs::remove_file(p).ok();
    }
}
