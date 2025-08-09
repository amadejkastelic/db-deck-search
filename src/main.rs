use eframe::egui;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::mpsc;
use std::thread;
    use std::time::{Duration, Instant};


#[derive(Debug, Clone, Serialize, Deserialize)]
struct DeckMatch {
    deck_id: u32,
    url: String,
    deck_name: Option<String>,
    matched_cards: Vec<String>,
}

#[derive(Debug)]
enum SearchMessage {
    Progress(u32, u32), // (scanned, found)
    Match(DeckMatch),
    Error(String),
    Complete,
}

struct DeckSearchApp {
    cards_input: String,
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
}

impl Default for DeckSearchApp {
    fn default() -> Self {
        Self {
            cards_input: String::new(),
            start_id: "18308035".to_string(),
            max_decks: "100".to_string(),
            
            is_searching: false,
            search_results: Vec::new(),
            progress_scanned: 0,
            progress_found: 0,
            status_message: "Ready".to_string(),
            
            search_receiver: None,
        }
    }
}

impl eframe::App for DeckSearchApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Check for messages from search thread
        if let Some(receiver) = &self.search_receiver {
            while let Ok(message) = receiver.try_recv() {
                match message {
                    SearchMessage::Progress(scanned, found) => {
                        self.progress_scanned = scanned;
                        self.progress_found = found;
                        self.status_message = format!("Scanning... {}/{} decks, {} matches found", scanned, self.max_decks.parse::<u32>().unwrap_or(0), found);
                    }
                    SearchMessage::Match(deck_match) => {
                        self.search_results.push(deck_match);
                    }
                    SearchMessage::Error(error) => {
                        self.status_message = format!("Error: {}", error);
                        self.is_searching = false;
                    }
                    SearchMessage::Complete => {
                        self.status_message = format!("Search complete! Found {} matches", self.search_results.len());
                        self.is_searching = false;
                    }
                }
            }
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("DuelingBook Deck Search");
            ui.separator();

            // Input form
            egui::Grid::new("search_grid")
                .num_columns(2)
                .spacing([40.0, 4.0])
                .show(ui, |ui| {
                    ui.label("Card Names (comma-separated):");
                    ui.text_edit_singleline(&mut self.cards_input);
                    ui.end_row();

                    ui.label("Start Deck ID:");
                    ui.text_edit_singleline(&mut self.start_id);
                    ui.end_row();

                    ui.label("Max Decks to Scan:");
                    ui.text_edit_singleline(&mut self.max_decks);
                    ui.end_row();
                });

            ui.separator();

            // Search button and status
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

            if self.is_searching {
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
                            
                            ui.label(format!("Matched cards: {}", result.matched_cards.join(", ")));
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
        let cards: Vec<String> = self.cards_input
            .split(',')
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
            if let Err(e) = run_deck_search(cards, start_id, max_decks, sender) {
                println!("Search error: {}", e);
            }
        });
    }
}

fn run_deck_search(
    cards: Vec<String>,
    start_id: u32,
    max_decks: u32,
    sender: mpsc::Sender<SearchMessage>,
) -> Result<(), Box<dyn std::error::Error>> {
    let rt = tokio::runtime::Runtime::new()?;
    rt.block_on(async {
        let searcher = DeckSearcher::new();
        let mut current_id = start_id;
        let mut scanned_count = 0;
        let mut found_count = 0;

        // Get initial token
        let mut current_token = match searcher.extract_recaptcha_token(current_id).await {
            Ok(token) => token,
            Err(e) => {
                let _ = sender.send(SearchMessage::Error(e));
                return;
            }
        };

        while scanned_count < max_decks {
            match searcher.post_to_deck_api(current_id, &current_token).await {
                Ok(deck_data) => {
                    if searcher.contains_cards(&deck_data, &cards) {
                        let deck_match = DeckMatch {
                            deck_id: current_id,
                            url: format!("https://www.duelingbook.com/deck?id={}", current_id),
                            deck_name: searcher.extract_deck_name(&deck_data),
                            matched_cards: searcher.get_matched_cards(&deck_data, &cards),
                        };
                        
                        found_count += 1;
                        let _ = sender.send(SearchMessage::Match(deck_match));
                    }

                    scanned_count += 1;
                    current_id -= 1;
                    
                    let _ = sender.send(SearchMessage::Progress(scanned_count, found_count));
                    
                    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                }
                Err(_) => {
                    // Try to refresh token
                    match searcher.extract_recaptcha_token(current_id).await {
                        Ok(new_token) => {
                            current_token = new_token;
                            continue;
                        }
                        Err(e) => {
                            let _ = sender.send(SearchMessage::Error(format!("Failed to refresh token: {}", e)));
                            return;
                        }
                    }
                }
            }
        }

        let _ = sender.send(SearchMessage::Complete);
    });

    Ok(())
}

