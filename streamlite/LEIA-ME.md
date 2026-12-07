# StreamLite — pacote completo

## Conteúdo
- android-tv/            Código-fonte do app Android TV (Kotlin + Compose + Media3) JÁ com as mudanças novas
- desktop-rust/          App desktop em Rust (egui), sem os arquivos de backup
- prebuilt/streamlite-tv-debug-ANTIGO.apk   APK do repositório, compilado ANTES das mudanças (sem filtros nem próximo episódio)
- 0001-android-tv-*.patch   Mudanças novas em formato git (git am), caso queira aplicar no seu clone

## Compilar o APK novo (precisa do seu computador)
1. Instale JDK 17 ou 21 e o Android SDK (platforms;android-34, build-tools;34.0.0).
   O jeito mais fácil: instale o Android Studio e abra a pasta android-tv/.
2. Crie android-tv/local.properties com:  sdk.dir=/caminho/para/Android/Sdk
3. Na pasta android-tv:  ./gradlew assembleDebug
   (a 1ª vez baixa as dependências; precisa de internet)
4. APK gerado em android-tv/app/build/outputs/apk/debug/app-debug.apk

## Instalar na TV
- Ative Opções do desenvolvedor > Depuração USB/ADB na TV.
- adb connect IP_DA_TV:5555
- adb install -r app-debug.apk
- Abrir: adb shell am start -n com.streamlite.tv/.MainActivity

## Publicar no GitHub
git am 0001-*.patch   (na raiz do clone de kojaix/streamlite)  e depois  git push
