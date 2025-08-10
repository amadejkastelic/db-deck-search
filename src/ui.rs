use crate::api::CardApi;
use crate::duelingbook::DeckSearcher;
use crate::models::{CardSuggestion, DeckMatch, SearchMessage};
use eframe::egui;
use log::info;
use std::sync::mpsc;
use std::thread;
use tokio;

pub struct DeckSearchApp {
    // Card input with autocomplete
    card_inputs: Vec<String>,
    current_card_input: String,
    card_suggestions: Vec<CardSuggestion>,
    show_suggestions: bool,

    // Search parameters
    start_id: String,
    max_decks: String,

    // Search state
    is_searching: bool,
    search_results: Vec<DeckMatch>,
    progress_scanned: u32,
    progress_found: u32,
    status_message: String,

    // Communication with search thread
    search_receiver: Option<mpsc::Receiver<SearchMessage>>,

    // Card API for autocomplete
    card_api: CardApi,

    // Token initialization
    tokens_initialized: bool,
}

impl Default for DeckSearchApp {
    fn default() -> Self {
        Self {
            card_inputs: vec!["".to_string()],
            current_card_input: String::new(),
            card_suggestions: Vec::new(),
            show_suggestions: false,

            start_id: "18308035".to_string(),
            max_decks: "100".to_string(),

            is_searching: false,
            search_results: Vec::new(),
            progress_scanned: 0,
            progress_found: 0,
            status_message: "Ready".to_string(),

            search_receiver: None,
            card_api: CardApi::new(),
            tokens_initialized: false,
        }
    }
}

impl eframe::App for DeckSearchApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Initialize app on first run
        if !self.tokens_initialized {
            info!("Application ready");
            self.tokens_initialized = true;
            self.status_message = "Ready".to_string();
        }

        // Check for messages from search thread
        if let Some(receiver) = &self.search_receiver {
            while let Ok(message) = receiver.try_recv() {
                match message {
                    SearchMessage::Progress(scanned, found) => {
                        self.progress_scanned = scanned;
                        self.progress_found = found;
                        self.status_message = format!(
                            "Scanning... {}/{} decks, {} matches found",
                            scanned,
                            self.max_decks.parse::<u32>().unwrap_or(0),
                            found
                        );
                    }
                    SearchMessage::Match(deck_match) => {
                        self.search_results.push(deck_match);
                    }
                    SearchMessage::Error(error) => {
                        self.status_message = format!("Error: {}", error);
                        self.is_searching = false;
                    }
                    SearchMessage::Complete => {
                        self.status_message = format!(
                            "Search complete! Found {} matches",
                            self.search_results.len()
                        );
                        self.is_searching = false;
                    }
                }
            }
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("DuelingBook Deck Search");
            ui.separator();

            // Card inputs section
            ui.heading("Cards to Search For:");

            let mut cards_to_remove = Vec::new();
            let card_count = self.card_inputs.len();
            for (index, card_input) in self.card_inputs.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(format!("Card {}:", index + 1));
                    ui.text_edit_singleline(card_input);

                    if card_count > 1 && ui.button("❌").clicked() {
                        cards_to_remove.push(index);
                    }
                });
            }

            // Remove cards marked for removal
            for &index in cards_to_remove.iter().rev() {
                self.card_inputs.remove(index);
            }

            ui.horizontal(|ui| {
                if ui.button("➕ Add Card").clicked() {
                    self.card_inputs.push(String::new());
                }

                if ui.button("🔄 Clear All").clicked() {
                    self.card_inputs = vec!["".to_string()];
                }
            });

            ui.separator();

            // Search parameters
            egui::Grid::new("search_grid")
                .num_columns(2)
                .spacing([40.0, 4.0])
                .show(ui, |ui| {
                    ui.label("Start Deck ID:");
                    ui.text_edit_singleline(&mut self.start_id);
                    ui.end_row();

                    ui.label("Max Decks to Scan:");
                    ui.text_edit_singleline(&mut self.max_decks);
                    ui.end_row();
                });

            ui.separator();

            // Search controls
            ui.horizontal(|ui| {
                if ui.button("🔍 Start Search").clicked() && !self.is_searching {
                    self.start_search();
                }

                if self.is_searching && ui.button("⏹ Stop Search").clicked() {
                    self.is_searching = false;
                    self.search_receiver = None;
                    self.status_message = "Search stopped".to_string();
                }
            });

            ui.label(&self.status_message);

            if self.is_searching || self.progress_scanned > 0 {
                let progress = if let Ok(max) = self.max_decks.parse::<u32>() {
                    if max > 0 {
                        self.progress_scanned as f32 / max as f32
                    } else {
                        0.0
                    }
                } else {
                    0.0
                };
                ui.add(egui::ProgressBar::new(progress).show_percentage());
            }

            ui.separator();

            // Results
            if !self.search_results.is_empty() {
                ui.heading(format!("Results ({})", self.search_results.len()));

                egui::ScrollArea::vertical().show(ui, |ui| {
                    for result in &self.search_results {
                        ui.group(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(format!("Deck {}", result.deck_id));
                                if let Some(name) = &result.deck_name {
                                    ui.label(format!("- {}", name));
                                }
                            });

                            ui.horizontal(|ui| {
                                if ui.link(&result.url).clicked() {
                                    let _ = webbrowser::open(&result.url);
                                }

                                if ui.button("📋 Copy URL").clicked() {
                                    ui.ctx().copy_text(result.url.clone());
                                }
                            });

                            ui.label(format!(
                                "Matched cards: {}",
                                result.matched_cards.join(", ")
                            ));
                        });
                    }
                });
            }
        });

        // Request repaint if searching to update progress
        if self.is_searching {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
}

impl DeckSearchApp {
    fn start_search(&mut self) {
        let cards: Vec<String> = self
            .card_inputs
            .iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

        if cards.is_empty() {
            self.status_message = "Please enter at least one card name".to_string();
            return;
        }

        let start_id = match self.start_id.parse::<u32>() {
            Ok(id) => id,
            Err(_) => {
                self.status_message = "Invalid start ID".to_string();
                return;
            }
        };

        let max_decks = match self.max_decks.parse::<u32>() {
            Ok(max) => max,
            Err(_) => {
                self.status_message = "Invalid max decks number".to_string();
                return;
            }
        };

        // Clear previous results
        self.search_results.clear();
        self.progress_scanned = 0;
        self.progress_found = 0;
        self.is_searching = true;
        self.status_message = "Starting search...".to_string();

        // Create channel for communication
        let (sender, receiver) = mpsc::channel();
        self.search_receiver = Some(receiver);

        // Start search in background thread
        thread::spawn(move || {
            let rt = tokio::runtime::Runtime::new().unwrap();
            rt.block_on(async {
                match DeckSearcher::new() {
                    Ok(mut searcher) => {
                        if let Err(e) = searcher
                            .search_decks(cards, start_id, max_decks, sender)
                            .await
                        {
                            println!("Search error: {}", e);
                        }
                    }
                    Err(e) => {
                        let _ = sender.send(SearchMessage::Error(format!(
                            "Failed to initialize searcher: {}",
                            e
                        )));
                    }
                }
            });
        });
    }
}
