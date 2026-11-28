<p align="center">
  <img src="frontend/public/rybaq-logo.png" alt="" width="112" height="112">
</p>

<h1 align="center">RQTool</h1>

<p align="center">Настраиваемый прицел и быстрые сообщения в игровом чате для Windows.</p>

<p align="center">
  <a href="https://github.com/rybakic/RQTool/releases/latest/download/RQTool-Online-Setup.exe"><strong>Скачать для Windows x64</strong></a>
  ·
  <a href="https://github.com/rybakic/RQTool/releases">Все версии</a>
</p>

## Возможности

- **Прицел** — перекрестие или точка, цвет, обводка, поворот, Т-образная форма и скрытие при удержании ПКМ.
- **Окно игры** — прицел по центру выбранного окна или всего экрана.
- **Бинды** — отдельные сообщения для нескольких клавиш клавиатуры и двух боковых кнопок мыши. Бинды действуют в активном выбранном окне.

## Установка и обновления

Запустите `RQTool-Online-Setup.exe`. Онлайн-установщик получает актуальный стабильный релиз с GitHub даже при запуске ранее скачанной копии. Для установки без интернета используйте `rqtool-windows-x64.exe` из нужного релиза. Если WebView2 ещё отсутствует, для установки компонента понадобится интернет.

При запуске RQTool проверяет обновления. Если доступна новая версия, приложение предложит скачать и установить её. Подпись пакета проверяется перед установкой.

## Сборка из исходников

На Windows установите Rust, Node.js 24 и Visual Studio Build Tools с компонентами C++.

```powershell
cd frontend
npm ci
npx @tauri-apps/cli@2 build --bundles nsis
```

Установщик появится в `frontend/src-tauri/target/release/bundle/nsis`. Интерфейс написан на Angular и Taiga UI, приложение собрано на Tauri, движок — на Rust.

[Публикация релизов](release/README.md)
