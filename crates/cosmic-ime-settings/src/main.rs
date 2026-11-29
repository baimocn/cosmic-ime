use cosmic::app::{Core, Settings, Task};
use cosmic::iced::{Alignment, Length, Size};
use cosmic::widget::{
    button, container, divider, scrollable, text, text_input, toggler, Column, Row,
};
use cosmic::Element;
use cosmic_ime_common::app_rules::{self, AppRule};
use cosmic_ime_common::dbus_ime;
use cosmic_ime_common::git_sync;
use cosmic_ime_common::phrases::{self, CustomPhrase};
use cosmic_ime_common::rime_advanced::{self, AdvancedRimeConfig, LearnedWord};
use cosmic_ime_common::scel::{
    default_rime_dir, import_scel_file, sanitize_dict_id, sync_merged_dict_index,
};
use cosmic_ime_common::settings_store::{self, HealthCheckItem, ImeSettings};
use std::fs;
use std::path::PathBuf;

const APP_ID: &str = "io.github.cosmic_ime.Settings";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum NavPage {
    #[default]
    General,
    FuzzySpacer,
    Phrases,
    UserDict,
    CellDicts,
    AppRules,
    SyncHealth,
}

#[derive(Clone, Debug)]
enum Message {
    SelectPage(NavPage),
    ToggleCloud(bool),
    SetProvider(String),
    FontFamilyChanged(String),
    FontSizeDelta(i32),
    PageSizeDelta(i32),
    SaveGeneral,
    DeployRime,
    ToggleCnEnSpacer(bool),
    ToggleFuzzy(&'static str, bool),
    SaveAdvanced,
    NewPhraseText(String),
    NewPhraseCode(String),
    AddPhrase,
    RemovePhrase(usize),
    SavePhrases,
    UserDictQueryChanged(String),
    RefreshUserDict,
    ForgetLearned(String, String),
    ScelPathChanged(String),
    ScelNameChanged(String),
    ImportScel,
    RemoveCellDict(String),
    NewAppIdChanged(String),
    NewAppAsciiToggled(bool),
    AddAppRule,
    ToggleAppRule(usize),
    RemoveAppRule(usize),
    SaveAppRules,
    GitRemoteChanged(String),
    SaveAndSyncGit,
    RefreshHealth,
}

struct SettingsApp {
    core: Core,
    page: NavPage,
    settings: ImeSettings,
    advanced: AdvancedRimeConfig,
    phrases: Vec<CustomPhrase>,
    new_phrase_text: String,
    new_phrase_code: String,
    learned_words: Vec<LearnedWord>,
    learned_query: String,
    cell_dicts: Vec<String>,
    scel_path: String,
    scel_name: String,
    app_rules: Vec<AppRule>,
    new_app_id: String,
    new_app_ascii: bool,
    health: Vec<HealthCheckItem>,
    banner: String,
}

impl SettingsApp {
    fn reload_cell_dicts(&mut self) {
        self.cell_dicts = sync_merged_dict_index(&default_rime_dir())
            .unwrap_or_default()
            .into_iter()
            .map(|s| s.trim_start_matches("cn_dicts/cell/").to_string())
            .collect();
    }

    fn view_general(&self) -> Element<'_, Message> {
        let provider_btn = |name: &'static str| {
            let b = button::standard(name).on_press(Message::SetProvider(name.to_string()));
            if self.settings.cloud_provider == name {
                b.class(cosmic::theme::Button::Suggested)
            } else {
                b
            }
        };

