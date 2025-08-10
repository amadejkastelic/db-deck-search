use super::api_client::DuelingBookApiClient;
use crate::cache::DeckCache;
use crate::models::{Card, DeckApiResponse, DeckMatch, SearchMessage};
use log::{debug, info, warn};
use std::sync::mpsc;
use std::time::Duration;

pub struct DeckSearcher {
    cache: DeckCache,
    api_client: DuelingBookApiClient,
}

impl DeckSearcher {
    pub fn new() -> Result<Self, String> {
        let cache = DeckCache::new().map_err(|e| format!("Failed to initialize cache: {}", e))?;
        let api_client = DuelingBookApiClient::new();

        Ok(Self { cache, api_client })
    }

    pub async fn search_decks(
        &mut self,
        cards: Vec<String>,
        start_id: u32,
        max_decks: u32,
        sender: mpsc::Sender<SearchMessage>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        // Token pool will generate tokens on demand, no need to check upfront

        let mut current_id = start_id;
        let mut scanned_count = 0;
        let mut found_count = 0;

        while scanned_count < max_decks {
            // Check cache first
            let deck_data = if let Ok(Some(cached_data)) = self.cache.get(current_id) {
                info!("Using cached data for deck {}", current_id);
                cached_data
            } else {
                // Not cached - fetch from API
                info!("Fetching deck {} from API", current_id);
                match self.fetch_deck_data(current_id).await {
                    Some(data) => data,
                    None => {
                        scanned_count += 1;
                        current_id -= 1;
                        let _ = sender.send(SearchMessage::Progress(scanned_count, found_count));
                        // No delay needed for failed requests, move to next deck immediately
                        continue;
                    }
                }
            };

            // Update counters first
            scanned_count += 1;
            current_id -= 1;

            if self.contains_cards(&deck_data, &cards) {
                let deck_match = DeckMatch {
                    deck_id: current_id + 1, // Adjust since we already decremented
                    url: format!("https://www.duelingbook.com/deck?id={}", current_id + 1),
                    deck_name: self.extract_deck_name(&deck_data),
                    matched_cards: self.get_matched_cards(&deck_data, &cards),
                };

                found_count += 1;
                let _ = sender.send(SearchMessage::Match(deck_match));
            }

            // Always send progress update after processing each deck
            let _ = sender.send(SearchMessage::Progress(scanned_count, found_count));
        }

        let _ = sender.send(SearchMessage::Complete);
        Ok(())
    }

    async fn fetch_deck_data(&mut self, deck_id: u32) -> Option<DeckApiResponse> {
        const MAX_RETRIES: u32 = 10;

        for attempt in 1..=MAX_RETRIES {
            match self.api_client.load_deck(deck_id).await {
                Ok(data) => {
                    let _ = self.cache.insert(deck_id, &data);
                    info!(
                        "Cached successful response for deck {} (attempt {})",
                        deck_id, attempt
                    );
                    return Some(data);
                }
                Err(api_error) => {
                    debug!(
                        "API request failed for deck {} (attempt {}): {}",
                        deck_id, attempt, api_error
                    );

                    // Cache "deck does not exist" errors to avoid future API calls
                    if api_error.to_lowercase().contains("does not exist") {
                        let error_response = DeckApiResponse::Error {
                            message: api_error.clone(),
                            action: "Error".to_string(),
                        };
                        let _ = self.cache.insert(deck_id, &error_response);
                        info!("Cached 'does not exist' response for deck {}", deck_id);
                        return Some(error_response);
                    }

                    if attempt < MAX_RETRIES {
                        debug!(
                            "Retrying deck {} in 3 seconds (attempt {} of {})",
                            deck_id, attempt, MAX_RETRIES
                        );
                        tokio::time::sleep(Duration::from_secs(3)).await;
                    } else {
                        warn!(
                            "Failed to fetch deck {} after {} attempts, giving up",
                            deck_id, MAX_RETRIES
                        );
                    }
                }
            }
        }

        None
    }

    fn contains_cards(&self, deck_data: &DeckApiResponse, target_cards: &[String]) -> bool {
        match deck_data {
            DeckApiResponse::Success {
                main, side, extra, ..
            } => {
                let all_cards: Vec<&Card> =
                    main.iter().chain(side.iter()).chain(extra.iter()).collect();

                target_cards.iter().any(|target_card| {
                    let target_lower = target_card.to_lowercase();
                    all_cards.iter().any(|card| {
                        card.name.to_lowercase().contains(&target_lower)
                            || card.treated_as.to_lowercase().contains(&target_lower)
                            || card.effect.to_lowercase().contains(&target_lower)
                    })
                })
            }
            DeckApiResponse::Error { .. } => false,
        }
    }

    fn extract_deck_name(&self, deck_data: &DeckApiResponse) -> Option<String> {
        match deck_data {
            DeckApiResponse::Success { name, .. } => {
                if !name.is_empty() {
                    Some(name.clone())
                } else {
                    None
                }
            }
            DeckApiResponse::Error { .. } => None,
        }
    }

    fn get_matched_cards(
        &self,
        deck_data: &DeckApiResponse,
        target_cards: &[String],
    ) -> Vec<String> {
        match deck_data {
            DeckApiResponse::Success {
                main, side, extra, ..
            } => {
                let all_cards: Vec<&Card> =
                    main.iter().chain(side.iter()).chain(extra.iter()).collect();

                let mut matched = Vec::new();

                for target_card in target_cards {
                    let target_lower = target_card.to_lowercase();
                    for card in &all_cards {
                        if card.name.to_lowercase().contains(&target_lower)
                            || card.treated_as.to_lowercase().contains(&target_lower)
                        {
                            if !matched.contains(&card.name) {
                                matched.push(card.name.clone());
                            }
                        }
                    }
                }

                matched
            }
            DeckApiResponse::Error { .. } => Vec::new(),
        }
    }
}
