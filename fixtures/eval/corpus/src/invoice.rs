use std::collections::HashMap;

/// Calcola il totale di una fattura elettronica.
pub fn total(lines: &[Line]) -> f64 {
    lines.iter().map(|l| l.price * l.qty as f64).sum()
}

pub struct Line {
    pub price: f64,
    pub qty: usize,
}

pub fn validate(map: &HashMap<String, String>) -> bool {
    map.contains_key("codice_destinatario")
}