        Column::new()
            .spacing(14)
            .push(text::title3("常规、外观与云拼音"))
            .push(divider::horizontal::default())
            .push(
                Row::new()
                    .spacing(12)
                    .align_y(Alignment::Center)
                    .push(text::body("启用异步云拼音候选（第 2 位，带「云」标）").width(Length::Fill))
                    .push(toggler(self.settings.cloud_enabled).on_toggle(Message::ToggleCloud)),
            )
            .push(
                Row::new()
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .push(text::body("云拼音服务商").width(Length::Fill))
                    .push(provider_btn("Google"))
                    .push(provider_btn("Baidu")),
            )
            .push(
                Row::new()
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .push(text::body("每页候选词数量").width(Length::Fill))
                    .push(button::standard("-").on_press(Message::PageSizeDelta(-1)))
                    .push(text::body(format!("{}", self.settings.page_size)))
                    .push(button::standard("+").on_press(Message::PageSizeDelta(1))),
            )
            .push(divider::horizontal::default())
            .push(
                Row::new()
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .push(text::body("候选框字体").width(Length::Fixed(110.0)))
                    .push(
                        text_input("Noto Sans CJK SC", &self.settings.font_family)
                            .on_input(Message::FontFamilyChanged),
                    ),
            )
            .push(
                Row::new()
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .push(text::body("候选框字号").width(Length::Fill))
                    .push(button::standard("-").on_press(Message::FontSizeDelta(-1)))
                    .push(text::body(format!("{} pt", self.settings.font_size)))
                    .push(button::standard("+").on_press(Message::FontSizeDelta(1))),
            )
            .push(text::caption(
                "外观深浅色与强调色自动实时跟随 COSMIC 系统主题，无需手动切换。",
            ))
            .push(
                Row::new()
                    .spacing(10)
                    .push(
                        button::suggested("保存并应用").on_press(Message::SaveGeneral),
                    )
                    .push(
                        button::standard("重新部署 Rime").on_press(Message::DeployRime),
                    ),
            )
            .into()
    }

    fn view_fuzzy_spacer(&self) -> Element<'_, Message> {
        let fuzzy_row = |label: &'static str, key: &'static str, val: bool| {
            Row::new()
                .spacing(8)
                .align_y(Alignment::Center)
                .push(text::body(label).width(Length::Fill))
                .push(toggler(val).on_toggle(move |v| Message::ToggleFuzzy(key, v)))
        };

        Column::new()
            .spacing(12)
            .push(text::title3("模糊音与中英自动空格"))
            .push(divider::horizontal::default())
            .push(
                Row::new()
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .push(
                        text::body("中英文之间自动加空格（如：用 Rust 写代码）")
                            .width(Length::Fill),
                    )
                    .push(
                        toggler(self.advanced.cn_en_spacer)
                            .on_toggle(Message::ToggleCnEnSpacer),
                    ),
            )
            .push(divider::horizontal::default())
            .push(text::title4("常用模糊音开关"))
            .push(fuzzy_row("z ↔ zh", "z_zh", self.advanced.fuzzy_z_zh))
            .push(fuzzy_row("c ↔ ch", "c_ch", self.advanced.fuzzy_c_ch))
            .push(fuzzy_row("s ↔ sh", "s_sh", self.advanced.fuzzy_s_sh))
            .push(fuzzy_row("l ↔ n", "l_n", self.advanced.fuzzy_l_n))
            .push(fuzzy_row("in ↔ ing", "in_ing", self.advanced.fuzzy_in_ing))
            .push(fuzzy_row("en ↔ eng", "en_eng", self.advanced.fuzzy_en_eng))
            .push(fuzzy_row("an ↔ ang", "an_ang", self.advanced.fuzzy_an_ang))
            .push(button::suggested("保存并重新部署").on_press(Message::SaveAdvanced))
            .into()
    }

    fn view_user_dict(&self) -> Element<'_, Message> {
        let q = self.learned_query.trim().to_lowercase();
        let mut list = Column::new().spacing(6);
        let mut shown = 0usize;
        for item in &self.learned_words {
            if !q.is_empty()
                && !item.word.to_lowercase().contains(&q)
                && !item.pinyin.to_lowercase().contains(&q)
            {
                continue;
            }
            list = list.push(
                Row::new()
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .push(text::body(&item.word).width(Length::Fill))
                    .push(text::caption(format!("{} · {}次", item.pinyin, item.commits)))
                    .push(button::destructive("忘词").on_press(Message::ForgetLearned(
                        item.pinyin.clone(),
                        item.word.clone(),
                    ))),
            );
            shown += 1;
            if shown >= 80 {
                break;
            }
        }
        if shown == 0 {
            list = list.push(text::caption(
                "暂无记忆词条记录（可点击下方「刷新同步词库」从 Rime 导出最新学习记录）。",
            ));
        }

        Column::new()
            .spacing(12)
            .push(text::title3("个人记忆词库管理（Rime UserDB）"))
            .push(divider::horizontal::default())
            .push(
                Row::new()
                    .spacing(8)
                    .push(
                        text_input("搜索已学到的词语或拼音...", &self.learned_query)
                            .on_input(Message::UserDictQueryChanged)
                            .width(Length::Fill),
                    )
                    .push(button::standard("刷新同步词库").on_press(Message::RefreshUserDict)),
            )
            .push(text::caption(
                "提示：打字时在候选框上「鼠标右键」可直接忘词，「鼠标中键」可直接置顶为常用词。",
            ))
            .push(scrollable(list).height(Length::Fixed(310.0)))
            .into()
    }

    fn view_phrases(&self) -> Element<'_, Message> {
        let add_row = Row::new()
            .spacing(8)
            .push(
                text_input("常用词或内容（如 傅铭胜、邮箱、地址）", &self.new_phrase_text)
                    .on_input(Message::NewPhraseText)
                    .width(Length::FillPortion(3)),
            )
            .push(
                text_input("触发缩写（如 fms、yx）", &self.new_phrase_code)
                    .on_input(Message::NewPhraseCode)
                    .width(Length::FillPortion(1)),
            )
            .push(button::suggested("添加").on_press(Message::AddPhrase));

        let mut list = Column::new().spacing(6);
        for (idx, p) in self.phrases.iter().enumerate() {
            list = list.push(
                Row::new()
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .push(text::body(&p.text).width(Length::Fill))
                    .push(text::caption(format!("[{}]", p.code)))
                    .push(button::destructive("删除").on_press(Message::RemovePhrase(idx))),
            );
        }

        Column::new()
            .spacing(12)
            .push(text::title3("常用词 / 缩写设置（打字输入缩写直接出词）"))
            .push(divider::horizontal::default())
            .push(add_row)
            .push(scrollable(list).height(Length::Fixed(320.0)))
            .push(button::suggested("保存并重新部署").on_press(Message::SavePhrases))
            .into()
    }

    fn view_cell_dicts(&self) -> Element<'_, Message> {
        let import_row = Column::new()
            .spacing(8)
            .push(
                text_input("搜狗 .scel 词库文件路径（如 /home/baimo/下载/计算机词汇.scel）", &self.scel_path)
                    .on_input(Message::ScelPathChanged),
            )
            .push(
                Row::new()
                    .spacing(8)
                    .push(
                        text_input("自定义词库标识（可选，如 it_terms）", &self.scel_name)
                            .on_input(Message::ScelNameChanged)
                            .width(Length::Fill),
                    )
                    .push(button::suggested("一键导入并部署").on_press(Message::ImportScel)),
            );

        let mut list = Column::new().spacing(6);
        if self.cell_dicts.is_empty() {
            list = list.push(text::caption("尚未导入任何 .scel 细胞词库。"));
        } else {
            for d in &self.cell_dicts {
                list = list.push(
                    Row::new()
                        .spacing(8)
                        .align_y(Alignment::Center)
                        .push(text::body(d).width(Length::Fill))
                        .push(
                            button::destructive("移除").on_press(Message::RemoveCellDict(d.clone())),
                        ),
                );
            }
        }

        Column::new()
            .spacing(12)
            .push(text::title3("搜狗 .scel 细胞词库管理"))
            .push(divider::horizontal::default())
            .push(import_row)
            .push(divider::horizontal::default())
            .push(text::body(format!("已挂载细胞词库（{}）", self.cell_dicts.len())))
            .push(scrollable(list).height(Length::Fixed(260.0)))
            .into()
    }

    fn view_app_rules(&self) -> Element<'_, Message> {
        let add_row = Row::new()
            .spacing(8)
            .align_y(Alignment::Center)
            .push(
                text_input("应用进程名（如 cosmic-term / code / wechat）", &self.new_app_id)
                    .on_input(Message::NewAppIdChanged)
                    .width(Length::Fill),
            )
            .push(text::caption(if self.new_app_ascii {
                "默认英文"
            } else {
                "默认中文"
            }))
            .push(toggler(self.new_app_ascii).on_toggle(Message::NewAppAsciiToggled))
            .push(button::suggested("添加").on_press(Message::AddAppRule));

        let mut list = Column::new().spacing(6);
        for (idx, r) in self.app_rules.iter().enumerate() {
            let mode_label = if r.ascii_mode { "默认英文" } else { "默认中文" };
            list = list.push(
                Row::new()
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .push(text::body(&r.app_id).width(Length::Fill))
                    .push(
                        button::standard(mode_label).on_press(Message::ToggleAppRule(idx)),
                    )
                    .push(button::destructive("删除").on_press(Message::RemoveAppRule(idx))),
            );
        }

        Column::new()
            .spacing(12)
            .push(text::title3("按应用自动切换中英文（程序员模式）"))
            .push(divider::horizontal::default())
            .push(add_row)
            .push(scrollable(list).height(Length::Fixed(310.0)))
            .push(button::suggested("保存并重新部署").on_press(Message::SaveAppRules))
            .into()
    }

    fn view_sync_health(&self) -> Element<'_, Message> {
        let mut health_col = Column::new().spacing(8);
        for h in &self.health {
            let badge = if h.ok { "✅" } else { "⚠️" };
            health_col = health_col.push(
                Row::new()
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .push(text::body(format!("{} {}", badge, h.name)).width(Length::Fixed(210.0)))
                    .push(text::caption(&h.detail)),
            );
        }

        Column::new()
            .spacing(14)
            .push(text::title3("Git 私有仓库同步与健康诊断"))
            .push(divider::horizontal::default())
            .push(text::body("私有 Git 仓库地址（支持 SSH 或 HTTPS，留空则仅做本地 Git 快照）"))
            .push(
                text_input("git@github.com:你的用户名/cosmic-ime-backup.git", &self.settings.git_remote_url)
                    .on_input(Message::GitRemoteChanged),
            )
            .push(
                Row::new()
                    .spacing(10)
                    .push(button::suggested("保存并立即同步").on_press(Message::SaveAndSyncGit))
                    .push(button::standard("刷新健康检查").on_press(Message::RefreshHealth)),
            )
            .push(divider::horizontal::default())
            .push(text::title4("输入法环境健康诊断"))
            .push(health_col)
            .into()
    }
}

