use crate::duelingbook::DeckSearcher;
use crate::models::{
    CardSuggestion, CardSuggestionMessage, DeckMatch, ImageMessage, SearchMessage,
};
use crate::ygopro::YgoProApiClient;
use eframe::egui;
use log::{debug, info};
use std::collections::HashMap;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

pub struct DeckSearchApp {
    // Card input with autocomplete
    card_inputs: Vec<String>,
    card_suggestions: Vec<CardSuggestion>,
    show_suggestions: bool,
    suggestion_for_input: Option<usize>, // Which input index the suggestions are for

    // Debouncing for card search
    last_search_time: Option<Instant>,
    pending_search: Option<(usize, String)>, // (input_index, query)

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

    // Communication with card suggestion thread
    suggestion_receiver: Option<mpsc::Receiver<CardSuggestionMessage>>,

    // Communication with image loading thread
    image_receiver: Option<mpsc::Receiver<ImageMessage>>,
    image_sender: Option<mpsc::Sender<String>>, // Send URLs to load

    // Card API for autocomplete
    card_api: YgoProApiClient,

    // Image cache for card images
    image_cache: HashMap<String, egui::TextureHandle>,

    // Token initialization
    tokens_initialized: bool,
}

impl Default for DeckSearchApp {
    fn default() -> Self {
        Self {
            card_inputs: vec!["".to_string()],
            card_suggestions: Vec::new(),
            show_suggestions: false,
            suggestion_for_input: None,
            last_search_time: None,
            pending_search: None,

            start_id: "18308035".to_string(),
            max_decks: "100".to_string(),

            is_searching: false,
            search_results: Vec::new(),
            progress_scanned: 0,
            progress_found: 0,
            status_message: "Ready".to_string(),

            search_receiver: None,
            suggestion_receiver: None,
            image_receiver: None,
            image_sender: None,
            card_api: YgoProApiClient::new(),
            image_cache: HashMap::new(),
            tokens_initialized: false,
        }
    }
}

