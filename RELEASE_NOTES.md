# ViceTrack v1.1.0 — Tequila Classic and Native

- Added automatic Tequila detection and read-only integration with its shared local achievement store.
- Both Classic and Native use the same progress in the ViceTrack menu and notifications.
- Existing Larp HTTP capture remains available.
- Added validation for the Tequila store and tests for malformed or incompatible files.

### Installation

Close the game and replace `vicetrack.dll` in Tequila's `mods` folder. Enable **Achievements** in the Tequila launcher, then press **F2** in game. Remove other achievement DLLs to avoid duplicate notices.

The integration reads `7952987A/achievements.json` under the Tequila data directory. Earlier progress depends on what Tequila has recorded or recovered. No save files are modified by ViceTrack.