impl cosmic::Application for SettingsApp {
    type Executor = cosmic::SingleThreadExecutor;
    type Flags = ();
    type Message = Message;
    const APP_ID: &'static str = APP_ID;

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(core: Core, _flags: Self::Flags) -> (Self, Task<Message>) {
        let mut app = SettingsApp {
            core,
            page: NavPage::General,
            settings: settings_store::load_settings(),
            advanced: rime_advanced::load_advanced_config(),
            phrases: phrases::load_phrases(),
            new_phrase_text: String::new(),
            new_phrase_code: String::new(),
            learned_words: rime_advanced::load_learned_words(false),
            learned_query: String::new(),
            cell_dicts: Vec::new(),
            scel_path: String::new(),
            scel_name: String::new(),
            app_rules: app_rules::load_app_rules(),
            new_app_id: String::new(),
            new_app_ascii: true,
            health: settings_store::run_health_check(),
            banner: String::new(),
        };
        app.reload_cell_dicts();
        (app, Task::none())
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SelectPage(p) => {
                self.page = p;
                self.banner.clear();
            }
            Message::ToggleCloud(v) => self.settings.cloud_enabled = v,
            Message::SetProvider(p) => self.settings.cloud_provider = p,
            Message::FontFamilyChanged(f) => self.settings.font_family = f,
            Message::FontSizeDelta(d) => {
                self.settings.font_size = (self.settings.font_size as i32 + d).clamp(9, 24) as u32;
            }
            Message::PageSizeDelta(d) => {
                self.settings.page_size = (self.settings.page_size as i32 + d).clamp(5, 9) as u32;
            }
            Message::SaveGeneral => match settings_store::save_settings(&self.settings) {
                Ok(_) => {
                    dbus_ime::deploy();
                    self.banner = "已保存常规与外观设置，并触发输入法热重载！".to_string();
                }
                Err(e) => self.banner = format!("保存失败：{}", e),
            },
            Message::DeployRime => {
                dbus_ime::deploy();
                self.banner = "已通知 Fcitx5-Rime 重新部署。".to_string();
            }
            Message::ToggleCnEnSpacer(v) => self.advanced.cn_en_spacer = v,
            Message::ToggleFuzzy(k, v) => match k {
                "z_zh" => self.advanced.fuzzy_z_zh = v,
                "c_ch" => self.advanced.fuzzy_c_ch = v,
                "s_sh" => self.advanced.fuzzy_s_sh = v,
                "l_n" => self.advanced.fuzzy_l_n = v,
                "in_ing" => self.advanced.fuzzy_in_ing = v,
                "en_eng" => self.advanced.fuzzy_en_eng = v,
                "an_ang" => self.advanced.fuzzy_an_ang = v,
                _ => {}
            },
            Message::SaveAdvanced => match rime_advanced::save_advanced_config(&self.advanced) {
                Ok(_) => {
                    dbus_ime::deploy();
                    self.banner = "已保存模糊音与中英空格设置，正在重新部署 Rime！".to_string();
                }
                Err(e) => self.banner = format!("保存失败：{}", e),
            },
            Message::UserDictQueryChanged(q) => self.learned_query = q,
            Message::RefreshUserDict => {
                self.learned_words = rime_advanced::load_learned_words(true);
                self.banner = format!("已同步并加载 {} 条个人记忆词。", self.learned_words.len());
            }
            Message::ForgetLearned(py, w) => match rime_advanced::forget_learned_word(&py, &w) {
                Ok(_) => {
                    self.learned_words.retain(|x| !(x.pinyin == py && x.word == w));
                    self.banner = format!("已忘记词条：{}", w);
                }
                Err(e) => self.banner = format!("忘词失败：{}", e),
            },
            Message::NewPhraseText(s) => self.new_phrase_text = s,
            Message::NewPhraseCode(s) => self.new_phrase_code = s,
            Message::AddPhrase => {
                let t = self.new_phrase_text.trim().to_string();
                let c = self.new_phrase_code.trim().to_string();
                if !t.is_empty() && !c.is_empty() {
                    self.phrases.insert(
                        0,
                        CustomPhrase {
                            text: t,
                            code: c,
                            weight: Some(100),
                        },
                    );
                    self.new_phrase_text.clear();
                    self.new_phrase_code.clear();
                }
            }
            Message::RemovePhrase(i) => {
                if i < self.phrases.len() {
                    self.phrases.remove(i);
                }
            }
            Message::SavePhrases => match phrases::save_phrases(&self.phrases) {
                Ok(_) => {
                    dbus_ime::deploy();
                    self.banner = "常用短语已保存并重新部署！".to_string();
                }
                Err(e) => self.banner = format!("保存短语失败：{}", e),
            },
            Message::ScelPathChanged(s) => self.scel_path = s,
            Message::ScelNameChanged(s) => self.scel_name = s,
            Message::ImportScel => {
                let p = PathBuf::from(self.scel_path.trim());
                let name_opt = if self.scel_name.trim().is_empty() {
                    None
                } else {
                    Some(self.scel_name.trim())
                };
                match import_scel_file(&p, &default_rime_dir(), name_opt) {
                    Ok((id, cnt, _)) => {
                        self.reload_cell_dicts();
                        dbus_ime::deploy();
                        self.scel_path.clear();
                        self.scel_name.clear();
                        self.banner = format!("成功导入细胞词库 {}（{} 条词），正在部署…", id, cnt);
                    }
                    Err(e) => self.banner = format!("导入失败：{}", e),
                }
            }
            Message::RemoveCellDict(id) => {
                let safe = sanitize_dict_id(&id);
                let path = default_rime_dir()
                    .join("cn_dicts/cell")
                    .join(format!("{}.dict.yaml", safe));
                let _ = fs::remove_file(path);
                self.reload_cell_dicts();
                dbus_ime::deploy();
                self.banner = format!("已移除细胞词库 {} 并重新部署。", safe);
            }
            Message::NewAppIdChanged(s) => self.new_app_id = s,
            Message::NewAppAsciiToggled(v) => self.new_app_ascii = v,
            Message::AddAppRule => {
                let app_id = self.new_app_id.trim().to_string();
                if !app_id.is_empty() {
                    self.app_rules.retain(|r| r.app_id != app_id);
                    self.app_rules.insert(
                        0,
                        AppRule {
                            app_id,
                            ascii_mode: self.new_app_ascii,
                        },
                    );
                    self.new_app_id.clear();
                }
            }
            Message::ToggleAppRule(i) => {
                if let Some(r) = self.app_rules.get_mut(i) {
                    r.ascii_mode = !r.ascii_mode;
                }
            }
            Message::RemoveAppRule(i) => {
                if i < self.app_rules.len() {
                    self.app_rules.remove(i);
                }
            }
            Message::SaveAppRules => match app_rules::save_app_rules(&self.app_rules) {
                Ok(_) => {
                    dbus_ime::deploy();
                    self.banner = "应用自动切换规则已保存并部署！".to_string();
                }
                Err(e) => self.banner = format!("保存规则失败：{}", e),
            },
            Message::GitRemoteChanged(s) => self.settings.git_remote_url = s,
            Message::SaveAndSyncGit => {
                let _ = settings_store::save_settings(&self.settings);
                match git_sync::sync_now(&self.settings.git_remote_url) {
                    Ok(msg) => self.banner = msg,
                    Err(e) => self.banner = format!("同步失败：{}", e),
                }
            }
            Message::RefreshHealth => {
                self.health = settings_store::run_health_check();
                self.banner = "健康检查已刷新。".to_string();
            }
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let nav_btn = |label: &'static str, page: NavPage| {
            let b = button::text(label)
                .on_press(Message::SelectPage(page))
                .width(Length::Fill);
            if self.page == page {
                b.class(cosmic::theme::Button::Suggested)
            } else {
                b
            }
        };

