//! Pure palette model. OPEN is a window accelerator, never a shell action.
pub(super) const OPEN: i32 = 9100;
pub(super) const PIN: i32 = 80;
pub(super) const LIMIT: usize = 15;
pub(super) fn shifted(key: i32) -> Option<i32> {
    match key {
        80 => Some(OPEN),
        68 => Some(PIN),
        _ => None,
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Command {
    Action(i32),
    Profile(i32),
    Exit,
}
#[derive(Clone)]
pub(super) struct Entry {
    pub label: String,
    pub cmd: Command,
    search: String,
}
pub(super) fn catalog(game: bool, pinned: bool) -> Vec<Entry> {
    use Command::*;
    let list = [
        (
            "Открыть библиотеку · История    Ctrl+H",
            "library history",
            Action(20),
        ),
        ("Открыть ресурсы", "resources memory", Action(7100)),
        ("Открыть настройки    Ctrl+,", "settings", Action(27)),
        ("Переключить Lite Home", "toggle lite home лёгкая главная новая вкладка", Action(super::lite_home::TOGGLE)),
        (
            if game {
                "Выключить Game Mode"
            } else {
                "Включить Game Mode"
            },
            "игровой режим",
            Action(7110),
        ),
        (
            "Профиль: Balanced",
            "profile сбалансированный",
            Profile(7104),
        ),
        ("Профиль: Minimal", "profile минимальный", Profile(7105)),
        ("Профиль: Game", "profile игровой", Profile(7106)),
        ("Профиль: Work", "profile рабочий", Profile(7107)),
        ("Освободить память", "free memory", Action(7102)),
        ("Новая вкладка    Ctrl+T", "new tab", Action(6)),
        ("Закрыть вкладку    Ctrl+W", "close tab", Action(8)),
        (
            if pinned {
                "Открепить вкладку    Ctrl+Shift+D"
            } else {
                "Закрепить вкладку    Ctrl+Shift+D"
            },
            "pin tab",
            Action(PIN),
        ),
        (
            "Восстановить закрытую вкладку    Ctrl+Shift+T",
            "reopen tab",
            Action(9),
        ),
        ("Открыть закладки", "bookmarks", Action(21)),
        ("Открыть загрузки    Ctrl+J", "downloads", Action(22)),
        ("Назад", "back", Action(1)),
        ("Вперёд", "forward вперед", Action(2)),
        ("Обновить / остановить    F5", "reload stop", Action(3)),
        ("Полный экран    F11", "fullscreen", Action(12)),
        ("Бюджет памяти · задать лимит", "set memory budget ram", Action(super::memory_budget::FOCUS)),
        ("Переключить Eco Mode", "toggle eco mode экономия батарея", Action(super::power_state::TOGGLE)),
        ("Скриншот страницы", "screenshot png", Action(9548)),
        ("Скриншот области", "capture region", Action(9648)),
        ("Режим чтения · Reader Mode", "article чтение", Action(9547)),
        ("Заметки", "notes записать", Action(9553)),
        ("Вертикальные вкладки", "vertical tabs слева", Action(9550)),
        ("Разделить экран · Split View", "split две вкладки", Action(9549)),
        ("Перевести выделенное", "translate перевод EN RU", Action(9551)),
        ("Кодинг", "coding terminal editor терминал редактор", Action(9545)),
        ("Открыть группы", "tab groups", Action(super::group_data::OPEN)),
        ("Тема: Тёмная", "theme dark", Action(7600)),
        ("Тема: Светлая", "theme light", Action(7601)),
        ("Тема: Системная", "theme system", Action(7602)),
        ("Тема: Пиксельная", "theme pixel", Action(7603)),
        ("Тема: Минимализм", "theme minimal", Action(7604)),
        ("Тема: Высокий контраст", "theme contrast", Action(7605)),
        ("Тема: Настроить…", "theme custom", Action(7606)),
        ("Поиск: DuckDuckGo", "search ddg поисковик", Action(7700)),
        ("Диагностика медиа", "media diagnostics codecs widevine spotify", Action(7800)),
        ("Настройки прокси", "proxy socks5 обход тспу", Action(7900)),
        ("Выход · закрыть окно", "quit exit", Exit),
    ];
    list.into_iter()
        .map(|(label, alias, cmd)| Entry {
            label: label.into(),
            cmd,
            search: format!("{label} {alias}").to_lowercase(),
        })
        .collect()
}
#[derive(Default)]
pub(super) struct Model {
    pub entries: Vec<Entry>,
    pub hits: Vec<usize>,
    pub selected: usize,
    pub query: String,
}
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Step {
    Stay,
    Cancel,
    Run(Command),
}
impl Model {
    pub fn new(game: bool, pinned: bool) -> Self {
        let entries = catalog(game, pinned);
        Self {
            hits: (0..entries.len()).collect(),
            entries,
            ..Default::default()
        }
    }
    pub fn filter(&mut self, text: &str) -> bool {
        let q = text.trim().to_lowercase();
        if self.query == q {
            return false;
        }
        self.query = q;
        self.selected = 0;
        self.hits.clear();
        self.hits.extend(
            self.entries
                .iter()
                .enumerate()
                .filter(|(_, e)| e.search.contains(&self.query))
                .map(|(i, _)| i),
        );
        true
    }
    pub fn visible(&self, rows: usize) -> std::ops::Range<usize> {
        let n = rows.clamp(1, LIMIT);
        let first = self.selected / n * n;
        first..(first + n).min(self.hits.len())
    }
    pub fn key(&mut self, key: i32) -> Step {
        match key {
            27 => return Step::Cancel,
            13 => {
                if let Some(&i) = self.hits.get(self.selected) {
                    return Step::Run(self.entries[i].cmd);
                }
            }
            38 => self.selected = self.selected.saturating_sub(1),
            40 => self.selected = (self.selected + 1).min(self.hits.len().saturating_sub(1)),
            _ => {}
        }
        Step::Stay
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use Command::*;
    fn model() -> Model {
        Model::new(false, false)
    }
    fn search(q: &str) -> Vec<Command> {
        let mut m = model();
        m.filter(q);
        m.hits.iter().map(|&i| m.entries[i].cmd).collect()
    }
    #[test]
    fn actions() {
        let all = search("");
        for id in [20, 7100, 27, 7110, 7102, 6, 8, 80] {
            assert!(all.contains(&Action(id)))
        }
        assert!(all.contains(&Exit))
    }
    #[test]
    fn english() {
        assert_eq!(search("lib"), [Action(20)])
    }
    #[test]
    fn game() {
        assert_eq!(search("game"), [Action(7110), Profile(7106)])
    }
    #[test]
    fn profiles() {
        assert_eq!(
            search("ПРОФИЛЬ"),
            [Profile(7104), Profile(7105), Profile(7106), Profile(7107)]
        )
    }
    #[test]
    fn empty() {
        assert_eq!(search("  ").len(), catalog(false,false).len())
    }
    #[test]
    fn case() {
        assert_eq!(search(" GAME "), search("game"))
    }
    #[test]
    fn missing() {
        let mut m = model();
        m.filter("zzzz");
        assert!(m.hits.is_empty());
        assert_eq!(m.key(13), Step::Stay)
    }
    #[test]
    fn hotkeys() {
        assert_eq!(shifted(80), Some(OPEN));
        assert_eq!(shifted(68), Some(80));
        assert_eq!(shifted(84), None)
    }
    #[test]
    fn cancel() {
        assert_eq!(model().key(27), Step::Cancel)
    }
    #[test]
    fn enter() {
        let mut m = model();
        m.key(40);
        assert_eq!(m.key(13), Step::Run(Action(7100)))
    }
    #[test]
    fn limit() {
        let mut m = model();
        assert_eq!(m.visible(20), 0..15);
        for _ in 1..m.hits.len() {
            m.key(40);
        }
        assert_eq!(m.visible(15), 30..m.hits.len());
        assert_eq!(m.key(13), Step::Run(Exit))
    }
    #[test]
    fn changed_only() {
        let mut m = model();
        m.key(40);
        assert!(m.filter("game"));
        assert!(!m.filter("Game"));
        assert_eq!(m.selected, 0);
        m.key(38);
        assert_eq!(m.selected, 0)
    }
    #[test]
    fn budget_command() {
        let mut m = model();
        m.filter("set memory budget");
        assert_eq!(m.key(13), Step::Run(Action(super::super::memory_budget::FOCUS)));
    }
    #[test]
    fn labels() {
        let m = Model::new(true, true);
        assert!(m.entries[4].label.contains("Выключить"));
        assert!(m.entries[12].label.contains("Открепить"))
    }
}

#[test]
fn theme_commands(){
 for i in 0..6 {
 let entry=catalog(false,false).into_iter().find(|e|e.cmd==Command::Action(7600+i)).unwrap();
 let t=super::lite_home::theme::Theme::preset(i as usize);
 assert_eq!(entry.label,format!("Тема: {}",super::lite_home::theme::NAMES[t.index()]));
 }
}
