# OBS Tiny 1.0

Две переносимые редакции для Windows x64 на libobs 33.0.3. Распакуйте выбранный архив целиком и запустите CMD-файл из его корня. [Скачать релиз](https://github.com/larpewryipewr/obs-tiny/releases/tag/v1.0)

| | Classic | Rust |
|---|---|---|
| Интерфейс | OBS Studio, сцены, микшер, трансляции RTMP | Небольшое окно записи на Rust и Win32 |
| Захват | Монитор, окно, игра, веб-камера | Основной монитор, системный звук, микрофон по выбору |
| Кодировщик | x264 low-CPU, Quick Sync доступен в настройках | Сначала Quick Sync, при отказе запуска — x264 ultrafast |
| Профиль | 832×468, 24 кадра/с, MKV | 832×468, 24 кадра/с, MKV |
| Предпросмотр | По умолчанию выключен | Окно записи без предпросмотра |

Обе редакции исключают Chromium/CEF, плагины вещательных плат, WebRTC и файлы отладки. В Rust отсутствует зависимость от Qt. Тема «не вайбкод всё сам» использует статичные изображения. [Инструкция](USAGE.txt)

## Сборка

Для сборки Rust под Windows x64 из Linux нужны Rust с целью `x86_64-pc-windows-gnu`, MinGW-w64 (GCC, dlltool и windres) и Python 3.11+. Исходники оформления и готовые изображения входят в репозиторий.

```sh
rustup target add x86_64-pc-windows-gnu
cargo build --manifest-path tiny/rust/Cargo.toml --release --locked --target x86_64-pc-windows-gnu
gh release download 33.0.3 -R obsproject/obs-studio -p 'OBS-Studio-33.0.3-Windows-x64.zip'
gh release download 2026-10-23 -R obsproject/obs-deps -p windows-deps-2026-10-23-x64.zip
unzip -q windows-deps-2026-10-23-x64.zip -d obs-deps
unzip -q OBS-Studio-33.0.3-Windows-x64.zip -d upstream
xwin --arch x86_64 splat --output sdk
python3 tiny/build_core.py sdk obs-deps upstream/bin/64bit core-build
python3 tiny/pack.py OBS-Studio-33.0.3-Windows-x64.zip tiny/rust/target/x86_64-pc-windows-gnu/release/obs-tiny.exe core-build/obs.dll dist
```

Для Classic нужны также Clang/LLD 19 и xwin. Ядро Classic собирается со списком модулей, которые входят в архив. Сборщик сверяет SHA-256 исходного ZIP и выбирает модули из официальных бинарных файлов. За основу взят тег 33.0.3, коммит `f2aa9ce69caa7239ef26660b5889de4f53d9880e`. Самопроверка Rust записывает трёхсекундный цветной кадр через libobs. Проверить получившийся файл можно с помощью ffprobe.

```powershell
bin\64bit\obs-tiny.exe --self-test
```

Оформление использует Lobe Icons, ревизия `5034719d101444e1e5931831bdc1a858c9111f8a`. Скрипт `art/render.py` обновляет изображения с помощью Pillow, CairoSVG и шрифта DejaVu Sans. [Лицензия иконок](art/LICENSE-lobe-icons)
