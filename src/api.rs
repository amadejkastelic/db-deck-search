use crate::models::CardSuggestion;
use reqwest;

pub struct CardApi {
    client: reqwest::Client,
}

impl CardApi {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::new(),
        }
    }

    // Placeholder for card autocomplete API - need API docs to implement
    pub async fn search_cards(&self, query: &str) -> Result<Vec<CardSuggestion>, String> {
        // TODO: Implement once API docs are provided
        // For now, return empty results
        Ok(vec![])
    }

    // Helper to validate card names against API
    pub async fn validate_card_name(&self, card_name: &str) -> Result<bool, String> {
        // TODO: Implement card validation
        // For now, assume all card names are valid
        Ok(true)
    }
}