struct DeckSearcher;

impl DeckSearcher {
    fn new() -> Self {
        Self
    }


async fn extract_recaptcha_token(&self, deck_id: u32) -> Result<String, String> {
    use headless_chrome::{Browser, LaunchOptions};

    let browser = Browser::new(LaunchOptions {
        headless: true,
        ..Default::default()
    }).map_err(|e| format!("Failed to launch browser: {}", e))?;

    let tab = browser.new_tab().map_err(|e| format!("Failed to create tab: {}", e))?;

    let url = format!("https://www.duelingbook.com/deck?id={}", deck_id);
    println!("Navigating to: {}", url);
    tab.navigate_to(&url)
        .map_err(|e| format!("Navigate failed: {}", e))?;
    tab.wait_until_navigated()
        .map_err(|e| format!("Wait for nav failed: {}", e))?;

    // Wait until recaptcha related scripts are loaded
    let start = Instant::now();
    loop {
        let script_check_js = r#"
            (() => {
                for (const s of document.scripts) {
                    if ((s.textContent && s.textContent.includes("sitekey")) ||
                        (s.src && s.src.includes("recaptcha/api.js"))) {
                        return true;
                    }
                }
                return false;
            })();
        "#;
        if let Ok(res) = tab.evaluate(script_check_js, false) {
            if res.value.and_then(|v| v.as_bool()) == Some(true) {
                break;
            }
        }
        if start.elapsed() > Duration::from_secs(10) {
            return Err("Timed out waiting for recaptcha scripts".into());
        }
        std::thread::sleep(Duration::from_millis(250));
    }

    // Then run your sitekey extraction JS here, for example:
    let sitekey_finder = r#"
        (() => {
            for (const s of document.scripts) {
                if (s.textContent && s.textContent.includes("grecaptcha.render") && s.textContent.includes("sitekey")) {
                    const m = s.textContent.match(/['"]sitekey['"]\s*:\s*['"]([A-Za-z0-9\-_]{30,})['"]/);
                    if (m) return m[1];
                }
            }
            return null;
        })();
    "#;

    let sitekey_val = tab.evaluate(sitekey_finder, false)
        .map_err(|e| format!("Sitekey eval failed: {}", e))?
        .value
        .and_then(|v| v.as_str().map(|s| s.to_string()));

    let sitekey = match sitekey_val {
        Some(sk) if !sk.trim().is_empty() => {
            println!("🎯 Found v3 sitekey: {}", sk);
            sk
        }
        _ => return Err("Couldn't find reCAPTCHA v3 sitekey".into()),
    };

    // Proceed to token generation and everything else as before...
    // ...
    Ok(sitekey) // placeholder
}



    async fn post_to_deck_api(&self, deck_id: u32, token: &str) -> Result<serde_json::Value, String> {
        let client = reqwest::Client::new();
        let mut params = HashMap::new();
        params.insert("id", deck_id.to_string());
        params.insert("master", "NaN".to_string());
        params.insert("user_id", "NaN".to_string());
        params.insert("duel_id", "NaN".to_string());
        params.insert("player", "false".to_string());
        params.insert("secret", "false".to_string());
        params.insert("token", token.to_string());
        params.insert("recaptcha_version", "3".to_string());
        params.insert("dtoken", "false".to_string());
        params.insert("pid", "false".to_string());

        let response = client
            .post("https://www.duelingbook.com/php-scripts/load-deck.php")
            .header("Content-Type", "application/x-www-form-urlencoded")
            .header("User-Agent", "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36")
            .form(&params)
            .send()
            .await
            .map_err(|e| format!("HTTP request failed: {}", e))?;

        response.json().await.map_err(|e| format!("JSON parse failed: {}", e))
    }

    fn contains_cards(&self, deck_data: &serde_json::Value, target_cards: &[String]) -> bool {
        let deck_content = deck_data.to_string().to_lowercase();
        target_cards.iter().any(|card| deck_content.contains(&card.to_lowercase()))
    }

    fn extract_deck_name(&self, deck_data: &serde_json::Value) -> Option<String> {
        deck_data.get("name")
            .or_else(|| deck_data.get("deck_name"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
    }

    fn get_matched_cards(&self, deck_data: &serde_json::Value, target_cards: &[String]) -> Vec<String> {
        let deck_content = deck_data.to_string().to_lowercase();
        target_cards.iter()
            .filter(|card| deck_content.contains(&card.to_lowercase()))
            .cloned()
            .collect()
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([800.0, 600.0])
            .with_min_inner_size([600.0, 400.0]),
        ..Default::default()
    };

    eframe::run_native(
        "DuelingBook Deck Search",
        options,
        Box::new(|_cc| Ok(Box::new(DeckSearchApp::default()))),
    )
}
