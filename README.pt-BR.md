<p align="center">
  <img src="assets/vicetrack-logo.png" alt="ViceTrack" width="720">
</p>

# ViceTrack

[English](README.md)

O ViceTrack acompanha as conquistas do GTA VI no Larp e no Tequila Classic e Native no Windows x64. Feito no Brasil por um desenvolvedor brasileiro. É um mod independente da comunidade.

## Prévia

| Menu de conquistas | Aviso de desbloqueio |
| --- | --- |
| ![Menu de conquistas em português do Brasil](assets/screenshots/menu-pt-br.png) | ![Aviso de conquista desbloqueada](assets/screenshots/popup.png) |

As imagens mostram progresso simulado.

## Instalação e uso

1. Compile com `cargo build --release --locked` usando o Rust MSVC para Windows x64.
2. Feche o Larp e coloque `target/release/vicetrack.dll` em `Larp/mods`. Se já houver outra DLL de conquistas, retire-a de `mods` antes de abrir o jogo.
3. Com o jogo aberto, pressione **F2**, o atalho padrão, para abrir ou fechar o menu de conquistas. Use **PgUp**, **PgDn** ou os botões para mudar de página.
4. Para mudar o atalho, clique em **Atalho** no rodapé do menu e pressione uma tecla de **F1** a **F12**. Pressione **Esc** para cancelar ou **Backspace** para voltar ao **F2**. O ViceTrack salva a escolha em `%LOCALAPPDATA%\ViceTrack\atalho.txt`. Escolha uma tecla que esteja livre no VODKA e nos outros mods.
5. Com o menu aberto, clique em **PT-BR/EN** ou pressione **L** para trocar o idioma do painel e das notificações. Clique em **Testar pop-up** ou pressione **Shift** junto com o seu atalho (**Shift+F2** por padrão) para ver o aviso sem alterar o progresso.

A DLL já inclui as 55 imagens. Para trocar uma miniatura, coloque um JPEG com o número da conquista em `%LOCALAPPDATA%\ViceTrack\imagens`, como `1.jpg`. O script opcional `baixar-imagens.ps1` repõe os arquivos de imagem na pasta local.

## Tequila Classic e Native

1. No Tequila, ative **Achievements / Conquistas** nas opções do launcher. A captura local precisa estar ligada nos dois modos.
2. Com o jogo fechado, coloque `vicetrack.dll` na pasta `mods` do Tequila. Retire outras DLLs de conquistas para evitar avisos duplicados. Se desejar, desative apenas os avisos do Tequila.
3. Abra o jogo e pressione **F2**. O ViceTrack lê o arquivo compartilhado `<LARP_DATA_DIR>/7952987A/achievements.json` e atualiza o painel durante a partida.

O ViceTrack não altera os arquivos de conquistas ou saves do Tequila. O progresso anterior depende do que o Tequila conseguiu registrar ou recuperar ao carregar o save. Se o arquivo ainda não existir, confira se as conquistas locais estão ativadas e consulte `%LOCALAPPDATA%\ViceTrack\vicetrack.log`. O caminho padrão sem variável de ambiente é a pasta `data` portátil ou `%LOCALAPPDATA%\larp\data`.

## Ordenação e filtros

Use os controles acima dos cartões para alternar entre ordem original, raridade, Gamerscore e data. O controle de nível filtra bronze, prata, ouro e platina. O botão de direção alterna entre crescente e decrescente. As preferências ficam salvas localmente.

Os cartões desbloqueados mostram a data local quando disponível. O Tequila fornece a data registrada no arquivo de conquistas. No Larp, novas conquistas recebem a data em que o ViceTrack observa o desbloqueio. Datas antigas desconhecidas ficam no fim da ordenação por data.

## Catálogo e progresso

O [catálogo bilíngue](CATALOGO.md) lista 46 bronzes, 6 pratas, 2 ouros e 1 platina. As 54 conquistas base somam 1.000 G. A última vale 0 G e corresponde à Platina no PlayStation e à Mítica no Xbox.

Os títulos em português seguem o GTABase, e os títulos em inglês seguem o GamesRadar+. As descrições resumem os requisitos. [GTABase](https://www.gtabase.com/pt/artigos/gta-6/lista-de-conquistas-e-trofeus-do-gta-6-para-ps5-e-xbox-series-xs) · [GamesRadar+](https://www.gamesradar.com/games/grand-theft-auto/gta-6-trophy-achievement-list/)

O progresso, o idioma e os logs ficam em `%LOCALAPPDATA%\ViceTrack`. Para personalizar os textos, use `conquistas.pt-BR.tsv` ou `conquistas.en.tsv` na mesma pasta. Separe o ID, o título e a descrição opcional com tabulações.

## Desenvolvimento

- `cargo test --locked` testa o catálogo, o progresso, a decodificação das imagens e os eventos.
- `cargo run --locked --example previa -- previas` gera prévias dos menus e das notificações fora do jogo.
- `cargo run --locked --example inspecionar -- "<pasta do jogo>"` verifica as importações e exportações nos binários locais sem executá-los.

## Licença

O código-fonte do ViceTrack está sob a [licença MIT](LICENSE). Os [créditos dos assets](assets/CREDITS.md) registram a procedência das imagens e referências externas.