        let sidebar = Column::new()
            .spacing(6)
            .padding(12)
            .width(Length::Fixed(185.0))
            .push(text::title4("cosmic-ime 设置"))
            .push(divider::horizontal::default())
            .push(nav_btn("常规与云拼音", NavPage::General))
            .push(nav_btn("模糊音与空格", NavPage::FuzzySpacer))
            .push(nav_btn("常用词 / 缩写", NavPage::Phrases))
            .push(nav_btn("记忆词库", NavPage::UserDict))
            .push(nav_btn("细胞词库 (.scel)", NavPage::CellDicts))
            .push(nav_btn("应用自动切换", NavPage::AppRules))
            .push(nav_btn("Git 同步与诊断", NavPage::SyncHealth));

        let page_view = match self.page {
            NavPage::General => self.view_general(),
            NavPage::FuzzySpacer => self.view_fuzzy_spacer(),
            NavPage::Phrases => self.view_phrases(),
            NavPage::UserDict => self.view_user_dict(),
            NavPage::CellDicts => self.view_cell_dicts(),
            NavPage::AppRules => self.view_app_rules(),
            NavPage::SyncHealth => self.view_sync_health(),
        };

        let mut content = Column::new()
            .spacing(12)
            .padding(20)
            .width(Length::Fill)
            .push(page_view);

        if !self.banner.is_empty() {
            content = content
                .push(divider::horizontal::default())
                .push(text::body(&self.banner));
        }

        Row::new()
            .height(Length::Fill)
            .push(sidebar)
            .push(divider::vertical::default())
            .push(container(content).width(Length::Fill).height(Length::Fill))
            .into()
    }
}

fn main() -> cosmic::iced::Result {
    let settings = Settings::default()
        .size(Size::new(780.0, 560.0))
        .size_limits(
            cosmic::iced::Limits::NONE
                .min_width(640.0)
                .min_height(460.0),
        );
    cosmic::app::run::<SettingsApp>(settings, ())
}
