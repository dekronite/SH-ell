/// Faithful Rust port of `src/quickshell/guide/GuideSearch.js`:
/// camelCase splitting, separator normalization, Damerau-Levenshtein fuzzy word matching,
/// acronym matching, compact matching, and grouped search results by tab -> subtab.

#[derive(Debug, Clone)]
pub struct SearchEntry {
    pub id: String,
    pub title: String,
    pub desc: String,
    pub section: String,
    pub tab_key: String,
    pub tab_title: String,
    pub tab_icon: String,
    pub tab_index: usize,
    pub subtab_key: Option<String>,
    pub subtab_title: Option<String>,
    pub subtab_icon: Option<String>,
    pub subtab_index: Option<usize>,
    pub icon: String,
    pub keywords: String,
    prepared: PreparedEntry,
}

#[derive(Debug, Clone)]
struct PreparedEntry {
    title: String,
    title_compact: String,
    title_words: Vec<String>,
    title_acronym: String,
    section: String,
    section_compact: String,
    section_words: Vec<String>,
    keywords: String,
    keywords_compact: String,
    keyword_words: Vec<String>,
    desc: String,
    desc_words: Vec<String>,
    all_compact: String,
}

#[derive(Debug, Clone)]
pub struct PreparedQuery {
    pub norm: String,
    pub compact: String,
    pub tokens: Vec<String>,
    pub highlight_tokens: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct SearchHit {
    pub entry_idx: usize,
    pub score: f64,
}

#[derive(Debug, Clone)]
pub struct SearchSubGroup {
    pub sub_key: String,
    pub sub_index: usize,
    pub title: String,
    pub icon: String,
    pub best_score: f64,
    pub items: Vec<SearchHit>,
}

#[derive(Debug, Clone)]
pub struct SearchTabGroup {
    pub tab_key: String,
    pub tab_index: usize,
    pub title: String,
    pub icon: String,
    pub best_score: f64,
    pub direct_items: Vec<SearchHit>,
    pub subgroups: Vec<SearchSubGroup>,
}

impl SearchEntry {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        desc: impl Into<String>,
        section: impl Into<String>,
        tab_key: impl Into<String>,
        tab_title: impl Into<String>,
        tab_icon: impl Into<String>,
        tab_index: usize,
        subtab_key: Option<String>,
        subtab_title: Option<String>,
        subtab_icon: Option<String>,
        subtab_index: Option<usize>,
        icon: impl Into<String>,
        keywords: impl Into<String>,
    ) -> Self {
        let id = id.into();
        let title = title.into();
        let desc = desc.into();
        let section = section.into();
        let tab_key = tab_key.into();
        let tab_title = tab_title.into();
        let tab_icon = tab_icon.into();
        let icon = icon.into();
        let keywords = keywords.into();

        let title_norm = normalize(&title);
        let section_norm = normalize(&format!(
            "{} {} {}",
            section,
            tab_title,
            subtab_title.as_deref().unwrap_or("")
        ));
        let keywords_norm = normalize(&format!(
            "{} {} {} {}",
            keywords,
            tab_key,
            subtab_key.as_deref().unwrap_or(""),
            id
        ));
        let desc_norm = normalize(&desc);

        let title_words = split_words(&title_norm);
        let section_words = split_words(&section_norm);
        let keyword_words = split_words(&keywords_norm);
        let desc_words = split_words(&desc_norm);
        let title_acronym = acronym(&title_words);

        let prepared = PreparedEntry {
            title_compact: compact(&title_norm),
            title: title_norm.clone(),
            title_words,
            title_acronym,
            section_compact: compact(&section_norm),
            section: section_norm.clone(),
            section_words,
            keywords_compact: compact(&keywords_norm),
            keywords: keywords_norm.clone(),
            keyword_words,
            desc: desc_norm,
            desc_words,
            all_compact: compact(&format!("{title_norm} {section_norm} {keywords_norm}")),
        };

        Self {
            id,
            title,
            desc,
            section,
            tab_key,
            tab_title,
            tab_icon,
            tab_index,
            subtab_key,
            subtab_title,
            subtab_icon,
            subtab_index,
            icon,
            keywords,
            prepared,
        }
    }
}

