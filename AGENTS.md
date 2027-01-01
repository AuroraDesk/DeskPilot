# DeskPilot — правила работы

- Проект: DeskPilot (Windows, Rust + Tauri 2, интерфейс в `src-tauri/ui`). Репозиторий: https://github.com/AuroraDesk/DeskPilot (ветка `main`).
- **После каждого обновления DeskPilot обязательно публикуй обновление на GitHub:** коммит в `main`, `git push`, тег и GitHub Release `v<версия>` с ассетами `deskpilot.exe` и `latest.json` (плюс zip-сборка и архив исходников).
- Версия задаётся в `src-tauri/Cargo.toml` и `src-tauri/tauri.conf.json`; изменения фиксируй в `CHANGELOG.md`.
- Для сборки, манифеста, коммита, push и публикации релиза используй `scripts/publish-update.ps1`. Токен GitHub берётся из `GITHUB_TOKEN` или сохранённых учётных данных Git Credential Manager; никогда не коммить токены, `.secrets/` и `store/.env`.
- Git в проекте лежит в `.mingit\cmd\git.exe` (в PATH его может не быть).
- Перед сборкой останавливай запущенный `deskpilot.exe` (`target\release\deskpilot.exe` блокирует файл).
- После публикации проверь релиз через GitHub API: тег `v<версия>` и ассеты `deskpilot.exe`, `latest.json`.
