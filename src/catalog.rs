pub const COUNT: u8 = 54;
pub const PLATINUM_ID: u8 = COUNT + 1;
pub const TOTAL_G: u16 = 1000;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    Pt,
    En,
}

impl Language {
    pub fn code(self) -> &'static str {
        self.label("pt-BR", "en")
    }

    pub fn from_code(text: &str) -> Self {
        match text.trim() {
            "en" => Self::En,
            _ => Self::Pt,
        }
    }

    pub fn label<'a>(self, portuguese: &'a str, english: &'a str) -> &'a str {
        match self {
            Self::Pt => portuguese,
            Self::En => english,
        }
    }

    pub fn other(self) -> Self {
        match self {
            Self::Pt => Self::En,
            Self::En => Self::Pt,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Tier {
    Bronze,
    Silver,
    Gold,
    Platinum,
}

impl Tier {
    pub fn label(self, language: Language) -> &'static str {
        match self {
            Self::Bronze => "Bronze",
            Self::Silver => language.label("Prata", "Silver"),
            Self::Gold => language.label("Ouro", "Gold"),
            Self::Platinum => language.label("Platina", "Platinum"),
        }
    }
}

pub struct Achievement<'a> {
    pub title: &'a str,
    pub description: &'a str,
    pub gamerscore: u16,
    pub tier: Tier,
}

struct Text {
    title: String,
    description: String,
}
struct Entry {
    tier: Tier,
    gamerscore: u16,
    text: [Text; 2],
}

pub struct Catalog {
    rows: Vec<Entry>,
}

impl Default for Catalog {
    fn default() -> Self {
        let rows = include_str!("catalogo.tsv")
            .lines()
            .map(|line| {
                let mut fields = line.split('\t');
                let gamerscore = fields.next().unwrap().parse().unwrap();
                let tier = match fields.next().unwrap() {
                    "bronze" => Tier::Bronze,
                    "silver" => Tier::Silver,
                    "gold" => Tier::Gold,
                    "platinum" => Tier::Platinum,
                    _ => unreachable!(),
                };
                let text = std::array::from_fn(|_| Text {
                    title: fields.next().unwrap().to_owned(),
                    description: fields.next().unwrap().to_owned(),
                });
                Entry {
                    tier,
                    gamerscore,
                    text,
                }
            })
            .collect::<Vec<_>>();
        assert_eq!(rows.len(), usize::from(PLATINUM_ID));
        Self { rows }
    }
}

impl Catalog {
    pub fn apply_tsv(&mut self, language: Language, input: &str) {
        for line in input.trim_start_matches('\u{feff}').lines() {
            let mut fields = line.splitn(3, '\t');
            let Some(id) = fields.next().and_then(|field| field.parse::<u8>().ok()) else {
                continue;
            };
            let Some(index) = id.checked_sub(1) else {
                continue;
            };
            let Some(row) = self.rows.get_mut(usize::from(index)) else {
                continue;
            };
            let Some(title) = fields.next().filter(|field| !field.trim().is_empty()) else {
                continue;
            };
            let text = &mut row.text[language as usize];
            text.title = title.to_owned();
            if let Some(description) = fields.next().filter(|field| !field.trim().is_empty()) {
                text.description = description.to_owned();
            }
        }
    }

    pub fn get(&self, id: u8, language: Language) -> Option<Achievement<'_>> {
        let row = self.rows.get(usize::from(id.checked_sub(1)?))?;
        let text = &row.text[language as usize];
        Some(Achievement {
            title: &text.title,
            description: &text.description,
            gamerscore: row.gamerscore,
            tier: row.tier,
        })
    }
}
