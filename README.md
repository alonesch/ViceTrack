<p align="center">
  <img src="assets/vicetrack-logo.png" alt="ViceTrack" width="720">
</p>

# ViceTrack

[Português (Brasil)](README.pt-BR.md)

ViceTrack tracks GTA VI achievements through Larp and Tequila Classic and Native on Windows x64. Made in Brazil by a Brazilian developer. This is an independent community mod.

## Preview

| Achievements menu | Unlock notification |
| --- | --- |
| ![Achievements menu in English](assets/screenshots/menu-en.png) | ![Achievement notification](assets/screenshots/popup.png) |

These previews show simulated progress.

## Install and use

1. Build with `cargo build --release --locked` using the Windows x64 MSVC Rust toolchain.
2. Close Larp and put `target/release/vicetrack.dll` in `Larp/mods`. If another achievement DLL is already installed, move it out of `mods` before starting the game.
3. Open the game and press **F2**, the default hotkey, to open or close the achievements menu. Use **PgUp** and **PgDn** or the page buttons to navigate.
4. To change the shortcut, click **Hotkey** at the bottom of the menu and press a key from **F1** to **F12**. Press **Esc** to cancel or **Backspace** to restore **F2**. ViceTrack saves your choice in `%LOCALAPPDATA%\ViceTrack\atalho.txt`. Choose a key that is free in VODKA and your other mods.
5. With the menu open, click **PT-BR/EN** or press **L** to change the language of the menu and notifications. Click **Test pop-up** or press **Shift** together with your hotkey (**Shift+F2** by default) to preview a notification without changing your progress.

The DLL bundles all 55 achievement images. To override one, put a JPEG named after its ID in `%LOCALAPPDATA%\ViceTrack\imagens`, for example `1.jpg`. The optional `baixar-imagens.ps1` script restores the image files locally.

## Tequila Classic and Native

1. Enable **Achievements** in the Tequila launcher for either mode.
2. Close the game and put `vicetrack.dll` in Tequila's `mods` folder. Remove other achievement DLLs to avoid duplicate notices. You can disable Tequila's own toast notifications.
3. Launch the game and press **F2**. ViceTrack reads the shared `<LARP_DATA_DIR>/7952987A/achievements.json` file and refreshes the menu during play.

ViceTrack never modifies Tequila's achievement files or saves. Earlier progress depends on what Tequila recorded or recovered when loading the save. If the file is missing, check that local achievements are enabled and inspect `%LOCALAPPDATA%\ViceTrack\vicetrack.log`. Without an environment override, the default data folder is portable `data` or `%LOCALAPPDATA%\larp\data`.

## Sorting and filters

Use the controls above the achievement cards to cycle through original order, rarity, Gamerscore and date. The tier control filters bronze, silver, gold or platinum, and the direction control switches ascending and descending order. Preferences are saved locally.

Unlocked cards show the local date when available. Tequila supplies its recorded timestamp, while new Larp unlocks are dated when ViceTrack observes them. Older entries without a timestamp remain unknown and sort last by date.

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
