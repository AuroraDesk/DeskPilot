use serde::{Deserialize, Serialize};

/// Адрес GitHub API последнего релиза по умолчанию (работает и с приватным репозиторием при наличии токена).
pub const DEFAULT_UPDATE_FEED_URL: &str =
    "https://api.github.com/repos/AuroraDesk/DeskPilot/releases/latest";
/// Старый адрес по умолчанию — мигрируем на GitHub API.
const LEGACY_UPDATE_FEED_URL: &str =
    "https://github.com/AuroraDesk/DeskPilot/releases/latest/download/latest.json";

/// Цветовая схема окон.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum AppTheme {
    #[default]
    Dark,
    Light,
    /// Следовать теме Windows (prefers-color-scheme).
    System,
}

/// Сохранённый «свой» питомец (кастомизация или своя картинка).
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct PetPreset {
    pub name: String,
    pub kind: String,
    pub body_color: String,
    pub accent_color: String,
    pub accessory: String,
    pub image: String,
}

/// Пользовательский AI-агент (OpenAI-совместимый API по ключу).
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AiAgent {
    pub id: String,
    pub name: String,
    pub base_url: String,
    pub model: String,
    pub api_key: String,
    pub system_prompt: String,
}

/// Пользовательские настройки.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub hotkey: String,
    pub theme: AppTheme,
    pub roots: Vec<String>,
    pub file_extensions: Vec<String>,
    pub rule_interval_hours: u32,
    pub backup_interval_days: u32,
    /// Автоматически применять правила при появлении новых файлов в папках.
    pub rules_watch_enabled: bool,

    // --- Кастомизация интерфейса ---
    /// Акцентный цвет (пресет): teal | blue | violet | green | amber | rose.
    pub accent: String,
    /// Фон окна: off | mica | acrylic.
    pub backdrop: String,
    /// Анимации, свет за курсором и размытие фона.
    pub animations: bool,
    /// Масштаб интерфейса в процентах (90..130).
    pub zoom: u32,
    /// Максимум результатов поиска (5..50).
    pub search_limit: u32,
    /// Размер мини-панели (логические пиксели).
    pub panel_width: u32,
    pub panel_height: u32,

    // --- Свои цвета (HEX #RRGGBB; пустая строка — по умолчанию из темы) ---
    pub accent_color: String,
    pub accent_color2: String,
    pub text_color: String,
    pub bg_color: String,
    pub bg_color2: String,
    pub bg_gradient: bool,
    /// Угол градиента фона, градусы 0..360.
    pub bg_angle: u32,
    pub glow_color: String,
    /// Яркость свечения за курсором, 0..100.
    pub glow_strength: u32,
    /// Курсор: system | dot | ring | arrow.
    pub cursor: String,
    pub cursor_color: String,
    /// Размер курсора в пикселях (8..40).
    pub cursor_size: u32,

    // --- Плотность, панель, интеграции ---
    /// Плотность интерфейса: normal | compact.
    pub density: String,
    /// Шрифт интерфейса: system | segoe | georgia | consolas.
    pub font_family: String,
    /// Прозрачность мини-панели, % (60..100).
    pub panel_opacity: u32,
    /// Позиция мини-панели относительно иконки трея: auto | above | below.
    pub panel_position: String,
    /// Авто-тема по времени суток (день/ночь).
    pub auto_theme: bool,
    pub auto_theme_day: u32,
    pub auto_theme_night: u32,
    /// Использовать акцентный цвет Windows.
    pub use_windows_accent: bool,
    /// Максимум записей в истории буфера обмена.
    pub clip_limit: u32,

    /// Перехватывать Win+V для вызова нашей истории буфера (если не занято системой).
    pub win_v_clipboard: bool,
    /// Строка поиска в главном окне скрыта и всплывает при наведении на нижний край.
    pub search_autohide: bool,
    /// Пользователь прошёл приветственный экран (онбординг).
    pub onboarding_done: bool,

    // --- Индивидуальные горячие клавиши (пустая строка — действие отключено) ---
    /// История буфера обмена.
    pub hotkey_clipboard: String,
    /// Мини-панель у трея.
    pub hotkey_minipanel: String,
    /// Закрепить активное окно поверх.
    pub hotkey_topmost: String,
    /// Скриншот + OCR.
    pub hotkey_screenshot: String,
    /// Быстрая вставка сохранённого пароля.
    pub hotkey_passwords: String,
    /// Перехват Win+V для истории буфера (если включён флажок win_v_clipboard).
    pub hotkey_win_v: String,
    /// Макросы: начать/остановить запись.
    pub hotkey_macro_record: String,
    /// Макросы: воспроизвести последний макрос.
    pub hotkey_macro_play: String,
    /// Макросы: остановить запись/воспроизведение.
    pub hotkey_macro_stop: String,
    /// Оверлей быстрых инструментов (Quick Tools).
    pub hotkey_quick_tools: String,
    /// Голосовой режим (слушать и отвечать голосом).
    pub hotkey_voice: String,

    /// API-ключ VirusTotal для проверки скачанных файлов (необязательно, хранится локально).
    pub vt_api_key: String,
    /// Предлагать проверку нового файла в «Загрузках» на VirusTotal.
    pub vt_prompt_downloads: bool,
    /// Расширения файлов, которые не предлагается проверять (например, ".txt").
    pub vt_exclude_exts: Vec<String>,

    // --- Менеджер паролей ---
    /// Через сколько секунд очищать буфер после копирования пароля (0 — не очищать).
    pub pm_clip_clear_secs: u32,

    // --- Автообновление ---
    /// URL JSON-манифеста обновлений или GitHub API последнего релиза.
    pub update_feed_url: String,
    /// Токен GitHub для чтения приватного репозитория (хранится локально, необязательно).
    pub update_token: String,
    /// Автоматически проверять обновления при запуске и периодически.
    pub update_auto_check: bool,

    // --- Сейф файлов ---
    /// Автоблокировка сейфа по бездействию, минут (1..240).
    pub safe_auto_lock_minutes: u32,
    /// Скрыть раздел «Сейф» в боковой панели.
    pub safe_hidden: bool,
    /// Хэш PIN для открытия скрытого раздела (Argon2id; не пароль сейфа).
    pub safe_pin_hash: String,

    // --- Оптимизация ПК ---
    pub maintenance_enabled: bool,
    pub maintenance_interval_days: u32,
    pub maintenance_last_run: i64,

    // --- Рабочий стол DeskPilot (в стиле iTop Easy Desktop) ---
    /// Заменить стандартный рабочий стол: скрыть иконки Windows и показать боксы DeskPilot.
    pub desk_enabled: bool,

    // --- Заряд устройств (BatteryHub) ---
    /// Мониторинг заряда беспроводных устройств.
    pub battery_monitor_enabled: bool,
    /// Показывать компактную панель заряда у панели задач.
    pub battery_bar_enabled: bool,
    /// Панель заряда только на рабочем столе (не поверх обычных окон).
    pub battery_bar_desktop_only: bool,
    /// Порог низкого заряда, % (5..50).
    pub battery_low_threshold: u32,
    /// Критический порог заряда, % (5..battery_low_threshold).
    pub battery_critical_threshold: u32,
    /// Интервал опроса устройств, секунд (30..600).
    pub battery_poll_secs: u32,
    /// Размер и позиция компактной панели заряда (логические px; -1 — авто).
    pub battery_bar_width: u32,
    pub battery_bar_height: u32,
    pub battery_bar_x: i32,
    pub battery_bar_y: i32,

    // --- Питомцы рабочего стола ---
    /// Питомец виден на рабочем столе.
    pub pet_enabled: bool,
    /// Вид питомца: cat | fox | dragon | robot | custom.
    pub pet_kind: String,
    /// Масштаб питомца, % (60..140).
    pub pet_scale: u32,
    /// Питомец сам гуляет по рабочему столу.
    pub pet_wander: bool,
    /// Питомец только на рабочем столе (не поверх обычных окон).
    pub pet_desktop_only: bool,
    /// Последняя позиция окна питомца (экранные пиксели; -1 — авто).
    pub pet_x: i32,
    pub pet_y: i32,
    /// Имя питомца.
    pub pet_name: String,
    /// Основной цвет и акцент (HEX; пустая строка — из палитры вида).
    pub pet_body_color: String,
    pub pet_accent_color: String,
    /// Аксессуар: none | hat | glasses | crown | bow | headphones.
    pub pet_accessory: String,
    /// Путь к своему изображению питомца (для pet_kind = custom).
    pub pet_image: String,
    /// Сохранённые «свои» питомцы.
    pub pet_presets: Vec<PetPreset>,
    /// Скорость анимации питомца: slow | normal | fast.
    pub pet_speed: String,
    /// Звуковые реакции питомца при клике.
    pub pet_sound: bool,

    // --- Распознавание музыки ---
    /// Токен сервиса AudD (api.audd.io) для распознавания музыки по звуку.
    pub music_api_token: String,
    /// Источник звука для распознавания: loopback | mic.
    pub music_source: String,

    // --- Голосовой режим ---
    /// Провайдер AI: openai (OpenAI-совместимый, включает Ollama) | gigachat | yandexgpt.
    pub ai_provider: String,
    /// Базовый URL провайдера (пусто — стандартный для выбранного провайдера).
    pub ai_base_url: String,
    /// Название модели (пусто — модель по умолчанию).
    pub ai_model: String,
    /// API-ключ провайдера (для GigaChat — client_id:client_secret).
    pub ai_api_key: String,
    /// Folder ID для YandexGPT.
    pub ai_folder_id: String,
    /// Системная подсказка — характер голосового помощника.
    pub ai_system_prompt: String,
    /// API-ключ Yandex SpeechKit (распознавание речи и озвучка).
    pub stt_api_key: String,
    /// Озвучка ответов: auto | windows | yandex.
    pub tts_provider: String,
    /// Голос SpeechKit (alena, ermil, filipp, jane…).
    pub tts_voice: String,
    /// Движок распознавания речи: yandex (SpeechKit) | whisper (локальный whisper.cpp).
    pub stt_engine: String,
    /// Язык распознавания whisper.cpp (ru, en, auto…).
    pub stt_lang: String,
    /// Путь к whisper-cli.exe (whisper.cpp).
    pub whisper_exe: String,
    /// Путь к модели whisper.cpp (ggml-*.bin).
    pub whisper_model: String,
    /// Путь к piper.exe (локальный синтез речи Piper).
    pub piper_exe: String,
    /// Путь к голосу Piper (*.onnx).
    pub piper_model: String,
    /// Свои AI-агенты по API-ключу (OpenAI-совместимые).
    pub ai_agents: Vec<AiAgent>,
    /// Активный AI-агент голосового режима (id; пусто — встроенный провайдер).
    pub ai_agent: String,

    // --- Кастомизация рабочего стола DeskPilot: панель, боксы, виджеты ---
    /// Позиция панели страниц: bottom | top | left | right.
    pub desk_bar_position: String,
    /// Сворачивать панель в индикатор; раскрывается при наведении.
    pub desk_bar_collapse: bool,
    /// Прозрачность панели, % (35..100).
    pub desk_bar_opacity: u32,
    /// Масштаб панели, % (80..130).
    pub desk_bar_scale: u32,
    /// Автосворачивание боксов при уходе курсора (раскрываются при наведении).
    pub desk_boxes_hover_collapse: bool,
    /// Общая прозрачность виджетов, % (35..100); 100 — как настроено у каждого виджета.
    pub desk_widgets_opacity: u32,
    /// Автосворачивание виджетов при уходе курсора (раскрываются при наведении).
    pub desk_widgets_hover_collapse: bool,

    // --- Панель заряда устройств и Шазам ---
    /// Позиция панели заряда: corner (справа внизу) | bottom | top | left | right | custom.
    pub battery_bar_position: String,
    /// Сворачивать панель заряда в индикатор и раскрывать при наведении.
    pub battery_bar_collapse: bool,
    /// Прозрачность панели заряда, % (1..100).
    pub battery_bar_opacity: u32,
    /// Горячая клавиша «Шазам» (распознавание музыки по звуку).
    pub hotkey_shazam: String,
    /// Горячая клавиша «Изменить голос» (окно изменения голоса).
    pub hotkey_voicefx: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            hotkey: "Ctrl+Space".into(),
            theme: AppTheme::Dark,
            roots: vec!["Downloads".into(), "Desktop".into(), "Documents".into()],
            file_extensions: vec![
                ".exe", ".lnk", ".bat", ".cmd", ".msc",
                ".txt", ".md", ".csv", ".json", ".xml",
                ".doc", ".docx", ".xls", ".xlsx", ".ppt", ".pptx", ".pdf",
                ".png", ".jpg", ".jpeg", ".gif", ".bmp", ".webp", ".svg",
                ".zip", ".7z", ".rar",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            rule_interval_hours: 1,
            backup_interval_days: 1,
            rules_watch_enabled: false,
            accent: "teal".into(),
            backdrop: "off".into(),
            animations: true,
            zoom: 100,
            search_limit: 30,
            panel_width: 400,
            panel_height: 600,
            accent_color: String::new(),
            accent_color2: String::new(),
            text_color: String::new(),
            bg_color: String::new(),
            bg_color2: String::new(),
            bg_gradient: true,
            bg_angle: 180,
            glow_color: String::new(),
            glow_strength: 45,
            cursor: "system".into(),
            cursor_color: String::new(),
            cursor_size: 18,
            density: "normal".into(),
            font_family: "system".into(),
            panel_opacity: 94,
            panel_position: "auto".into(),
            auto_theme: false,
            auto_theme_day: 8,
            auto_theme_night: 20,
            use_windows_accent: false,
            clip_limit: 500,
            win_v_clipboard: true,
            search_autohide: true,
            onboarding_done: false,
            hotkey_clipboard: "Ctrl+Shift+V".into(),
            hotkey_minipanel: "Ctrl+Shift+Space".into(),
            hotkey_topmost: "Ctrl+Shift+T".into(),
            hotkey_screenshot: "Ctrl+Shift+S".into(),
            hotkey_passwords: "Ctrl+Shift+P".into(),
            hotkey_win_v: "Super+V".into(),
            hotkey_macro_record: "Ctrl+Alt+R".into(),
            hotkey_macro_play: "Ctrl+Alt+P".into(),
            hotkey_macro_stop: "Ctrl+Alt+S".into(),
            hotkey_quick_tools: "Ctrl+Alt+Space".into(),
            hotkey_voice: "Ctrl+Alt+V".into(),
            vt_api_key: String::new(),
            vt_prompt_downloads: true,
            vt_exclude_exts: Vec::new(),
            pm_clip_clear_secs: 30,
            update_feed_url: DEFAULT_UPDATE_FEED_URL.into(),
            update_token: String::new(),
            update_auto_check: true,
            safe_auto_lock_minutes: 5,
            safe_hidden: false,
            safe_pin_hash: String::new(),
            maintenance_enabled: false,
            maintenance_interval_days: 7,
            maintenance_last_run: 0,
            desk_enabled: false,
            battery_monitor_enabled: true,
            battery_bar_enabled: true,
            battery_bar_desktop_only: true,
            battery_low_threshold: 20,
            battery_critical_threshold: 10,
            battery_poll_secs: 60,
            battery_bar_width: 320,
            battery_bar_height: 54,
            battery_bar_x: -1,
            battery_bar_y: -1,
            pet_enabled: false,
            pet_kind: "cat".into(),
            pet_scale: 100,
            pet_wander: true,
            pet_desktop_only: true,
            pet_x: -1,
            pet_y: -1,
            pet_name: String::new(),
            pet_body_color: String::new(),
            pet_accent_color: String::new(),
            pet_accessory: "none".into(),
            pet_image: String::new(),
            pet_presets: Vec::new(),
            pet_speed: "normal".into(),
            pet_sound: false,
            music_api_token: String::new(),
            music_source: "loopback".into(),
            ai_provider: "openai".into(),
            ai_base_url: String::new(),
            ai_model: String::new(),
            ai_api_key: String::new(),
            ai_folder_id: String::new(),
            ai_system_prompt: String::new(),
            stt_api_key: String::new(),
            tts_provider: "auto".into(),
            tts_voice: String::new(),
            stt_engine: "yandex".into(),
            stt_lang: "ru".into(),
            whisper_exe: String::new(),
            whisper_model: String::new(),
            piper_exe: String::new(),
            piper_model: String::new(),
            ai_agents: Vec::new(),
            ai_agent: String::new(),
            desk_bar_position: "bottom".into(),
            desk_bar_collapse: false,
            desk_bar_opacity: 94,
            desk_bar_scale: 100,
            desk_boxes_hover_collapse: false,
            desk_widgets_opacity: 100,
            desk_widgets_hover_collapse: false,
            battery_bar_position: "corner".into(),
            battery_bar_collapse: false,
            battery_bar_opacity: 94,
            hotkey_shazam: "Ctrl+Alt+M".into(),
            hotkey_voicefx: "Ctrl+Alt+G".into(),
        }
    }
}

