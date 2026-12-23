use cosmic::app::{Core, Task};
use cosmic::iced::core::window;
use cosmic::iced::window::Id;
use cosmic::iced::{Alignment, Length, Rectangle, Subscription};
use cosmic::surface::action::{app_popup, destroy_popup};
use cosmic::widget::{
    button, container, divider, scrollable, text, text_input, toggler, Column, Row,
};
use cosmic::Element;
use cosmic_ime_common::clipboard::{self, ClipboardItem};
use cosmic_ime_common::dbus_ime::{self, ImeStatus};
use cosmic_ime_common::phrases::{self, CustomPhrase};
use cosmic_ime_common::symbols::{self, SymbolCategory};
use std::process::Command;
use std::time::Duration;

const APP_ID: &str = "io.github.cosmic_ime.Applet";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum ToolboxTab {
    #[default]
    Symbols,
    Clipboard,
    Phrases,
}

#[derive(Clone, Debug)]
enum Message {
    Tick,
    PopupClosed(Id),
    Surface(cosmic::surface::Action<Message>),
    ToggleAscii(bool),
    TogglePunct(bool),
    ToggleFullShape(bool),
    ToggleTraditional(bool),
    ToggleCloud(bool),
    SelectTab(ToolboxTab),
    SelectSymbolCategory(SymbolCategory),
    SearchChanged(String),
    CommitItem(String),
    ClearClipboard,
    Deploy,
    Sync,
    OpenSettings,
}

struct ImeApplet {
    core: Core,
    popup: Option<Id>,
    status: ImeStatus,
    tab: ToolboxTab,
    sym_cat: SymbolCategory,
    search: String,
    clips: Vec<ClipboardItem>,
    phrases: Vec<CustomPhrase>,
    toast: String,
}

impl Default for ImeApplet {
    fn default() -> Self {
        Self {
            core: Core::default(),
            popup: None,
            status: dbus_ime::get_status(),
            tab: ToolboxTab::Symbols,
            sym_cat: SymbolCategory::Emoji,
            search: String::new(),
            clips: clipboard::load_history(),
            phrases: phrases::load_phrases(),
            toast: String::new(),
        }
    }
}

impl ImeApplet {
    fn refresh_all(&mut self) {
        self.status = dbus_ime::get_status();
        self.clips = clipboard::load_history();
        self.phrases = phrases::load_phrases();
    }

    fn popup_view(&self) -> Element<'_, Message> {
        let header_title = if !self.status.online {
            "输入法离线".to_string()
        } else if self.status.schema_name.is_empty() {
            "雾凇拼音".to_string()
        } else {
            self.status.schema_name.clone()
        };

        let mode_badge = if self.status.ascii_mode {
            "英文模式"
        } else {
            "简体中文"
        };

        let header = Row::new()
            .spacing(8)
            .align_y(Alignment::Center)
            .push(text::title4(header_title).width(Length::Fill))
            .push(text::caption(mode_badge));

        let toggles = Column::new()
            .spacing(6)
            .push(
                Row::new()
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .push(text::body("中文输入").width(Length::Fill))
                    .push(
                        toggler(!self.status.ascii_mode)
                            .on_toggle(|zh| Message::ToggleAscii(!zh)),
                    ),
            )
            .push(
                Row::new()
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .push(text::body("云拼音候选").width(Length::Fill))
                    .push(toggler(self.status.cloud_enabled).on_toggle(Message::ToggleCloud)),
            )
            .push(
                Row::new()
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .push(text::body("中文标点").width(Length::Fill))
                    .push(
                        toggler(!self.status.ascii_punct)
                            .on_toggle(|zh_p| Message::TogglePunct(!zh_p)),
                    ),
            )
            .push(
                Row::new()
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .push(text::body("全角字符").width(Length::Fill))
                    .push(toggler(self.status.full_shape).on_toggle(Message::ToggleFullShape)),
            )
            .push(
                Row::new()
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .push(text::body("繁体输出").width(Length::Fill))
                    .push(
                        toggler(self.status.simplification)
                            .on_toggle(Message::ToggleTraditional),
                    ),
            );

