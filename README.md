<p align="center">
  <img src="assets/vicetrack-logo.png" alt="ViceTrack" width="720">
</p>

# ViceTrack

[Português (Brasil)](README.pt-BR.md)

ViceTrack tracks GTA VI achievements while you play through Larp on Windows x64. Made in Brazil by a Brazilian developer. This is an independent community mod.

## Preview

| Achievements menu | Unlock notification |
| --- | --- |
| ![Achievements menu in English](assets/screenshots/menu-en.png) | ![Achievement notification](assets/screenshots/popup.png) |

These previews show simulated progress.

## Install and use

1. Build with `cargo build --release --locked` using the Windows x64 MSVC Rust toolchain.
2. Close Larp and put `target/release/vicetrack.dll` in `Larp/mods`. If another achievement DLL is already installed, move it out of `mods` before starting the game.
3. Open the game and press **F8** for the menu. Use **PgUp** and **PgDn** or the page buttons to navigate.
4. Click **PT-BR/EN** or press **L** with the menu open to switch the menu and notifications. Use **Test pop-up** or **Shift+F8** for a preview that leaves your progress untouched.

The DLL bundles all 55 achievement images. To override one, put a JPEG named after its ID in `%LOCALAPPDATA%\ViceTrack\imagens`, for example `1.jpg`. The optional `baixar-imagens.ps1` script restores the image files locally.

## Catalog and progress

The [bilingual catalog](CATALOGO.md) lists 46 bronze, 6 silver, 2 gold and 1 platinum trophies. The 54 base achievements add up to 1,000 G. The final entry is worth 0 G and represents Platinum on PlayStation and Mythic on Xbox.

The menu loads the Portuguese titles from the GTABase reference and the English titles from GamesRadar+. Descriptions are short summaries of the requirements. [GTABase](https://www.gtabase.com/pt/artigos/gta-6/lista-de-conquistas-e-trofeus-do-gta-6-para-ps5-e-xbox-series-xs) · [GamesRadar+](https://www.gamesradar.com/games/grand-theft-auto/gta-6-trophy-achievement-list/)

Progress, language and logs are stored in `%LOCALAPPDATA%\ViceTrack`. Custom titles and descriptions can be loaded from `conquistas.pt-BR.tsv` or `conquistas.en.tsv` in the same folder. Each line contains the ID, title and optional description, separated by tabs.

## Development

- `cargo test --locked` tests the catalog, progress, image decoding and event handling.
- `cargo run --locked --example previa -- previas` renders sample menus and notifications outside the game.
- `cargo run --locked --example inspecionar -- "<game folder>"` checks the import and export names in the local game binaries without executing them.

## License

ViceTrack source code is licensed under the [MIT License](LICENSE). See [asset credits](assets/CREDITS.md) for artwork and external references.
