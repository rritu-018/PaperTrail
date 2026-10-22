use std::collections::HashMap;

use crate::models::{DuplicateFingerprint, DuplicateMatch};

/// Deterministic, explainable duplicate scoring.
///
/// Scores are heuristic similarity points, not probabilities. An exact checksum
/// match is the only case that is treated as a certain duplicate. Candidates are
/// never merged or deleted automatically.
pub fn find_duplicates(
    incoming: &DuplicateFingerprint,
    existing: &[DuplicateFingerprint],
    min_score: i32,
) -> Vec<DuplicateMatch> {
    let mut matches: Vec<DuplicateMatch> = existing
        .iter()
        .filter(|other| other.document_id != incoming.document_id)
        .filter_map(|other| match_pair(incoming, other, min_score))
        .collect();
    matches.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.candidate_document_id.cmp(&b.candidate_document_id))
    });
    matches
}

fn match_pair(
    a: &DuplicateFingerprint,
    b: &DuplicateFingerprint,
    min_score: i32,
) -> Option<DuplicateMatch> {
    if !a.sha256.is_empty() && a.sha256 == b.sha256 {
        return Some(DuplicateMatch {
            document_id: a.document_id,
            candidate_document_id: b.document_id,
            score: 100,
            reasons: vec!["Identical file checksum (SHA-256)".to_string()],
        });
    }

    let mut score = 0i32;
    let mut reasons = Vec::new();

    let vendor_a = a.vendor_name.as_deref().map(normalize_key);
    let vendor_b = b.vendor_name.as_deref().map(normalize_key);
    let number_a = a.document_number.as_deref().map(normalize_key);
    let number_b = b.document_number.as_deref().map(normalize_key);

    let same_vendor =
        matches!((&vendor_a, &vendor_b), (Some(x), Some(y)) if !x.is_empty() && x == y);
    let same_number =
        matches!((&number_a, &number_b), (Some(x), Some(y)) if !x.is_empty() && x == y);
    let same_currency =
        matches!((&a.currency, &b.currency), (Some(x), Some(y)) if x.eq_ignore_ascii_case(y));
    let same_total = matches!((a.total_amount, b.total_amount), (Some(x), Some(y)) if x == y);
    let same_date = matches!((a.document_date, b.document_date), (Some(x), Some(y)) if x == y);

    if same_vendor && same_number {
        score += 65;
        reasons.push("Same vendor and document number".to_string());
    } else if same_number {
        score += 35;
        reasons.push("Same document number".to_string());
    }

    if same_vendor && same_total && same_currency {
        score += 30;
        reasons.push("Same vendor, currency and total".to_string());
    } else if same_total && same_currency {
        score += 15;
        reasons.push("Same currency and total".to_string());
    }

    if same_date {
        score += 15;
        reasons.push("Same document date".to_string());
    }

    if same_vendor {
        score += 10;
        reasons.push("Same normalized vendor name".to_string());
    }

    if !same_vendor && !same_number {
        // Without an identity signal, a date/total coincidence is too weak.
        return None;
    }

    if score < min_score {
        return None;
    }

    Some(DuplicateMatch {
        document_id: a.document_id,
        candidate_document_id: b.document_id,
        score: score.min(99),
        reasons,
    })
}

/// Pair ordering helper so a duplicate is stored once per unordered pair.
pub fn canonical_pair(mut a: uuid::Uuid, mut b: uuid::Uuid) -> (uuid::Uuid, uuid::Uuid) {
    if a > b {
        std::mem::swap(&mut a, &mut b);
    }
    (a, b)
}

pub fn normalize_key(value: &str) -> String {
    value
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect::<String>()
        .trim_start_matches("the")
        .to_string()
}

/// Groups candidates by document for API responses without N+1 queries.
pub fn group_by_document(matches: Vec<DuplicateMatch>) -> HashMap<uuid::Uuid, Vec<DuplicateMatch>> {
    let mut grouped: HashMap<uuid::Uuid, Vec<DuplicateMatch>> = HashMap::new();
    for m in matches {
        grouped.entry(m.document_id).or_default().push(m);
    }
    grouped
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use rust_decimal::Decimal;
    use std::str::FromStr;
    use uuid::Uuid;

    fn fp(number: &str, vendor: &str, total: &str) -> DuplicateFingerprint {
        DuplicateFingerprint {
            document_id: Uuid::new_v4(),
            sha256: format!("sha-{number}"),
            vendor_name: Some(vendor.into()),
            document_number: Some(number.into()),
            document_date: Some(NaiveDate::from_ymd_opt(2026, 9, 1).unwrap()),
            currency: Some("USD".into()),
            total_amount: Some(Decimal::from_str(total).unwrap()),
        }
    }

    #[test]
    fn exact_checksum_is_certain() {
        let mut a = fp("A-1", "Acme", "100.00");
        let mut b = fp("B-2", "Other", "200.00");
        b.sha256 = a.sha256.clone();
        let matches = find_duplicates(&a, &[b], 50);
        assert_eq!(matches[0].score, 100);
        assert!(matches[0].reasons[0].contains("checksum"));
        a.document_id = Uuid::new_v4();
    }

    #[test]
    fn vendor_and_number_match_is_candidate() {
        let a = fp("INV-1001", "Northwind Supply, Inc.", "108.00");
        let b = fp("inv1001", "Northwind Supply", "108.00");
        let matches = find_duplicates(&a, &[b], 50);
        assert_eq!(matches.len(), 1);
        assert!(matches[0].score >= 65);
        assert!(matches[0]
            .reasons
            .iter()
            .any(|r| r.contains("document number")));
    }

    #[test]
    fn total_and_date_alone_is_not_enough() {
        let a = fp("A-1", "Acme", "100.00");
        let mut b = fp("B-2", "Other", "100.00");
        b.document_date = a.document_date;
        assert!(find_duplicates(&a, &[b], 50).is_empty());
    }

    #[test]
    fn self_is_ignored() {
        let a = fp("A-1", "Acme", "100.00");
        assert!(find_duplicates(&a, std::slice::from_ref(&a), 50).is_empty());
    }

    #[test]
    fn canonical_pair_is_stable() {
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        assert_eq!(canonical_pair(a, b), canonical_pair(b, a));
    }
}