        let tab_btn = |label: &'static str, tab: ToolboxTab| {
            let b = button::text(label).on_press(Message::SelectTab(tab));
            if self.tab == tab {
                b.class(cosmic::theme::Button::Suggested)
            } else {
                b
            }
        };

        let tabs = Row::new()
            .spacing(6)
            .push(tab_btn("表情符号", ToolboxTab::Symbols))
            .push(tab_btn("剪贴板", ToolboxTab::Clipboard))
            .push(tab_btn("常用词", ToolboxTab::Phrases));

        let search_box = text_input("搜索表情、剪贴板或常用词...", &self.search)
            .on_input(Message::SearchChanged);

        let query = self.search.trim().to_lowercase();

        let body: Element<'_, Message> = match self.tab {
            ToolboxTab::Symbols => {
                let mut cat_row = Row::new().spacing(4);
                for &cat in SymbolCategory::ALL {
                    let cb = button::text(cat.label())
                        .on_press(Message::SelectSymbolCategory(cat));
                    cat_row = cat_row.push(if self.sym_cat == cat {
                        cb.class(cosmic::theme::Button::Suggested)
                    } else {
                        cb
                    });
                }

                let items: Vec<&'static str> = symbols::symbols_for(self.sym_cat)
                    .iter()
                    .filter(|e| {
                        query.is_empty()
                            || e.symbol.contains(&query)
                            || e.keywords.to_lowercase().contains(&query)
                    })
                    .map(|e| e.symbol)
                    .collect();

                let per_row = if self.sym_cat == SymbolCategory::Kaomoji {
                    2
                } else {
                    6
                };

                let mut grid = Column::new().spacing(4);
                for chunk in items.chunks(per_row) {
                    let mut r = Row::new().spacing(4);
                    for &sym in chunk {
                        r = r.push(
                            button::text(sym)
                                .on_press(Message::CommitItem(sym.to_string()))
                                .width(Length::Fill),
                        );
                    }
                    grid = grid.push(r);
                }

                Column::new()
                    .spacing(6)
                    .push(cat_row)
                    .push(scrollable(grid).height(Length::Fixed(190.0)))
                    .into()
            }
            ToolboxTab::Clipboard => {
                let mut list = Column::new().spacing(4);
                let mut shown = 0usize;
                for item in &self.clips {
                    if !query.is_empty() && !item.text.to_lowercase().contains(&query) {
                        continue;
                    }
                    let preview: String = item
                        .text
                        .replace('\n', " ↵ ")
                        .chars()
                        .take(42)
                        .collect();
                    list = list.push(
                        button::text(preview)
                            .on_press(Message::CommitItem(item.text.clone()))
                            .width(Length::Fill),
                    );
                    shown += 1;
                    if shown >= 30 {
                        break;
                    }
                }
                if shown == 0 {
                    list = list.push(text::caption("暂无剪贴板文本记录"));
                }
                Column::new()
                    .spacing(6)
                    .push(scrollable(list).height(Length::Fixed(185.0)))
                    .push(
                        Row::new()
                            .push(text::caption(format!("共 {} 条", self.clips.len())).width(Length::Fill))
                            .push(button::text("清空未置顶").on_press(Message::ClearClipboard)),
                    )
                    .into()
            }
            ToolboxTab::Phrases => {
                let mut list = Column::new().spacing(4);
                let mut shown = 0usize;
                for p in &self.phrases {
                    if !query.is_empty()
                        && !p.text.to_lowercase().contains(&query)
                        && !p.code.to_lowercase().contains(&query)
                    {
                        continue;
                    }
                    let label = format!("{}   [{}]", p.text, p.code);
                    list = list.push(
                        button::text(label)
                            .on_press(Message::CommitItem(p.text.clone()))
                            .width(Length::Fill),
                    );
                    shown += 1;
                    if shown >= 40 {
                        break;
                    }
                }
                if shown == 0 {
                    list = list.push(text::caption("暂无匹配的常用短语"));
                }
                scrollable(list).height(Length::Fixed(210.0)).into()
            }
        };

        let footer = Row::new()
            .spacing(6)
            .push(
                button::standard("设置中心")
                    .on_press(Message::OpenSettings)
                    .width(Length::Fill),
            )
            .push(button::standard("部署").on_press(Message::Deploy))
            .push(button::standard("同步").on_press(Message::Sync));

        let mut root = Column::new()
            .spacing(10)
            .padding(12)
            .width(Length::Fixed(370.0))
            .push(header)
            .push(divider::horizontal::default())
            .push(toggles)
            .push(divider::horizontal::default())
            .push(tabs)
            .push(search_box)
            .push(body)
            .push(divider::horizontal::default())
            .push(footer);

        if !self.toast.is_empty() {
            root = root.push(text::caption(&self.toast));
        }

        container(root).into()
    }
}

