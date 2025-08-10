use crate::models::CardSuggestion;
use crate::ygopro::YgoProApiClient;

pub struct CardApi {
    ygopro_client: YgoProApiClient,
}

impl CardApi {
    pub fn new() -> Self {
        Self {
            ygopro_client: YgoProApiClient::new(),
        }
    }

    pub async fn search_cards(&self, query: &str) -> Result<Vec<CardSuggestion>, String> {
        let cards = self.ygopro_client.search_cards(query).await?;

        let suggestions = cards
            .into_iter()
            .map(|card| CardSuggestion {
                name: card.name,
                id: Some(card.id),
                image_url: card
                    .card_images
                    .first()
                    .map(|img| img.image_url_small.clone()),
            })
            .collect();

        Ok(suggestions)
    }

    pub async fn validate_card_name(&self, card_name: &str) -> Result<bool, String> {
        let results = self.search_cards(card_name).await?;
        Ok(!results.is_empty())
    }
}
