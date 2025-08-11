use log::{debug, warn};
use reqwest;
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct YgoProResponse {
    pub data: Option<Vec<CardInfo>>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct CardInfo {
    pub id: u32,
    pub name: String,
    pub card_images: Vec<CardImage>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct CardImage {
    pub id: u32,
    pub image_url: String,
    pub image_url_small: String,
}

#[derive(Clone)]
pub struct YgoProApiClient {
    client: reqwest::Client,
    base_url: String,
}

impl YgoProApiClient {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::new(),
            base_url: "https://db.ygoprodeck.com/api/v7".to_string(),
        }
    }

    pub async fn search_cards(&self, query: &str) -> Result<Vec<CardInfo>, String> {
        if query.trim().is_empty() {
            return Ok(vec![]);
        }

        let url = format!(
            "{}/cardinfo.php?fname={}&sort=name",
            self.base_url,
            urlencoding::encode(query)
        );

        debug!("Searching YGOPro API with query: {}", query);

        match self.client.get(&url).send().await {
            Ok(response) => {
                if response.status().is_success() {
                    match response.json::<YgoProResponse>().await {
                        Ok(api_response) => {
                            let cards = api_response.data.unwrap_or_default();
                            debug!("Found {} cards for query: {}", cards.len(), query);
                            Ok(cards.into_iter().take(5).collect()) // Limit to first 5 results
                        }
                        Err(e) => {
                            warn!("Failed to parse YGOPro API response: {}", e);
                            Err(format!("Failed to parse response: {}", e))
                        }
                    }
                } else {
                    warn!(
                        "YGOPro API request failed with status: {}",
                        response.status()
                    );
                    Ok(vec![]) // Return empty results for non-success status
                }
            }
            Err(e) => {
                warn!("YGOPro API request failed: {}", e);
                Err(format!("Request failed: {}", e))
            }
        }
    }
}