/// Нормализует HEX-цвет (#RRGGBB / #RGB) к нижнему регистру; "" — авто;
/// всё невалидное превращается в "".
fn normalize_hex(v: &str) -> String {
    let t = v.trim().to_lowercase();
    if t.is_empty() {
        return String::new();
    }
    let h = t.strip_prefix('#').unwrap_or(&t);
    if h.len() == 6 && h.chars().all(|c| c.is_ascii_hexdigit()) {
        format!("#{h}")
    } else if h.len() == 3 && h.chars().all(|c| c.is_ascii_hexdigit()) {
        let mut out = String::from("#");
        for ch in h.chars() {
            out.push(ch);
            out.push(ch);
        }
        out
    } else {
        String::new()
    }
}

impl AppSettings {
    /// Приводит числовые настройки к допустимым диапазонам.
    pub fn sanitized(mut self) -> Self {
        self.zoom = self.zoom.clamp(85, 135);
        self.search_limit = self.search_limit.clamp(5, 50);
        self.panel_width = self.panel_width.clamp(340, 560);
        self.panel_height = self.panel_height.clamp(420, 820);
        if !matches!(self.accent.as_str(), "teal" | "blue" | "violet" | "green" | "amber" | "rose") {
            self.accent = "teal".into();
        }
        if !matches!(self.backdrop.as_str(), "off" | "mica" | "acrylic") {
            self.backdrop = "off".into();
        }
        // Пустое сочетание — действие отключено (пользователь может удалить
        // назначение клавиш в настройках).
        self.hotkey = self.hotkey.trim().to_string();
        self.accent_color = normalize_hex(&self.accent_color);
        self.accent_color2 = normalize_hex(&self.accent_color2);
        self.text_color = normalize_hex(&self.text_color);
        self.bg_color = normalize_hex(&self.bg_color);
        self.bg_color2 = normalize_hex(&self.bg_color2);
        self.glow_color = normalize_hex(&self.glow_color);
        self.cursor_color = normalize_hex(&self.cursor_color);
        self.bg_angle %= 360;
        self.glow_strength = self.glow_strength.min(100);
        self.cursor_size = self.cursor_size.clamp(8, 40);
        if !matches!(self.cursor.as_str(), "system" | "dot" | "ring" | "arrow") {
            self.cursor = "system".into();
        }
        if !matches!(self.density.as_str(), "normal" | "compact") {
            self.density = "normal".into();
        }
        if !matches!(self.font_family.as_str(), "system" | "segoe" | "georgia" | "consolas") {
            self.font_family = "system".into();
        }
        if !matches!(self.panel_position.as_str(), "auto" | "above" | "below") {
            self.panel_position = "auto".into();
        }
        self.panel_opacity = self.panel_opacity.clamp(60, 100);
        self.auto_theme_day = self.auto_theme_day.min(23);
        self.auto_theme_night = self.auto_theme_night.min(23);
        self.clip_limit = self.clip_limit.clamp(50, 2000);
        self.hotkey_clipboard = self.hotkey_clipboard.trim().to_string();
        self.hotkey_minipanel = self.hotkey_minipanel.trim().to_string();
        self.hotkey_topmost = self.hotkey_topmost.trim().to_string();
        self.hotkey_screenshot = self.hotkey_screenshot.trim().to_string();
        self.hotkey_passwords = self.hotkey_passwords.trim().to_string();
        self.hotkey_win_v = self.hotkey_win_v.trim().to_string();
        self.hotkey_macro_record = self.hotkey_macro_record.trim().to_string();
        self.hotkey_macro_play = self.hotkey_macro_play.trim().to_string();
        self.hotkey_macro_stop = self.hotkey_macro_stop.trim().to_string();
        self.hotkey_quick_tools = self.hotkey_quick_tools.trim().to_string();
        self.hotkey_voice = self.hotkey_voice.trim().to_string();
        self.music_api_token = self.music_api_token.trim().to_string();
        if !matches!(self.music_source.as_str(), "loopback" | "mic") {
            self.music_source = "loopback".into();
        }
        if !matches!(self.ai_provider.as_str(), "openai" | "gigachat" | "yandexgpt") {
            self.ai_provider = "openai".into();
        }
        self.ai_base_url = self.ai_base_url.trim().to_string();
        self.ai_model = self.ai_model.trim().to_string();
        self.ai_api_key = self.ai_api_key.trim().to_string();
        self.ai_folder_id = self.ai_folder_id.trim().to_string();
        self.ai_system_prompt = self.ai_system_prompt.trim().chars().take(2000).collect();
        self.stt_api_key = self.stt_api_key.trim().to_string();
        if !matches!(self.tts_provider.as_str(), "auto" | "windows" | "yandex" | "piper") {
            self.tts_provider = "auto".into();
        }
        self.tts_voice = self.tts_voice.trim().chars().take(40).collect();
        if !matches!(self.stt_engine.as_str(), "yandex" | "whisper") {
            self.stt_engine = "yandex".into();
        }
        self.stt_lang = self.stt_lang.trim().chars().take(10).collect();
        if self.stt_lang.is_empty() {
            self.stt_lang = "ru".into();
        }
        self.whisper_exe = self.whisper_exe.trim().chars().take(500).collect();
        self.whisper_model = self.whisper_model.trim().chars().take(500).collect();
        self.piper_exe = self.piper_exe.trim().chars().take(500).collect();
        self.piper_model = self.piper_model.trim().chars().take(500).collect();
        self.ai_agent = self.ai_agent.trim().chars().take(80).collect();
        let mut agents: Vec<AiAgent> = Vec::new();
        let mut seen_ids: Vec<String> = Vec::new();
        for a in self.ai_agents.into_iter().take(30) {
            let mut a = a;
            a.id = a.id.trim().chars().take(80).collect();
            a.name = a.name.trim().chars().take(80).collect();
            a.base_url = a.base_url.trim().trim_end_matches('/').chars().take(400).collect();
            a.model = a.model.trim().chars().take(100).collect();
            a.api_key = a.api_key.trim().chars().take(600).collect();
            a.system_prompt = a.system_prompt.trim().chars().take(2000).collect();
            if a.name.is_empty() && a.base_url.is_empty() {
                continue;
            }
            if a.name.is_empty() {
                a.name = if a.model.is_empty() { "AI-агент".into() } else { a.model.clone() };
            }
            if a.id.is_empty() || seen_ids.contains(&a.id) {
                let base = if a.id.is_empty() { format!("agent-{}", agents.len() + 1) } else { a.id.clone() };
                let mut id = base.clone();
                let mut n = 1;
                while seen_ids.contains(&id) {
                    n += 1;
                    id = format!("{base}-{n}");
                }
                a.id = id;
            }
            seen_ids.push(a.id.clone());
            agents.push(a);
        }
        self.ai_agents = agents;
        self.vt_api_key = self.vt_api_key.trim().to_string();
        let exts: Vec<String> = self
            .vt_exclude_exts
            .iter()
            .map(|s| {
                let t = s.trim().to_lowercase();
                if t.is_empty() || t.starts_with('.') {
                    t
                } else {
                    format!(".{t}")
                }
            })
            .filter(|s| s.len() > 1 && s.len() <= 16)
            .collect();
        let mut uniq: Vec<String> = Vec::new();
        for e in exts {
            if !uniq.contains(&e) {
                uniq.push(e);
            }
        }
        uniq.truncate(50);
        self.vt_exclude_exts = uniq;
        self.pm_clip_clear_secs = self.pm_clip_clear_secs.min(600);
        self.update_feed_url = self.update_feed_url.trim().chars().take(500).collect();
        if self.update_feed_url == LEGACY_UPDATE_FEED_URL {
            self.update_feed_url = DEFAULT_UPDATE_FEED_URL.into();
        }
        self.update_token = self.update_token.trim().chars().take(500).collect();
        self.safe_auto_lock_minutes = self.safe_auto_lock_minutes.clamp(1, 240);
        self.safe_pin_hash = self.safe_pin_hash.trim().chars().take(300).collect();
        self.maintenance_interval_days = self.maintenance_interval_days.clamp(1, 90);
        self.battery_low_threshold = self.battery_low_threshold.clamp(5, 50);
        self.battery_critical_threshold = self.battery_critical_threshold.clamp(5, self.battery_low_threshold);
        self.battery_poll_secs = self.battery_poll_secs.clamp(30, 600);
        self.battery_bar_width = self.battery_bar_width.clamp(220, 720);
        self.battery_bar_height = self.battery_bar_height.clamp(36, 140);
        if !matches!(self.pet_kind.as_str(), "cat" | "fox" | "dragon" | "robot" | "custom") {
            self.pet_kind = "cat".into();
        }
        self.pet_scale = self.pet_scale.clamp(60, 140);
        self.pet_name = self.pet_name.trim().chars().take(32).collect();
        self.pet_body_color = normalize_hex(&self.pet_body_color);
        self.pet_accent_color = normalize_hex(&self.pet_accent_color);
        if !matches!(
            self.pet_accessory.as_str(),
            "none" | "hat" | "glasses" | "crown" | "bow" | "headphones"
        ) {
            self.pet_accessory = "none".into();
        }
        self.pet_image = self.pet_image.trim().chars().take(500).collect();
        if self.pet_kind == "custom" && self.pet_image.is_empty() {
            self.pet_kind = "cat".into();
        }
        if !matches!(self.pet_speed.as_str(), "slow" | "normal" | "fast") {
            self.pet_speed = "normal".into();
        }
        self.pet_presets.truncate(24);
        for p in &mut self.pet_presets {
            p.name = p.name.trim().chars().take(32).collect();
            if p.name.is_empty() {
                p.name = "Мой питомец".into();
            }
            if !matches!(p.kind.as_str(), "cat" | "fox" | "dragon" | "robot" | "custom") {
                p.kind = "cat".into();
            }
            p.body_color = normalize_hex(&p.body_color);
            p.accent_color = normalize_hex(&p.accent_color);
            if !matches!(
                p.accessory.as_str(),
                "none" | "hat" | "glasses" | "crown" | "bow" | "headphones"
            ) {
                p.accessory = "none".into();
            }
            p.image = p.image.trim().chars().take(500).collect();
            if p.kind == "custom" && p.image.is_empty() {
                p.kind = "cat".into();
            }
        }
        // Кастомизация рабочего стола: панель страниц, боксы и виджеты.
        if !matches!(self.desk_bar_position.as_str(), "bottom" | "top" | "left" | "right") {
            self.desk_bar_position = "bottom".into();
        }
        self.desk_bar_opacity = self.desk_bar_opacity.clamp(35, 100);
        self.desk_bar_scale = self.desk_bar_scale.clamp(80, 130);
        self.desk_widgets_opacity = self.desk_widgets_opacity.clamp(1, 100);
        if !matches!(self.battery_bar_position.as_str(), "corner" | "bottom" | "top" | "left" | "right" | "custom") {
            self.battery_bar_position = "corner".into();
        }
        self.battery_bar_opacity = self.battery_bar_opacity.clamp(1, 100);
        self.hotkey_shazam = self.hotkey_shazam.trim().to_string();
        self.hotkey_voicefx = self.hotkey_voicefx.trim().to_string();
        self
    }
}

