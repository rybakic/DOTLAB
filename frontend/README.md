# DOTLAB — Angular

Angular-интерфейс DOTLAB. В настольном режиме Tauri запускает существующий Rust-движок и передаёт ему команды настройки прицела, выбора окна и управления захватом. В браузере работает локальный предпросмотр.

## Настольный режим

Закройте старое окно DOTLAB перед запуском. Из корня проекта выполните:

```powershell
cd frontend
npm.cmd ci
npx.cmd @tauri-apps/cli@2 dev
```

Для релизной сборки из папки `frontend` выполните:

```powershell
npx.cmd @tauri-apps/cli@2 build --no-bundle
.\src-tauri\target\release\rybaq-desktop.exe
```

Tauri собирает Angular и Rust-движок вместе. Для запуска нужен только `rybaq-desktop.exe` и установленный WebView2. Настройки продолжают храниться в `%LOCALAPPDATA%\Crosshair Rust\crosshair.json`.

## Предпросмотр в браузере

В папке `frontend` выполните:

```powershell
npm.cmd ci
npm.cmd start
```

Откройте `http://localhost:4200`. Для production-сборки используйте `npm.cmd run build`.

Taiga UI уже добавлена в зависимости и конфигурацию проекта.
