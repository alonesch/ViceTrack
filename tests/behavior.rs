use vicetrack::{
    catalog::{Catalog, Language, PLATINUM_ID, TOTAL_G, Tier},
    progress::{Ledger, updates},
    view::{LAST_PAGE, MenuAction, action_at, card_at},
};

#[test]
fn accepts_only_achievement_updates_with_valid_ids() {
    let raw = br#"{"action":"progressUpdate","achievements":[{"id":"7","percentComplete":100},
        {"id":19,"percentComplete":"31"},{"id":55,"percentComplete":100},
        {"id":4},{"id":"6","percentComplete":101}]}"#;
    assert_eq!(updates(raw).collect::<Vec<_>>(), [(7, 100), (19, 31)]);
    assert_eq!(
        updates(br#"{"action":"other","achievements":[{"id":"7","percentComplete":100}]}"#).count(),
        0
    );
}

#[test]
fn progress_only_increases_and_unlocks_once() {
    let mut book = Ledger::default();
    assert!(!book.record(7, 35));
    assert!(!book.record(7, 31));
    assert_eq!(book.percent(7), 35);
    assert!(book.record(7, 100));
    assert!(!book.record(7, 100));
    assert_eq!(book.unlocked(), 1);
}

#[test]
fn both_languages_have_the_55_achievements_and_the_correct_tiers() {
    let mut catalog = Catalog::default();
    for language in [Language::Pt, Language::En] {
        let mut totals = [0; 4];
        let mut score = 0;
        for id in 1..=PLATINUM_ID {
            let entry = catalog.get(id, language).unwrap();
            assert!(!entry.title.is_empty());
            assert!(!entry.description.is_empty());
            score += entry.gamerscore;
            totals[entry.tier as usize] += 1;
        }
        assert_eq!(totals, [46, 6, 2, 1]);
        assert_eq!(score, TOTAL_G);
        assert_eq!(catalog.get(PLATINUM_ID, language).unwrap().gamerscore, 0);
        assert_eq!(
            catalog.get(PLATINUM_ID, language).unwrap().tier,
            Tier::Platinum
        );
    }
    assert_eq!(
        catalog.get(1, Language::En).unwrap().title,
        "Just Like Paradise"
    );
    catalog.apply_tsv(
        Language::Pt,
        "\u{feff}7\tValeu, viu? & ação!\r\n56\tIgnorar",
    );
    assert_eq!(
        catalog.get(7, Language::Pt).unwrap().title,
        "Valeu, viu? & ação!"
    );
    assert_eq!(catalog.get(7, Language::En).unwrap().title, "Trust");
    assert!(!catalog.get(7, Language::Pt).unwrap().description.is_empty());
}

#[test]
fn the_platinum_is_derived_and_click_targets_work_when_scaled() {
    let mut book = Ledger::default();
    for id in 1..54 {
        book.record(id, 100);
    }
    assert_eq!(book.percent(PLATINUM_ID), 98);
    assert!(!book.record(PLATINUM_ID, 100));
    book.record(54, 100);
    assert_eq!(book.percent(PLATINUM_ID), 100);
    assert_eq!(action_at(645, 30, 752), Some(MenuAction::Portuguese));
    assert_eq!(action_at(348, 15, 376), Some(MenuAction::English));
    assert_eq!(action_at(139, 290, 376), Some(MenuAction::Previous));
    assert_eq!(action_at(237, 290, 376), Some(MenuAction::Next));
    assert_eq!(action_at(324, 30, 752), Some(MenuAction::Preview));
    assert_eq!(action_at(162, 15, 376), Some(MenuAction::Preview));
    assert_eq!(action_at(80, 580, 752), Some(MenuAction::Hotkey));
    assert_eq!(action_at(40, 290, 376), Some(MenuAction::Hotkey));
    assert_eq!(action_at(188, 290, 376), None);
    assert_eq!(action_at(250, 200, 752), None);
    assert_eq!(card_at(96, 123, 752, 0), Some(1));
    assert_eq!(card_at(230, 61, 376, 0), Some(2));
    assert_eq!(card_at(42, 123, 752, 0), Some(1));
    assert_eq!(card_at(510, 372, 752, 2), Some(32));
    assert_eq!(card_at(255, 186, 376, 2), Some(32));
    assert_eq!(card_at(510, 403, 752, 2), None);
    assert_eq!(card_at(460, 346, 752, LAST_PAGE), None);
}

#[test]
fn progress_round_trips_and_missing_file_starts_empty() {
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let folder = std::env::temp_dir().join(format!("vicetrack-{}-{unique}", std::process::id()));
    fs::create_dir(&folder).unwrap();
    let file = folder.join("progresso.txt");
    let mut book = Ledger::load(&file).unwrap();
    assert_eq!(book.unlocked(), 0);
    assert!(book.record(7, 100));
    book.record(8, 60);
    book.save(&file).unwrap();
    book.record(8, 90);
    book.save(&file).unwrap();
    let restored = Ledger::load(&file).unwrap();
    assert_eq!((restored.percent(7), restored.percent(8)), (100, 90));
    assert!(restored.date(7).is_some());
    fs::remove_file(file.with_extension("dates.json")).unwrap();
    fs::remove_file(file).unwrap();
    fs::remove_dir(folder).unwrap();
}
