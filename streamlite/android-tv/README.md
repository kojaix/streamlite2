# StreamLite TV (Android TV)

Cliente de streaming leve para Android TV, inspirado no StreamLite para desktop.
Interface 100% D-pad, tema escuro, biblioteca local via Storage Access Framework,
navegação DLNA e player embutido com Media3/ExoPlayer.

## Recursos

- **Biblioteca local** — escolha pastas pelo seletor do Android (armazenamento
  interno, cartão SD, pendrive/HD USB). A varredura limpa nomes de arquivo
  (`S01E02`, `1080p`, `WEB-DL` etc.) e separa filmes de episódios.
- **Continuar assistindo** — posição salva a cada 5 s e ao sair do player,
  com retomada automática e barra de progresso nos cartões.
- **Filtros e próximo episódio** — a Biblioteca filtra por Todos/Filmes/Séries; ao
  terminar um episódio o player avança para o seguinte (temporada/episódio
  extraídos de `SxxExx`) e a Home sugere o próximo episódio em "Continuar assistindo".
- **DLNA/UPnP** — descoberta por SSDP (M-SEARCH) e navegação por
  ContentDirectory/SOAP, sem bibliotecas externas. Vídeos tocam direto no
  ExoPlayer via URL HTTP do servidor.
- **Player embutido** — Media3/ExoPlayer com controles do controle remoto
  (play/pause, avançar/voltar 10 s, legendas e faixas de áudio do aparelho).
- **Interface de TV** — cartões com foco ampliado, hero em destaque, telas de
  Biblioteca, Rede DLNA e Ajustes.

## Requisitos

- JDK 17 ou 21 (o build usa Java 17 como target).
- Android SDK com `platforms;android-34` e `build-tools;34.0.0`.
- Gradle 8.9+ (um wrapper pode ser gerado com `gradle wrapper --gradle-version 8.9`).

`local.properties` deve apontar para o SDK:

```properties
sdk.dir=/caminho/para/Android/Sdk
```

## Build

```bash
export JAVA_HOME=/caminho/para/jdk-21
export ANDROID_HOME=/caminho/para/Android/Sdk

./gradlew assembleDebug      # app/build/outputs/apk/debug/app-debug.apk
./gradlew assembleRelease    # release sem minificação
```

Instalar em um aparelho/emulador conectado:

```bash
adb install -r app/build/outputs/apk/debug/app-debug.apk
```

Emulador de Android TV (Android Studio → Device Manager → TV):
`adb shell am start -n com.streamlite.tv/.MainActivity`.

## Arquitetura

```
app/src/main/java/com/streamlite/tv/
├── MainActivity.kt          # entrada Compose
├── data/
│   ├── MediaModels.kt       # MediaEntry / PlayRequest
│   ├── LibraryRepository.kt # SAF + varredura + limpeza de títulos
│   ├── ResumeStore.kt       # histórico de posição (SharedPreferences)
│   ├── DlnaClient.kt        # SSDP + SOAP ContentDirectory
│   └── TvViewModel.kt       # estado, varredura, DLNA, progresso
└── ui/
    ├── App.kt               # navegação por pilha + mensagens
    ├── HomeScreen.kt        # destaque, continuar assistindo, recentes
    ├── LibraryScreen.kt     # grade da biblioteca
    ├── NetworkScreen.kt     # servidores e pastas DLNA
    ├── SettingsScreen.kt    # fontes, reprodução, sobre
    ├── PlayerScreen.kt      # player Media3 embutido
    ├── Components.kt        # cartões, botões, listas, estados vazios
    └── theme/Theme.kt       # tema escuro do StreamLite
```

Escolhas técnicas:

- **Compose for TV não é obrigatório** para este escopo: os componentes são
  próprios, com `focusable`/`onFocusChanged`, escala no foco e suporte a D-pad.
  Isso reduz dependências e mantém o APK leve.
- **Media3/ExoPlayer** em vez de libmpv/libVLC: Apache-2.0, decodificação por
  hardware, ciclo de vida simples e bom suporte a MKV/MP4/WebM/HLS.
- **SAF (DocumentFile)** em vez de caminhos absolutos: funciona com o modelo de
  armazenamento atual do Android e com armazenamento removível.
- **DLNA escrito à mão** (SSDP + SOAP) para não depender de Cling/jUPnP.

## Dados salvos

| O quê | Onde |
| --- | --- |
| Pastas autorizadas | `SharedPreferences("streamlite_tv")` |
| Posições de reprodução | `SharedPreferences("streamlite_tv_resume")` |

Não há conta, telemetria ou servidor próprio.

## Limitações atuais

- SMB ainda não implementado nesta versão (o desktop usa `smbclient`; no Android
  o plano é `smbj` + proxy HTTP local para o ExoPlayer).
- Sem integração TMDB/metadados e sem capas reais — os pôsteres são gradientes
  gerados a partir do título.
- AVI/WMV antigos podem não tocar se o aparelho não tiver decodificador; o
  ExoPlayer cobre MKV, MP4, WebM, TS e HLS na maioria das TVs.
- Legendas embutidas dependem do suporte do aparelho; faixas são selecionáveis
  nos controles do player.

## Próximos passos

1. SMB via `smbj` com proxy HTTP local e credenciais no `EncryptedSharedPreferences`.
2. Capas e sinopse via TMDB (mesma lógica do desktop).
3. Busca por voz (Leanback Search) e filtro por pasta.
4. Continue Watching entre fontes DLNA/SMB.
5. Ícone/banner adaptativos e publicação em loja interna.