#[tauri::command]
pub fn cmd_settings() -> AppSettings {
    AppSettings::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_only_defaults_true_for_pet_and_battery_bar() {
        let s = AppSettings::default();
        assert!(s.pet_desktop_only);
        assert!(s.battery_bar_desktop_only);
        // Старые настройки без новых полей получают значения по умолчанию (true).
        let old = r#"{"hotkey":"Ctrl+Space","theme":"Dark"}"#;
        let parsed: AppSettings = serde_json::from_str(old).unwrap();
        assert!(parsed.pet_desktop_only);
        assert!(parsed.battery_bar_desktop_only);
    }

    #[test]
    fn quick_tools_hotkey_has_default_and_old_settings_fallback() {
        let s = AppSettings::default();
        assert_eq!(s.hotkey_quick_tools, "Ctrl+Alt+Space");
        // Старые настройки без нового поля получают сочетание по умолчанию.
        let old = r#"{"hotkey":"Ctrl+Space","theme":"Dark"}"#;
        let parsed: AppSettings = serde_json::from_str(old).unwrap();
        assert_eq!(parsed.hotkey_quick_tools, "Ctrl+Alt+Space");
    }

    #[test]
    fn music_and_voice_defaults_survive_old_settings() {
        let s = AppSettings::default();
        assert_eq!(s.hotkey_voice, "Ctrl+Alt+V");
        assert_eq!(s.music_source, "loopback");
        assert_eq!(s.ai_provider, "openai");
        assert_eq!(s.tts_provider, "auto");
        // Старые настройки без новых полей получают значения по умолчанию.
        let old = r#"{"hotkey":"Ctrl+Space","theme":"Dark"}"#;
        let parsed: AppSettings = serde_json::from_str(old).unwrap();
        assert_eq!(parsed.hotkey_voice, "Ctrl+Alt+V");
        assert_eq!(parsed.ai_provider, "openai");
        // Невалидные значения нормализуются.
        let mut s2 = AppSettings::default();
        s2.music_source = "bad".into();
        s2.ai_provider = "bad".into();
        s2.tts_provider = "bad".into();
        let s2 = s2.sanitized();
        assert_eq!(s2.music_source, "loopback");
        assert_eq!(s2.ai_provider, "openai");
        assert_eq!(s2.tts_provider, "auto");
    }

    #[test]
    fn local_voice_engines_and_agents_are_sanitized() {
        let s = AppSettings::default();
        assert_eq!(s.stt_engine, "yandex");
        assert_eq!(s.stt_lang, "ru");
        assert!(s.ai_agents.is_empty());
        assert!(s.ai_agent.is_empty());
        // Старые настройки без новых полей получают значения по умолчанию.
        let old = r#"{"hotkey":"Ctrl+Space","theme":"Dark"}"#;
        let parsed: AppSettings = serde_json::from_str(old).unwrap();
        assert_eq!(parsed.stt_engine, "yandex");
        assert_eq!(parsed.stt_lang, "ru");
        assert!(parsed.ai_agents.is_empty());

        let mut s2 = AppSettings::default();
        s2.stt_engine = "whisper".into();
        s2.tts_provider = "piper".into();
        s2.stt_lang = "".into();
        s2.whisper_exe = "  C:\\whisper\\whisper-cli.exe  ".into();
        s2.ai_agent = " a1 ".into();
        s2.ai_agents = vec![
            AiAgent {
                id: "".into(),
                name: " Мой агент ".into(),
                base_url: " https://api.example.com/v1/ ".into(),
                model: " gpt-4o-mini ".into(),
                api_key: " sk-test ".into(),
                system_prompt: " Будь краток ".into(),
            },
            AiAgent {
                id: "".into(),
                name: "Второй".into(),
                base_url: "https://api2.example.com/v1".into(),
                model: "m2".into(),
                api_key: "".into(),
                system_prompt: "".into(),
            },
            AiAgent { id: "".into(), name: "".into(), base_url: "".into(), model: "".into(), api_key: "".into(), system_prompt: "".into() },
        ];
        let s2 = s2.sanitized();
        assert_eq!(s2.stt_engine, "whisper");
        assert_eq!(s2.tts_provider, "piper");
        assert_eq!(s2.stt_lang, "ru");
        assert_eq!(s2.whisper_exe, "C:\\whisper\\whisper-cli.exe");
        assert_eq!(s2.ai_agent, "a1");
        assert_eq!(s2.ai_agents.len(), 2);
        assert_eq!(s2.ai_agents[0].name, "Мой агент");
        assert_eq!(s2.ai_agents[0].base_url, "https://api.example.com/v1");
        assert_eq!(s2.ai_agents[0].api_key, "sk-test");
        assert_eq!(s2.ai_agents[0].system_prompt, "Будь краток");
        assert!(!s2.ai_agents[0].id.is_empty());
        assert_ne!(s2.ai_agents[0].id, s2.ai_agents[1].id);

        let mut bad = AppSettings::default();
        bad.stt_engine = "bad".into();
        bad.tts_provider = "bad".into();
        let bad = bad.sanitized();
        assert_eq!(bad.stt_engine, "yandex");
        assert_eq!(bad.tts_provider, "auto");
    }

    #[test]
    fn desk_customization_defaults_and_sanitize() {
        let s = AppSettings::default();
        assert_eq!(s.desk_bar_position, "bottom");
        assert!(!s.desk_bar_collapse);
        assert_eq!(s.desk_bar_opacity, 94);
        assert_eq!(s.desk_bar_scale, 100);
        assert!(!s.desk_boxes_hover_collapse);
        assert_eq!(s.desk_widgets_opacity, 100);
        assert!(!s.desk_widgets_hover_collapse);
        assert_eq!(s.battery_bar_position, "corner");
        assert!(!s.battery_bar_collapse);
        assert_eq!(s.battery_bar_opacity, 94);
        assert_eq!(s.hotkey_shazam, "Ctrl+Alt+M");
        assert_eq!(s.hotkey_voicefx, "Ctrl+Alt+G");
        // Старые настройки без новых полей получают значения по умолчанию.
        let old: AppSettings = serde_json::from_str(r#"{"hotkey":"Ctrl+Space"}"#).unwrap();
        assert_eq!(old.desk_bar_position, "bottom");
        assert_eq!(old.desk_bar_opacity, 94);
        assert_eq!(old.desk_widgets_opacity, 100);
        assert_eq!(old.battery_bar_position, "corner");
        assert_eq!(old.hotkey_shazam, "Ctrl+Alt+M");
        assert_eq!(old.hotkey_voicefx, "Ctrl+Alt+G");

        let mut bad = AppSettings::default();
        bad.desk_bar_position = "diagonal".into();
        bad.desk_bar_opacity = 10;
        bad.desk_bar_scale = 500;
        bad.desk_widgets_opacity = 0;
        bad.battery_bar_position = "somewhere".into();
        bad.battery_bar_opacity = 0;
        let s2 = bad.sanitized();
        assert_eq!(s2.desk_bar_position, "bottom");
        assert_eq!(s2.desk_bar_opacity, 35);
        assert_eq!(s2.desk_bar_scale, 130);
        assert_eq!(s2.desk_widgets_opacity, 1);
        assert_eq!(s2.battery_bar_position, "corner");
        assert_eq!(s2.battery_bar_opacity, 1);
        // Прозрачность виджетов и боксов может доходить до 1% (почти полностью прозрачные).
        let mut low = AppSettings::default();
        low.desk_widgets_opacity = 1;
        assert_eq!(low.sanitized().desk_widgets_opacity, 1);
    }
}
