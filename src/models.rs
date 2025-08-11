use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeckMatch {
    pub deck_id: u32,
    pub url: String,
    pub deck_name: Option<String>,
    pub matched_cards: Vec<String>,
}

#[derive(Debug)]
pub enum SearchMessage {
    Progress(u32, u32), // (scanned, found)
    Match(DeckMatch),
    Error(String),
    Complete,
}

#[derive(Debug)]
pub enum CardSuggestionMessage {
    Suggestions(usize, Vec<CardSuggestion>), // input_index, suggestions
    Error(String),
}

#[derive(Debug)]
pub enum ImageMessage {
    ImageLoaded(String, Vec<u8>), // url, image_bytes
    ImageError(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CardSuggestion {
    pub name: String,
    pub id: Option<u32>,
    pub image_url: Option<String>,
}

// API Response structs
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum DeckApiResponse {
    Success {
        action: String,
        id: u32,
        name: String,
        main: Vec<Card>,
        side: Vec<Card>,
        extra: Vec<Card>,
        legality: String,
        tcg: String,
        ocg: String,
        links: String,
        #[serde(flatten)]
        extra_fields: std::collections::HashMap<String, serde_json::Value>,
    },
    Error {
        action: String,
        message: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Card {
    pub id: u32,
    pub name: String,
    pub treated_as: String,
    pub effect: String,
    pub pendulum_effect: String,
    pub card_type: String,
    pub monster_color: String,
    pub is_effect: u32,
    #[serde(rename = "type")]
    pub card_subtype: String,
    pub attribute: String,
    pub level: u32,
    pub ability: String,
    pub flip: u32,
    pub pendulum: u32,
    pub scale: u32,
    pub arrows: String,
    pub atk: String,
    pub def: String,
    pub tcg_limit: u32,
    pub ocg_limit: u32,
    pub serial_number: String,
    pub tcg: u32,
    pub ocg: u32,
    pub rush: u32,
    pub pic: String,
    pub hidden: u32,
    #[serde(default)]
    pub custom: u32,
    #[serde(default)]
    pub username: String,
    pub date: Option<String>,
    pub ocg_date: Option<String>,
    pub updated: Option<String>,
}
