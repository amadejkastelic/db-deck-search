use crate::models::DeckApiResponse;
use log::{debug, warn};
use rusqlite::{Connection, Result};
use serde_json;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct DeckCache {
    conn: Connection,
}

impl DeckCache {
    pub fn new() -> Result<Self> {
        let conn = Connection::open("deck_cache.db")?;

        // Create table if it doesn't exist
        conn.execute(
            "CREATE TABLE IF NOT EXISTS deck_cache (
                deck_id INTEGER PRIMARY KEY,
                deck_data TEXT NOT NULL,
                timestamp INTEGER NOT NULL
            )",
            [],
        )?;

        // Create index on timestamp for efficient cleanup
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_timestamp ON deck_cache(timestamp)",
            [],
        )?;

        Ok(Self { conn })
    }

    pub fn get(&self, deck_id: u32) -> Result<Option<DeckApiResponse>> {
        let mut stmt = self
            .conn
            .prepare("SELECT deck_data FROM deck_cache WHERE deck_id = ?1")?;

        let mut rows = stmt.query_map([deck_id], |row| {
            let data_str: String = row.get(0)?;
            Ok(data_str)
        })?;

        if let Some(row) = rows.next() {
            let data_str = row?;
            match serde_json::from_str::<DeckApiResponse>(&data_str) {
                Ok(deck_response) => Ok(Some(deck_response)),
                Err(e) => {
                    // Log deserialization errors and delete corrupted entry
                    warn!("Cache deserialization failed for deck {}: {}", deck_id, e);
                    debug!(
                        "Corrupted JSON data (first 200 chars): {}",
                        &data_str[..std::cmp::min(200, data_str.len())]
                    );
                    // Delete the corrupted entry
                    let _ = self
                        .conn
                        .execute("DELETE FROM deck_cache WHERE deck_id = ?1", [deck_id]);
                    Ok(None)
                }
            }
        } else {
            Ok(None)
        }
    }

    pub fn insert(&self, deck_id: u32, deck_data: &DeckApiResponse) -> Result<()> {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;

        let data_str = serde_json::to_string(deck_data).unwrap();

        self.conn.execute(
            "INSERT OR REPLACE INTO deck_cache (deck_id, deck_data, timestamp) VALUES (?1, ?2, ?3)",
            [deck_id.to_string(), data_str, timestamp.to_string()],
        )?;

        Ok(())
    }

    pub fn is_cached(&self, deck_id: u32) -> bool {
        match self
            .conn
            .prepare("SELECT 1 FROM deck_cache WHERE deck_id = ?1")
        {
            Ok(mut stmt) => stmt.exists([deck_id]).unwrap_or(false),
            Err(_) => {
                warn!("Database error checking cache for deck {}", deck_id);
                false
            }
        }
    }

    pub fn clear_old_entries(&self, max_age_days: u64) -> Result<usize> {
        let current_time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;

        let max_age_seconds = (max_age_days * 24 * 60 * 60) as i64;
        let cutoff_time = current_time - max_age_seconds;

        let deleted = self
            .conn
            .execute("DELETE FROM deck_cache WHERE timestamp < ?1", [cutoff_time])?;

        Ok(deleted)
    }

    pub fn get_cache_stats(&self) -> Result<(usize, i64, i64)> {
        let mut stmt = self
            .conn
            .prepare("SELECT COUNT(*), MIN(timestamp), MAX(timestamp) FROM deck_cache")?;

        let (count, min_ts, max_ts) = stmt.query_row([], |row| {
            Ok((
                row.get::<_, i64>(0)? as usize,
                row.get::<_, Option<i64>>(1)?.unwrap_or(0),
                row.get::<_, Option<i64>>(2)?.unwrap_or(0),
            ))
        })?;

        Ok((count, min_ts, max_ts))
    }

    pub fn vacuum(&self) -> Result<()> {
        self.conn.execute("VACUUM", [])?;
        Ok(())
    }
}
