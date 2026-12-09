//! Ported from EngineSync.cs — recurring download jobs persisted to sync.json.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::Path;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncJob {
    pub id: Uuid,
    pub url: String,
    pub folder: String,
    pub interval_hours: i64,
    pub last_run: Option<DateTime<Utc>>,
    pub enabled: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SyncManager {
    pub jobs: Vec<SyncJob>,
}

impl SyncManager {
    pub fn load(data_dir: &Path) -> Self {
        std::fs::read_to_string(data_dir.join("sync.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }
    pub fn save(&self, data_dir: &Path) -> Result<(), String> {
        let path = data_dir.join("sync.json");
        let tmp = data_dir.join("sync.json.tmp");
        std::fs::write(
            &tmp,
            serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
    }
    pub fn add_job(&mut self, url: &str, folder: &str, interval_hours: i64) -> Uuid {
        let job = SyncJob {
            id: Uuid::new_v4(),
            url: url.into(),
            folder: folder.into(),
            interval_hours,
            last_run: None,
            enabled: true,
        };
        let id = job.id;
        self.jobs.push(job);
        id
    }
    pub fn remove_job(&mut self, id: Uuid) -> bool {
        let before = self.jobs.len();
        self.jobs.retain(|j| j.id != id);
        self.jobs.len() != before
    }
    /// Jobs whose interval has elapsed (or never ran) and are enabled.
    pub fn due_jobs(&self, now: DateTime<Utc>) -> Vec<&SyncJob> {
        self.jobs
            .iter()
            .filter(|j| {
                if !j.enabled {
                    return false;
                }
                match j.last_run {
                    None => true,
                    Some(last) => {
                        let elapsed = (now - last).num_hours();
                        elapsed >= j.interval_hours
                    }
                }
            })
            .collect()
    }
    pub fn mark_run(&mut self, id: Uuid, now: DateTime<Utc>) {
        if let Some(j) = self.jobs.iter_mut().find(|j| j.id == id) {
            j.last_run = Some(now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sync_jobs_roundtrip_and_due_semantics() {
        let d = std::env::temp_dir().join(format!("a72-sync-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        let mut m = SyncManager::load(&d);
        let id = m.add_job("https://x.test/daily.zip", "", 24);
        assert_eq!(m.due_jobs(Utc::now()).len(), 1, "never-run job is due");
        m.mark_run(id, Utc::now());
        assert_eq!(m.due_jobs(Utc::now()).len(), 0, "just-run job is not due");
        m.save(&d).unwrap();
        let m2 = SyncManager::load(&d);
        assert_eq!(m2.jobs.len(), 1);
        assert!(m2.jobs[0].last_run.is_some());
        assert!(m.remove_job(id));
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn disabled_jobs_never_become_due() {
        let mut m = SyncManager::default();
        let id = m.add_job("https://x.test/f", "", 1);
        m.jobs[0].enabled = false;
        let _ = id;
        assert!(m.due_jobs(Utc::now()).is_empty());
    }
}