impl eframe::App for DeckSearchApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Initialize app on first run
        if !self.tokens_initialized {
            info!("Application ready");
            self.setup_image_loader();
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

        // Handle debounced card search
        if let Some((input_index, query)) = &self.pending_search {
            if let Some(last_time) = self.last_search_time {
                if last_time.elapsed() >= Duration::from_millis(20) {
                    self.execute_card_search(*input_index, query.clone());
                    self.pending_search = None;
                    self.last_search_time = None;
                } else {
                    // Request repaint to check again soon
                    ctx.request_repaint_after(Duration::from_millis(50));
                }
            }
        }

        // Check for messages from card suggestion thread
        let mut images_to_load = Vec::new();
        if let Some(receiver) = &self.suggestion_receiver {
            while let Ok(message) = receiver.try_recv() {
                match message {
                    CardSuggestionMessage::Suggestions(input_index, suggestions) => {
                        self.card_suggestions = suggestions;
                        self.suggestion_for_input = Some(input_index);
                        self.show_suggestions = true;

                        // Collect image URLs to load after the borrow ends
                        for suggestion in &self.card_suggestions {
                            if let Some(image_url) = &suggestion.image_url {
                                images_to_load.push(image_url.clone());
                            }
                        }
                    }
                    CardSuggestionMessage::Error(error) => {
                        debug!("Card suggestion error: {}", error);
                    }
                }
            }
        }

        // Load images after the borrow ends
        for image_url in images_to_load {
            if let Some(sender) = &self.image_sender {
                let _ = sender.send(image_url);
            }
        }

        // Check for messages from image loading thread
        if let Some(receiver) = &self.image_receiver {
            while let Ok(message) = receiver.try_recv() {
                match message {
                    ImageMessage::ImageLoaded(url, bytes) => {
                        // Try to decode the image bytes
                        match image::load_from_memory(&bytes) {
                            Ok(img) => {
                                let rgba_img = img.to_rgba8();
                                let (width, height) = rgba_img.dimensions();
                                let pixels = rgba_img.as_flat_samples();
                                let color_image = egui::ColorImage::from_rgba_unmultiplied(
                                    [width as usize, height as usize],
                                    pixels.as_slice(),
                                );
                                let texture =
                                    ctx.load_texture(&url, color_image, Default::default());
                                debug!("Successfully loaded image: {}", url);
                                self.image_cache.insert(url, texture);
                            }
                            Err(e) => {
                                debug!("Failed to decode image from {}: {}", url, e);
                            }
                        }
                    }
                    ImageMessage::ImageError(error) => {
                        debug!("Image loading error: {}", error);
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
            let mut cards_changed = Vec::new();
            let mut suggestion_selections = Vec::new();

            let card_count = self.card_inputs.len();
            for (index, card_input) in self.card_inputs.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(format!("Card {}:", index + 1));

                    let response = ui.text_edit_singleline(card_input);

                    // Track changes for debounced processing
                    if response.changed() {
                        cards_changed.push((index, card_input.clone()));
                    }

                    // Close suggestions if this input loses focus
                    if response.lost_focus() && self.suggestion_for_input == Some(index) {
                        self.show_suggestions = false;
                        self.suggestion_for_input = None;
                    }

                    if card_count > 1 && ui.button("❌").clicked() {
                        cards_to_remove.push(index);
                    }
                });

                // Show autocomplete dropdown directly below this input
                if self.show_suggestions
                    && self.suggestion_for_input == Some(index)
                    && !self.card_suggestions.is_empty()
                {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.set_max_width(300.0);
                        egui::ScrollArea::vertical()
                            .max_height(200.0)
                            .show(ui, |ui| {
                                for suggestion in &self.card_suggestions.clone() {
                                    ui.horizontal(|ui| {
                                        // Show card image if available
                                        if let Some(image_url) = &suggestion.image_url {
                                            if let Some(texture) = self.image_cache.get(image_url) {
                                                ui.add(
                                                    egui::Image::new(texture)
                                                        .max_size(egui::vec2(40.0, 60.0)),
                                                );
                                            } else {
                                                ui.label("🃏"); // Loading placeholder
                                            }
                                        } else {
                                            ui.label("🃏"); // No image available
                                        }

                                        // Make the card name a clickable button
                                        if ui
                                            .add_sized(
                                                [ui.available_width(), 60.0],
                                                egui::Button::new(&suggestion.name),
                                            )
                                            .clicked()
                                        {
                                            suggestion_selections
                                                .push((index, suggestion.name.clone()));
                                        }
                                    });
                                }
                            });
                    });
                }
            }

            // Process changes with debouncing
            for (index, query) in cards_changed {
                if query.len() >= 2 {
                    self.pending_search = Some((index, query));
                    self.last_search_time = Some(Instant::now());
                } else {
                    // Hide suggestions for queries that are too short
                    self.show_suggestions = false;
                    self.suggestion_for_input = None;
                }
            }

            // Process suggestion selections
            for (index, selected_name) in suggestion_selections {
                self.card_inputs[index] = selected_name;
                self.show_suggestions = false;
                self.suggestion_for_input = None;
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
                            debug!("Search error: {}", e);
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

    fn execute_card_search(&mut self, input_index: usize, query: String) {
        if query.len() < 2 {
            self.show_suggestions = false;
            return;
        }

        // Create a new channel for this card search
        let (sender, receiver) = mpsc::channel::<CardSuggestionMessage>();
        self.suggestion_receiver = Some(receiver);

        let api_client = self.card_api.clone();

        thread::spawn(move || {
            let rt = tokio::runtime::Runtime::new().unwrap();
            let result = rt.block_on(async { api_client.search_cards(&query).await });

            match result {
                Ok(suggestions) => {
                    let card_suggestions: Vec<CardSuggestion> = suggestions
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

                    let _ = sender.send(CardSuggestionMessage::Suggestions(
                        input_index,
                        card_suggestions,
                    ));
                }
                Err(error) => {
                    let _ = sender.send(CardSuggestionMessage::Error(error));
                }
            }
        });
    }

    fn setup_image_loader(&mut self) {
        let (url_sender, url_receiver) = mpsc::channel::<String>();
        let (result_sender, result_receiver) = mpsc::channel::<ImageMessage>();

        self.image_sender = Some(url_sender);
        self.image_receiver = Some(result_receiver);

        // Single persistent thread that handles all image loading
        thread::spawn(move || {
            let rt = tokio::runtime::Runtime::new().unwrap();

            while let Ok(url) = url_receiver.recv() {
                debug!("Loading image from: {}", url);
                let result_sender = result_sender.clone();
                let url_clone = url.clone();

                rt.block_on(async move {
                    match reqwest::get(&url_clone).await {
                        Ok(response) => {
                            if response.status().is_success() {
                                match response.bytes().await {
                                    Ok(bytes) => {
                                        debug!(
                                            "Downloaded {} bytes for image: {}",
                                            bytes.len(),
                                            url_clone
                                        );
                                        let _ = result_sender.send(ImageMessage::ImageLoaded(
                                            url_clone,
                                            bytes.to_vec(),
                                        ));
                                    }
                                    Err(e) => {
                                        debug!("Failed to get bytes from {}: {}", url_clone, e);
                                        let _ = result_sender.send(ImageMessage::ImageError(
                                            format!("Failed to get bytes: {}", e),
                                        ));
                                    }
                                }
                            } else {
                                debug!("HTTP error {} for image: {}", response.status(), url_clone);
                                let _ = result_sender.send(ImageMessage::ImageError(format!(
                                    "HTTP {}",
                                    response.status()
                                )));
                            }
                        }
                        Err(e) => {
                            debug!("Request failed for image {}: {}", url_clone, e);
                            let _ = result_sender
                                .send(ImageMessage::ImageError(format!("Request failed: {}", e)));
                        }
                    }
                });
            }
        });
    }
}
