use crate::models::DeckApiResponse;
use log::{debug, error, warn};
use reqwest;
use std::collections::HashMap;

pub struct DuelingBookApiClient {
    client: reqwest::Client,
}

impl DuelingBookApiClient {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::new(),
        }
    }

    pub async fn load_deck(&self, deck_id: u32) -> Result<DeckApiResponse, String> {
        let mut params = HashMap::new();
        params.insert("id", deck_id.to_string());
        params.insert("master", "NaN".to_string());
        params.insert("user_id", "NaN".to_string());
        params.insert("duel_id", "NaN".to_string());
        params.insert("player", "false".to_string());
        params.insert("secret", "false".to_string());

        debug!("Sending simple API request to deck {}", deck_id);

        let response = self
            .client
            .post("https://www.duelingbook.com/php-scripts/load-deck.php")
            .header("Content-Type", "application/x-www-form-urlencoded")
            .header(
                "User-Agent",
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36",
            )
            .form(&params)
            .send()
            .await
            .map_err(|e| format!("HTTP request failed: {}", e))?;

        // First get the raw response text for debugging
        let response_text = response
            .text()
            .await
            .map_err(|e| format!("Failed to get response text: {}", e))?;

        // Try to parse as JSON
        let parsed_response =
            serde_json::from_str::<DeckApiResponse>(&response_text).map_err(|e| {
                error!("JSON parse error: {}", e);
                debug!(
                    "Response text (first 1000 chars): {}",
                    &response_text[..std::cmp::min(1000, response_text.len())]
                );
                format!("JSON parse failed: {}", e)
            })?;

        match parsed_response {
            DeckApiResponse::Success { .. } => Ok(parsed_response),
            DeckApiResponse::Error { message, .. } => {
                debug!("Raw API error message: '{}'", message);

                // Log token-related errors as ERROR level for visibility
                if message.to_lowercase().contains("invalid")
                    && message.to_lowercase().contains("token")
                {
                    error!("INVALID TOKEN ERROR: {}", message);
                } else if message.to_lowercase().contains("token") {
                    warn!("TOKEN-RELATED ERROR: {}", message);
                } else {
                    debug!("API error: {}", message);
                }

                Err(format!("API Error: {}", message))
            }
        }
    }
}
