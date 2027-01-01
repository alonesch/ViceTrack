//! Ordering and filtering shared by the achievement grid and its hit testing.
use crate::{
    catalog::{Catalog, Language, PLATINUM_ID, Tier},
    progress::Ledger,
};
use std::cmp::Ordering;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sort {
    #[default]
    Original,
    Rarity,
    Score,
    Date,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Browse {
    pub sort: Sort,
    pub tier: Option<Tier>,
    pub descending: bool,
}

impl Default for Browse {
    fn default() -> Self {
        Self {
            sort: Sort::Original,
            tier: None,
            descending: true,
        }
    }
}

impl Browse {
    pub fn next_sort(&mut self) {
        self.sort = match self.sort {
            Sort::Original => Sort::Rarity,
            Sort::Rarity => Sort::Score,
            Sort::Score => Sort::Date,
            Sort::Date => Sort::Original,
        };
    }

    pub fn next_tier(&mut self) {
        self.tier = match self.tier {
            None => Some(Tier::Bronze),
            Some(Tier::Bronze) => Some(Tier::Silver),
            Some(Tier::Silver) => Some(Tier::Gold),
            Some(Tier::Gold) => Some(Tier::Platinum),
            Some(Tier::Platinum) => None,
        };
    }

    pub fn sort_label(self, language: Language) -> &'static str {
        match self.sort {
            Sort::Original => language.label("Original", "Original"),
            Sort::Rarity => language.label("Raridade", "Rarity"),
            Sort::Score => "G",
            Sort::Date => language.label("Data", "Date"),
        }
    }

    pub fn tier_label(self, language: Language) -> &'static str {
        self.tier
            .map_or(language.label("Todas", "All"), |tier| tier.label(language))
    }

    pub fn ids(self, catalog: &Catalog, book: &Ledger) -> Vec<u8> {
        let mut ids: Vec<_> = (1..=PLATINUM_ID)
            .filter(|&id| {
                catalog
                    .get(id, Language::En)
                    .is_some_and(|e| self.tier.is_none_or(|t| e.tier == t))
            })
            .collect();
        ids.sort_by(|&a, &b| {
            let first = catalog.get(a, Language::En).unwrap();
            let second = catalog.get(b, Language::En).unwrap();
            let order = match self.sort {
                Sort::Original => a.cmp(&b),
                Sort::Rarity => first.tier.cmp(&second.tier),
                Sort::Score => first.gamerscore.cmp(&second.gamerscore),
                Sort::Date => match (book.date(a), book.date(b)) {
                    (Some(x), Some(y)) => x.cmp(&y),
                    (Some(_), None) => return Ordering::Less,
                    (None, Some(_)) => return Ordering::Greater,
                    (None, None) => Ordering::Equal,
                },
            };
            let order = if self.descending && self.sort != Sort::Original {
                order.reverse()
            } else {
                order
            };
            order.then_with(|| a.cmp(&b))
        });
        ids
    }

    pub fn encode(self) -> String {
        let sort = match self.sort {
            Sort::Original => 0,
            Sort::Rarity => 1,
            Sort::Score => 2,
            Sort::Date => 3,
        };
        let tier = match self.tier {
            None => 0,
            Some(Tier::Bronze) => 1,
            Some(Tier::Silver) => 2,
            Some(Tier::Gold) => 3,
            Some(Tier::Platinum) => 4,
        };
        format!("{sort} {tier} {}", u8::from(self.descending))
    }

    pub fn decode(text: &str) -> Self {
        let mut words = text.split_whitespace();
        let sort = match words.next() {
            Some("1") => Sort::Rarity,
            Some("2") => Sort::Score,
            Some("3") => Sort::Date,
            _ => Sort::Original,
        };
        let tier = match words.next() {
            Some("1") => Some(Tier::Bronze),
            Some("2") => Some(Tier::Silver),
            Some("3") => Some(Tier::Gold),
            Some("4") => Some(Tier::Platinum),
            _ => None,
        };
        let descending = words.next() != Some("0");
        Self {
            sort,
            tier,
            descending,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_without_a_timestamp_stay_last_in_both_directions() {
        let mut book = Ledger::default();
        book.record_at(1, 100, Some(100));
        book.record_at(2, 100, Some(200));
        book.record_at(3, 100, None);
        let catalog = Catalog::default();
        let mut browse = Browse {
            sort: Sort::Date,
            ..Browse::default()
        };
        let ids = browse.ids(&catalog, &book);
        assert_eq!(&ids[..2], &[2, 1]);
        browse.descending = false;
        assert_eq!(&browse.ids(&catalog, &book)[..2], &[1, 2]);
    }

    #[test]
    fn platinum_date_requires_all_base_dates() {
        let mut book = Ledger::default();
        for id in 1..PLATINUM_ID {
            book.record_at(id, 100, Some(u64::from(id)));
        }
        assert_eq!(book.date(PLATINUM_ID), Some(54));
        let mut imported = Ledger::default();
        for id in 1..PLATINUM_ID {
            imported.record_at(id, 100, (id != 1).then_some(u64::from(id)));
        }
        assert_eq!(imported.date(PLATINUM_ID), None);
    }

    #[test]
    fn filters_sort_and_preferences_round_trip() {
        let catalog = Catalog::default();
        let book = Ledger::default();
        let mut browse = Browse {
            sort: Sort::Score,
            tier: Some(Tier::Gold),
            descending: true,
        };
        let ids = browse.ids(&catalog, &book);
        assert!(!ids.is_empty());
        assert!(
            ids.iter()
                .all(|&id| catalog.get(id, Language::En).unwrap().tier == Tier::Gold)
        );
        assert_eq!(Browse::decode(&browse.encode()), browse);
        browse.next_tier();
        assert_eq!(browse.tier, Some(Tier::Platinum));
    }
}
