//! The online search tab: paging through results and downloading a choice.

use super::app::{App, Event};
use super::model::{Filter, Item};
use crate::library;
use crate::search::{self, Hit};
use std::path::PathBuf;

#[derive(Default)]
pub struct Search {
    pub query: String,
    pub focused: bool,
    pub submitted: bool,
    pub loading: bool,
    pub exhausted: bool,
    pub page: u32,
    pub generation: u32,
    /// Kept so returning to the search tab restores the results.
    pub results: Vec<Item>,
}

impl App {
    pub fn type_search(&mut self, text: &str) {
        if self.search.query.chars().count() < 80 {
            self.search.query.extend(text.chars().filter(|c| !c.is_control()));
            self.search.submitted = false;
            self.clear_message();
        }
    }

    pub fn erase_search(&mut self, word: bool) {
        let q = &mut self.search.query;
        if word {
            let cut = q.trim_end().rfind(' ').map_or(0, |i| i + 1);
            q.truncate(cut);
        } else {
            q.pop();
        }
        self.search.submitted = false;
    }

    pub fn submit_search(&mut self) {
        let query = self.search.query.trim().to_owned();
        if query.is_empty() || !self.cfg.ui.online_search {
            return;
        }
        self.search.generation += 1;
        self.search.submitted = true;
        self.search.focused = false;
        self.search.exhausted = false;
        self.search.page = 0;
        self.search.results.clear();
        self.clear_message();
        self.list.clear();
        self.selected = 0;
        self.pos.snap(0.0);
        self.fetch_page(1);
    }

    fn fetch_page(&mut self, page: u32) {
        self.search.loading = true;
        let (tx, generation, query) =
            (self.tx.clone(), self.search.generation, self.search.query.clone());
        std::thread::spawn(move || {
            let result = search::query(query.trim(), page);
            let _ = tx.send(Event::SearchPage { generation, page, result });
        });
        self.dirty = true;
    }

    pub fn maybe_more_results(&mut self) {
        let s = &self.search;
        if self.filter == Filter::Search
            && s.submitted
            && !s.loading
            && !s.exhausted
            && self.selected + 8 >= self.list.len()
        {
            self.fetch_page(self.search.page + 1);
        }
    }

    pub fn search_page(&mut self, generation: u32, page: u32, result: Result<Vec<Hit>, String>) {
        if generation != self.search.generation {
            return;
        }
        self.search.loading = false;
        match result {
            Ok(hits) => {
                self.search.page = page;
                // A page with nothing new means there is no more.
                let before = self.search.results.len();
                self.add_results(hits);
                self.search.exhausted = self.search.results.len() == before;
            }
            Err(e) => {
                self.search.exhausted = true;
                self.show_message(e);
            }
        }
    }

    fn add_results(&mut self, hits: Vec<Hit>) {
        let dir = self.cfg.download_dir();
        for hit in hits {
            let id = format!("wh-{}", hit.id);
            if self.search.results.iter().any(|i| i.id == id) {
                continue;
            }
            let item = Item {
                id,
                path: dir.join(hit.file_name()),
                name: hit.file_name(),
                mtime: 0,
                bucket: library::MONOCHROME,
                video: false,
                remote: Some(hit),
            };
            self.search.results.push(item.clone());
            if self.filter == Filter::Search {
                if self.list.is_empty() {
                    self.content_since = std::time::Instant::now();
                }
                self.list.push(item);
            }
        }
    }

    pub fn download(&self, hit: Hit, dest: PathBuf) {
        let (tx, generation) = (self.tx.clone(), self.search.generation);
        std::thread::spawn(move || {
            let result = search::download(&hit.url, &dest).map(|()| dest);
            let _ = tx.send(Event::Downloaded { generation, result });
        });
    }
}
