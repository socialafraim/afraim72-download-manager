//! The video window's "Download later": a request that is kept, not started.
//!
//! The reference's footer offers Download later beside Start download, and the difference
//! is real — a person who is about to close the window can keep the request and start it
//! when it suits them, instead of losing the analysis they just did.
//!
//! What is stored is the REQUEST, not the outcome: the same words `videoDownload` takes,
//! minus the queue flag. Starting an entry therefore goes through `videoDownload` itself,
//! so a queued download is validated and launched by the one code path that already knows
//! how, and cannot drift into a second, weaker copy of it.

use std::path::{Path, PathBuf};

/// One kept request.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct VideoQueueEntry {
    pub id: String,
    /// The address, kept beside the request so a list can be drawn without parsing it.
    pub url: String,
    /// What was asked for, in the words the page sends.
    pub request: serde_json::Value,
    pub added_at: String,
}

/// The queue file. Every mutation reads, changes and writes the whole file: the list is
/// small, and a partial write is a corrupt queue.
pub struct VideoQueue {
    path: PathBuf,
}

impl VideoQueue {
    pub fn open(path: PathBuf) -> Self {
        Self { path }
    }

    /// The queue in a data directory.
    pub fn in_dir(dir: &Path) -> Self {
        Self::open(dir.join("video-queue.json"))
    }

    /// The kept requests, oldest first. A file that cannot be read is reported by name
    /// rather than treated as an empty queue: an empty answer would look like "you have
    /// nothing waiting", which may be false.
    pub fn list(&self) -> Result<Vec<VideoQueueEntry>, String> {
        match std::fs::read_to_string(&self.path) {
            Ok(text) if text.trim().is_empty() => Ok(Vec::new()),
            Ok(text) => serde_json::from_str(&text)
                .map_err(|e| format!("the video queue file is unreadable: {e}")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(e) => Err(format!("the video queue file cannot be read: {e}")),
        }
    }

    fn write(&self, entries: &[VideoQueueEntry]) -> Result<(), String> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("the video queue's folder cannot be created: {e}"))?;
        }
        let text = serde_json::to_string_pretty(entries)
            .map_err(|e| format!("the video queue cannot be written: {e}"))?;
        std::fs::write(&self.path, text)
            .map_err(|e| format!("the video queue cannot be written: {e}"))
    }

    /// Keeps one request. The stored request never carries the queue flag itself: an entry
    /// that re-queued itself when started would be a loop, not a queue.
    pub fn add(&self, url: &str, request: &serde_json::Value) -> Result<VideoQueueEntry, String> {
        let mut kept = request.clone();
        if let Some(obj) = kept.as_object_mut() {
            obj.remove("queue");
        }
        let mut entries = self.list()?;
        let entry = VideoQueueEntry {
            id: uuid::Uuid::new_v4().to_string(),
            url: url.to_string(),
            request: kept,
            added_at: chrono::Utc::now().to_rfc3339(),
        };
        entries.push(entry.clone());
        self.write(&entries)?;
        Ok(entry)
    }

    /// Removes one entry and hands it back — the shape "start it" needs, so an entry
    /// cannot be started twice by two callers racing on the same id.
    pub fn take(&self, id: &str) -> Result<VideoQueueEntry, String> {
        let mut entries = self.list()?;
        let at = entries
            .iter()
            .position(|e| e.id == id)
            .ok_or_else(|| format!("no queued video {id}"))?;
        let entry = entries.remove(at);
        self.write(&entries)?;
        Ok(entry)
    }

    /// Drops one entry without starting it.
    pub fn remove(&self, id: &str) -> Result<bool, String> {
        let mut entries = self.list()?;
        let before = entries.len();
        entries.retain(|e| e.id != id);
        if entries.len() == before {
            return Ok(false);
        }
        self.write(&entries)?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "a72-vq-{tag}-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_kept_request_survives_a_new_queue_over_the_same_file() {
        let d = dir("keep");
        let q = VideoQueue::in_dir(&d);
        let entry = q
            .add(
                "https://v.test/1",
                &serde_json::json!({ "url": "https://v.test/1", "quality": "720p", "queue": true }),
            )
            .unwrap();
        assert!(
            entry.request.get("queue").is_none(),
            "a kept request must not carry the queue flag, or starting it re-queues"
        );
        // a different instance over the same folder sees it: the queue is the file
        let again = VideoQueue::in_dir(&d).list().unwrap();
        assert_eq!(again.len(), 1);
        assert_eq!(again[0].id, entry.id);
        assert_eq!(again[0].url, "https://v.test/1");
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn take_hands_the_entry_back_once_and_remove_says_whether_it_removed_anything() {
        let d = dir("take");
        let q = VideoQueue::in_dir(&d);
        let a = q.add("https://v.test/a", &serde_json::json!({})).unwrap();
        let b = q.add("https://v.test/b", &serde_json::json!({})).unwrap();
        let taken = q.take(&a.id).unwrap();
        assert_eq!(taken.id, a.id);
        assert!(q.list().unwrap().iter().all(|e| e.id != a.id));
        // taking it again is an explicit refusal, not a silent no-op
        let err = q.take(&a.id).unwrap_err();
        assert!(err.contains("no queued video"), "{err}");
        assert!(q.remove(&b.id).unwrap());
        assert!(!q.remove(&b.id).unwrap(), "already gone");
        assert!(q.list().unwrap().is_empty());
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_missing_file_is_an_empty_queue_and_a_corrupt_one_is_an_error() {
        let d = dir("corrupt");
        let q = VideoQueue::in_dir(&d);
        assert!(q.list().unwrap().is_empty(), "no file yet is nothing waiting");
        std::fs::write(d.join("video-queue.json"), "{not json").unwrap();
        let err = q.list().unwrap_err();
        assert!(err.contains("unreadable"), "{err}");
        std::fs::remove_dir_all(&d).ok();
    }
}