pub fn normalize(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    let mut spaced = String::with_capacity(text.len() + 8);
    let mut prev: Option<char> = None;
    for ch in text.chars() {
        if let Some(p) = prev
            && (p.is_ascii_lowercase() || p.is_ascii_digit())
            && ch.is_ascii_uppercase()
        {
            spaced.push(' ');
        }
        spaced.push(ch);
        prev = Some(ch);
    }

    let mut out = String::with_capacity(spaced.len());
    let mut last_space = true;
    for ch in spaced.chars() {
        let lc = ch.to_lowercase().next().unwrap_or(ch);
        if matches!(
            lc,
            '-' | '_' | '/' | '.' | ':' | '›' | '(' | ')' | '[' | ']' | ',' | ';' | '+' | '|' | '\\'
        ) || lc.is_whitespace()
        {
            if !last_space {
                out.push(' ');
                last_space = true;
            }
        } else {
            out.push(lc);
            last_space = false;
        }
    }
    out.trim().to_string()
}

fn compact(norm_text: &str) -> String {
    norm_text.chars().filter(|c| !c.is_whitespace()).collect()
}

fn split_words(norm_text: &str) -> Vec<String> {
    norm_text
        .split_whitespace()
        .map(str::to_string)
        .collect()
}

fn acronym(words: &[String]) -> String {
    if words.len() < 2 {
        return String::new();
    }
    words
        .iter()
        .filter_map(|w| w.chars().next())
        .collect()
}

pub fn prepare_query(query: &str) -> PreparedQuery {
    let norm = normalize(query);
    if norm.is_empty() {
        return PreparedQuery {
            norm: String::new(),
            compact: String::new(),
            tokens: Vec::new(),
            highlight_tokens: Vec::new(),
        };
    }
    let mut tokens = Vec::new();
    let mut highlight_tokens = Vec::new();
    for w in norm.split_whitespace() {
        if !tokens.iter().any(|t| t == w) {
            tokens.push(w.to_string());
            if w.chars().count() >= 2 {
                highlight_tokens.push(w.to_string());
            }
        }
    }
    PreparedQuery {
        compact: compact(&norm),
        norm,
        tokens,
        highlight_tokens,
    }
}