impl cosmic::Application for ImeApplet {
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
        let app = ImeApplet {
            core,
            ..Default::default()
        };
        (app, Task::none())
    }

    fn subscription(&self) -> Subscription<Message> {
        cosmic::iced::time::every(Duration::from_millis(1200)).map(|_| Message::Tick)
    }

    fn on_close_requested(&self, id: window::Id) -> Option<Message> {
        Some(Message::PopupClosed(id))
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tick => {
                self.status = dbus_ime::get_status();
                if self.popup.is_some() {
                    self.clips = clipboard::load_history();
                }
            }
            Message::PopupClosed(id) => {
                if self.popup.as_ref() == Some(&id) {
                    self.popup = None;
                    self.toast.clear();
                }
            }
            Message::Surface(a) => {
                return cosmic::task::message(cosmic::Action::Surface(a));
            }
            Message::ToggleAscii(ascii) => {
                dbus_ime::set_option("ascii_mode", ascii);
                self.status.ascii_mode = ascii;
            }
            Message::TogglePunct(ascii_punct) => {
                dbus_ime::set_option("ascii_punct", ascii_punct);
                self.status.ascii_punct = ascii_punct;
            }
            Message::ToggleFullShape(full) => {
                dbus_ime::set_option("full_shape", full);
                self.status.full_shape = full;
            }
            Message::ToggleTraditional(trad) => {
                dbus_ime::set_option("traditionalization", trad);
                self.status.simplification = trad;
            }
            Message::ToggleCloud(enabled) => {
                dbus_ime::set_cloud_pinyin(enabled);
                self.status.cloud_enabled = enabled;
            }
            Message::SelectTab(tab) => {
                self.tab = tab;
                self.refresh_all();
            }
            Message::SelectSymbolCategory(cat) => {
                self.sym_cat = cat;
            }
            Message::SearchChanged(q) => {
                self.search = q;
            }
            Message::CommitItem(s) => {
                let popup_id = self.popup.take();
                dbus_ime::commit_text(&s);
                if let Some(id) = popup_id {
                    return cosmic::task::message(cosmic::Action::Surface(destroy_popup(id)));
                }
            }
            Message::ClearClipboard => {
                let _ = clipboard::clear_unpinned();
                self.clips = clipboard::load_history();
                self.toast = "已清空未置顶剪贴板记录".to_string();
            }
            Message::Deploy => {
                dbus_ime::deploy();
                self.toast = "已触发 Rime 重新部署".to_string();
            }
            Message::Sync => {
                dbus_ime::sync();
                self.toast = "已触发词库同步".to_string();
            }
            Message::OpenSettings => {
                let settings_bin = std::env::current_exe()
                    .ok()
                    .and_then(|p| p.parent().map(|dir| dir.join("cosmic-ime-settings")))
                    .filter(|p| p.exists())
                    .unwrap_or_else(|| std::path::PathBuf::from("cosmic-ime-settings"));
                let _ = Command::new(settings_bin).spawn();
                if let Some(id) = self.popup.take() {
                    return cosmic::task::message(cosmic::Action::Surface(destroy_popup(id)));
                }
            }
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let have_popup = self.popup;
        let label_text = if !self.status.online {
            "离线"
        } else if self.status.ascii_mode {
            "En"
        } else {
            "中"
        };

        let btn = self
            .core
            .applet
            .button_from_element(text::body(label_text), true)
            .on_press_with_rectangle(move |offset, bounds| {
            if let Some(id) = have_popup {
                Message::Surface(destroy_popup(id))
            } else {
                Message::Surface(app_popup::<ImeApplet>(
                    |_| Default::default(),
                    move |state: &mut ImeApplet| {
                        state.refresh_all();
                        let new_id = Id::unique();
                        state.popup = Some(new_id);
                        let mut popup_settings = state.core.applet.get_popup_settings(
                            state.core.main_window_id().unwrap(),
                            new_id,
                            None,
                            None,
                            None,
                        );
                        popup_settings.positioner.anchor_rect = Rectangle {
                            x: (bounds.x - offset.x) as i32,
                            y: (bounds.y - offset.y) as i32,
                            width: bounds.width as i32,
                            height: bounds.height as i32,
                        };
                        popup_settings
                    },
                    Some(Box::new(|state: &ImeApplet| {
                        Element::from(state.core.applet.popup_container(state.popup_view()))
                            .map(cosmic::Action::App)
                    })),
                ))
            }
        });

        let tooltip = if self.status.ascii_mode {
            "cosmic-ime · 英文模式（点击打开面板）"
        } else if self.status.cloud_enabled {
            "cosmic-ime · 简体中文 · 云拼音已开"
        } else {
            "cosmic-ime · 简体中文"
        };

        self.core
            .applet
            .autosize_window(self.core.applet.applet_tooltip::<Message>(
                btn,
                tooltip,
                self.popup.is_some(),
                Message::Surface,
                None,
            ))
            .into()
    }

    fn view_window(&self, _id: Id) -> Element<'_, Message> {
        self.popup_view()
    }

    fn style(&self) -> Option<cosmic::iced::theme::Style> {
        Some(cosmic::applet::style())
    }
}

fn main() -> cosmic::iced::Result {
    cosmic::applet::run::<ImeApplet>(())
}
