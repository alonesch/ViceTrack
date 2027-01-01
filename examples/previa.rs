use vicetrack::{
    art::Images,
    catalog::{Catalog, Language},
    progress::{Ledger, local_data, updates},
    view::{Frame, LAST_PAGE},
};
fn main() -> std::io::Result<()> {
    let output = std::path::PathBuf::from(std::env::args_os().nth(1).expect("pasta de saída"));
    std::fs::create_dir_all(&output)?;
    let mut catalog = Catalog::default();
    let local = local_data().unwrap_or_default();
    let images = Images::load(&local.join("ViceTrack").join("imagens"));
    println!("{} imagens carregadas", images.count());
    let mut book = Ledger::default();
    let sample = br#"{"action":"progressUpdate","achievements":[{"id":"1","percentComplete":100},
      {"id":"2","percentComplete":100},{"id":"7","percentComplete":47},{"id":"10","percentComplete":65},
      {"id":"13","percentComplete":45},{"id":"18","percentComplete":25}]}"#;
    let mut recent = None;
    for (id, percent) in updates(sample) {
        if book.record(id, percent) {
            recent = Some(id);
        }
    }
    for (language, file) in [
        (Language::Pt, "menu-pt-br.bmp"),
        (Language::En, "menu-en.bmp"),
    ] {
        Frame::Menu {
            catalog: &catalog,
            images: &images,
            language,
            book: &book,
            page: 0,
            hover_card: None,
            hotkey: Default::default(),
            browse: Default::default(),
        }
        .preview(&output.join(file))?;
    }
    Frame::Menu {
        catalog: &catalog,
        images: &images,
        language: Language::Pt,
        book: &book,
        page: LAST_PAGE,
        hover_card: None,
        hotkey: Default::default(),
        browse: Default::default(),
    }
    .preview(&output.join("menu-platina.bmp"))?;
    Frame::Toast {
        catalog: &catalog,
        images: &images,
        language: Language::Pt,
        id: 1,
        is_preview: true,
    }
    .preview(&output.join("simulador-popup.bmp"))?;
    Frame::Menu {
        catalog: &catalog,
        images: &images,
        language: Language::Pt,
        book: &book,
        page: 2,
        hover_card: None,
        hotkey: Default::default(),
        browse: Default::default(),
    }
    .preview(&output.join("descricoes.bmp"))?;
    catalog.apply_tsv(Language::Pt, "3\tUma conquista de demonstração com um título muito maior que o espaço disponível no cartão");
    Frame::Menu {
        catalog: &catalog,
        images: &images,
        language: Language::Pt,
        book: &book,
        page: 0,
        hover_card: Some(3),
        hotkey: Default::default(),
        browse: Default::default(),
    }
    .preview(&output.join("tooltip.bmp"))?;
    Frame::Toast {
        catalog: &catalog,
        images: &images,
        language: Language::Pt,
        id: recent.unwrap(),
        is_preview: false,
    }
    .preview(&output.join("popup.bmp"))
}