fn damerau_distance(a: &str, b: &str, max_dist: usize) -> usize {
    let a_bytes = a.as_bytes();
    let b_bytes = b.as_bytes();
    let la = a_bytes.len();
    let lb = b_bytes.len();
    if la.abs_diff(lb) > max_dist {
        return max_dist + 1;
    }
    if la == 0 {
        return lb;
    }
    if lb == 0 {
        return la;
    }

    let mut prev2 = vec![0usize; lb + 1];
    let mut prev: Vec<usize> = (0..=lb).collect();
    let mut curr = vec![0usize; lb + 1];

    for i in 1..=la {
        curr[0] = i;
        let mut row_min = i;
        let ca = a_bytes[i - 1];
        for j in 1..=lb {
            let cb = b_bytes[j - 1];
            let cost = usize::from(ca != cb);
            let mut val = (prev[j] + 1).min(curr[j - 1] + 1).min(prev[j - 1] + cost);
            if i > 1 && j > 1 && ca == b_bytes[j - 2] && a_bytes[i - 2] == cb {
                val = val.min(prev2[j - 2] + 1);
            }
            curr[j] = val;
            if val < row_min {
                row_min = val;
            }
        }
        if row_min > max_dist {
            return max_dist + 1;
        }
        std::mem::swap(&mut prev2, &mut prev);
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[lb]
}

fn is_adjacent_transposition(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() || ab.len() < 3 {
        return false;
    }
    let mut diff = None;
    let mut i = 0;
    while i < ab.len() {
        if ab[i] != bb[i] {
            if diff.is_some() || i + 1 >= ab.len() {
                return false;
            }
            if ab[i] != bb[i + 1] || ab[i + 1] != bb[i] {
                return false;
            }
            diff = Some(i);
            i += 2;
        } else {
            i += 1;
        }
    }
    diff.is_some()
}

fn fuzzy_word_score(token: &str, words: &[String], base_score: f64, step_penalty: f64) -> f64 {
    let len = token.len();
    if len < 4 || words.is_empty() {
        return -1.0;
    }
    if len == 4 {
        for w in words {
            if is_adjacent_transposition(token, w) {
                return base_score;
            }
        }
        return -1.0;
    }
    let max_dist = if len >= 7 { 2 } else { 1 };
    let mut best_dist = max_dist + 1;

    for w in words {
        if w.len() < 4 {
            continue;
        }
        let d = damerau_distance(token, w, max_dist.min(best_dist - 1));
        if d < best_dist {
            best_dist = d;
            if best_dist == 1 {
                break;
            }
        }
        if w.len() > len + 1 && w.is_char_boundary(len) {
            let pref = &w[..len];
            let dp = damerau_distance(token, pref, 1.min(best_dist - 1));
            if dp < best_dist {
                best_dist = dp;
                if best_dist == 1 {
                    break;
                }
            }
        }
    }
    if best_dist <= max_dist {
        (base_score - ((best_dist - 1) as f64) * step_penalty).max(4.0)
    } else {
        -1.0
    }
}

fn match_words(token: &str, words: &[String], exact_score: f64, prefix_score: f64) -> f64 {
    let mut best = -1.0;
    for w in words {
        if w == token {
            return exact_score;
        }
        if w.starts_with(token) && prefix_score > best {
            best = prefix_score;
        }
    }
    best
}

fn score_token(token: &str, entry: &PreparedEntry) -> f64 {
    let mut best = match_words(token, &entry.title_words, 120.0, 96.0);
    if best < 100.0 && entry.title_acronym == token && token.len() >= 2 {
        best = 100.0;
    }
    if best < 76.0
        && (entry.title.contains(token) || (token.len() >= 4 && entry.title_compact.contains(token)))
    {
        best = 76.0;
    }

    let kw = match_words(token, &entry.keyword_words, 84.0, 68.0);
    if kw > best {
        best = kw;
    }
    let sw = match_words(token, &entry.section_words, 80.0, 66.0);
    if sw > best {
        best = sw;
    }

    if best < 54.0 {
        if entry.keywords.contains(token) || entry.section.contains(token) {
            best = 54.0;
        } else if token.len() >= 4
            && (entry.keywords_compact.contains(token)
                || entry.section_compact.contains(token)
                || entry.all_compact.contains(token))
        {
            best = 52.0;
        }
    }

    let dw = match_words(token, &entry.desc_words, 56.0, 44.0);
    if dw > best {
        best = dw;
    }
    if best < 32.0 && entry.desc.contains(token) {
        best = 32.0;
    }
    if best >= 0.0 {
        return best;
    }

    best = best
        .max(fuzzy_word_score(token, &entry.title_words, 46.0, 16.0))
        .max(fuzzy_word_score(token, &entry.keyword_words, 34.0, 12.0))
        .max(fuzzy_word_score(token, &entry.section_words, 32.0, 12.0))
        .max(fuzzy_word_score(token, &entry.desc_words, 22.0, 8.0));
    best
}

pub fn score_entry(entry: &SearchEntry, q: &PreparedQuery) -> f64 {
    if q.tokens.is_empty() {
        return -1.0;
    }
    let p = &entry.prepared;
    let mut total = 0.0;
    let mut title_hits = 0usize;
    for tok in &q.tokens {
        let s = score_token(tok, p);
        if s < 0.0 {
            return -1.0;
        }
        total += s;
        if s >= 76.0 {
            title_hits += 1;
        }
    }
    let mut avg = total / q.tokens.len() as f64;
    if !q.norm.is_empty() {
        if p.title == q.norm {
            avg += 220.0;
        } else if p.title.starts_with(&q.norm) {
            avg += 120.0;
        } else if p.title.contains(&q.norm) {
            avg += 65.0;
        } else if q.compact.len() >= 4 && p.title_compact.contains(&q.compact) {
            avg += 50.0;
        } else if p.keywords.contains(&q.norm) || p.section.contains(&q.norm) {
            avg += 30.0;
        } else if p.desc.contains(&q.norm) {
            avg += 18.0;
        }
    }
    if q.tokens.len() > 1 && title_hits == q.tokens.len() {
        avg += 40.0;
    }
    avg -= (p.title.len() as f64 * 0.08).min(8.0);
    avg
}

pub fn search_grouped(entries: &[SearchEntry], query: &str) -> (Vec<SearchTabGroup>, Vec<usize>) {
    let pq = prepare_query(query);
    if pq.tokens.is_empty() {
        return (Vec::new(), Vec::new());
    }

    let mut hits: Vec<SearchHit> = entries
        .iter()
        .enumerate()
        .filter_map(|(idx, e)| {
            let s = score_entry(e, &pq);
            (s >= 0.0).then_some(SearchHit {
                entry_idx: idx,
                score: s,
            })
        })
        .collect();

    hits.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    hits.truncate(60);

    let mut groups: Vec<SearchTabGroup> = Vec::new();
    for hit in hits {
        let e = &entries[hit.entry_idx];
        let g = if let Some(pos) = groups.iter().position(|g| g.tab_index == e.tab_index) {
            &mut groups[pos]
        } else {
            groups.push(SearchTabGroup {
                tab_key: e.tab_key.clone(),
                tab_index: e.tab_index,
                title: e.tab_title.clone(),
                icon: e.tab_icon.clone(),
                best_score: hit.score,
                direct_items: Vec::new(),
                subgroups: Vec::new(),
            });
            groups.last_mut().unwrap()
        };

        if hit.score > g.best_score {
            g.best_score = hit.score;
        }

        if let (Some(sub_idx), Some(sub_key), Some(sub_title)) =
            (e.subtab_index, &e.subtab_key, &e.subtab_title)
        {
            let sg = if let Some(sp) = g.subgroups.iter().position(|s| s.sub_index == sub_idx) {
                &mut g.subgroups[sp]
            } else {
                g.subgroups.push(SearchSubGroup {
                    sub_key: sub_key.clone(),
                    sub_index: sub_idx,
                    title: sub_title.clone(),
                    icon: e.subtab_icon.clone().unwrap_or_else(|| "󰒓".into()),
                    best_score: hit.score,
                    items: Vec::new(),
                });
                g.subgroups.last_mut().unwrap()
            };
            if hit.score > sg.best_score {
                sg.best_score = hit.score;
            }
            sg.items.push(hit);
        } else {
            g.direct_items.push(hit);
        }
    }

    for g in &mut groups {
        g.direct_items.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for sg in &mut g.subgroups {
            sg.items.sort_by(|a, b| {
                b.score
                    .partial_cmp(&a.score)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
        }
        g.subgroups.sort_by(|a, b| {
            b.best_score
                .partial_cmp(&a.best_score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.sub_index.cmp(&b.sub_index))
        });
    }

    groups.sort_by(|a, b| {
        b.best_score
            .partial_cmp(&a.best_score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.tab_index.cmp(&b.tab_index))
    });

    let mut flat = Vec::new();
    for g in &groups {
        for d in &g.direct_items {
            flat.push(d.entry_idx);
        }
        for sg in &g.subgroups {
            for item in &sg.items {
                flat.push(item.entry_idx);
            }
        }
    }

    (groups, flat)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuzzy_typo_matches_temperature() {
        let entries = vec![SearchEntry::new(
            "display_gamma_temp",
            "Color temperature",
            "Adjust blue light filter warmth",
            "eDP-1",
            "display",
            "Display",
            "󰃠",
            2,
            Some("display_general".into()),
            Some("Display".into()),
            Some("󰍹".into()),
            Some(0),
            "󰔏",
            "night light blue light gamma kelvin",
        )];
        let (groups, flat) = search_grouped(&entries, "tempertaure");
        assert_eq!(groups.len(), 1);
        assert_eq!(flat, vec![0]);
    }
}
