# StreamLite

Cliente de streaming leve e moderno, feito em Rust + egui, com visual inspirado
no Jellyfin. Organiza sua mídia local em filmes, séries e animes, busca capas e
detalhes no TMDB e reproduz em players do sistema.

## Recursos

- **Biblioteca local**: adicione pastas e pontos de montagem; a varredura
  reconhece vídeos, ignora amostras/trailers e preserva a classificação dos
  itens entre atualizações.
- **Busca** em tempo real na biblioteca.
- **Home dinâmica**: banner, "Adicionados recentemente" e "Continue assistindo"
  usam sua mídia real (com exemplos apenas quando a biblioteca está vazia).
- **Detalhes + TMDB**: capa, sinopse, nota, duração, gêneros e elenco. Filmes e
  séries usam endpoints diferentes; o título do arquivo é limpo antes da busca.
- **Favoritos** guardados pelo caminho do arquivo.
- **Histórico** do que foi assistido (`~/.local/share/streamlite/history.json`).
- **DLNA/UPnP nativo**: descobre servidores na rede local (SSDP M-SEARCH),
  navega pelas pastas (ContentDirectory/Browse) e reproduz o vídeo direto da URL.
- **SMB/Samba nativo**: conecta com `smbclient`, navega pelo compartilhamento e
  baixa o vídeo para o cache antes de reproduzir. A senha nunca vai para o disco.

## Requisitos

- Rust (edição 2021) e as dependências de sistema do `eframe`.
- `smbclient` para o navegador SMB (`sudo apt install smbclient`).
- Um player: `mpv`, `vlc`, `haruna`, `celluloid`, `totem` ou `ffplay`. Se nenhum
  existir, o app tenta `xdg-open`.

## Compilar e executar

```bash
cd app
cargo build --release
./target/release/jellyfin-lite
```

## Captura de tela (automação)

```bash
./target/release/jellyfin-lite --screenshot /tmp/tela.png --frames 120
```

Desenha os quadros, salva um PNG e encerra. A janela abre sem roubar o foco.

## Onde ficam os dados

| O quê | Caminho |
|---|---|
| Fontes e biblioteca | `~/.local/share/streamlite/{sources,library,folders}.json` |
| Favoritos e histórico | `~/.local/share/streamlite/{favorites,history}.json` |
| Conexões SMB lembradas (sem senha) | `~/.config/streamlite/smb.json` |
| Token do TMDB | `~/.config/streamlite/tmdb_token` |
| Cache de imagens e vídeos SMB | `~/.cache/streamlite/` |

## Limitações conhecidas

- A reprodução usa players externos; não há progresso/retomada de posição.
- O SMB copia o arquivo para o cache local antes de tocar (o `ffmpeg` do sistema
  não abre `smb://` diretamente).
- DLNA depende de o servidor estar na mesma rede e responder M-SEARCH.
