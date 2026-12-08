//! Ported from CrashReports.cs — crash report files under <data>/crash/.

use std::path::{Path, PathBuf};

pub fn report(kind: &str, detail: &str, data_dir: &Path) -> PathBuf {
    let dir = data_dir.join("crash");
    std::fs::create_dir_all(&dir).ok();
    let ts = chrono::Utc::now().format("%Y%m%d-%H%M%S%3f");
    let unique = uuid::Uuid::new_v4().simple();
    let path = dir.join(format!("crash-{ts}-{unique}.txt"));
    let body = format!(
        "AFRAIM72 crash report\nwhen: {}\nkind: {}\ndetail: {}\nversion: {}\n",
        chrono::Utc::now().to_rfc3339(),
        kind,
        detail,
        env!("CARGO_PKG_VERSION")
    );
    std::fs::write(&path, body).ok();
    path
}

pub fn list_reports(data_dir: &Path) -> Vec<PathBuf> {
    let dir = data_dir.join("crash");
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).collect())
        .unwrap_or_default();
    out.sort();
    out
}

pub fn prune(data_dir: &Path, keep: usize) -> usize {
    let reports = list_reports(data_dir);
    if reports.len() <= keep {
        return 0;
    }
    let mut removed = 0;
    let to_remove: Vec<PathBuf> = reports
        .iter()
        .take(reports.len().saturating_sub(keep))
        .cloned()
        .collect();
    for p in to_remove {
        if std::fs::remove_file(p).is_ok() {
            removed += 1;
        }
    }
    removed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_writes_and_prunes() {
        let d = std::env::temp_dir().join(format!("a72-crash-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        for _ in 0..5 {
            report("panic", "test", &d);
        }
        assert_eq!(list_reports(&d).len(), 5);
        assert_eq!(prune(&d, 2), 3);
        assert_eq!(list_reports(&d).len(), 2);
        std::fs::remove_dir_all(d).ok();
    }
}
