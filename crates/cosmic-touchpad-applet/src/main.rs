use cosmic::app::{Core, Task};
use cosmic::iced::window::Id;
use cosmic::iced::Subscription;
use cosmic::Element;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

const APP_ID: &str = "io.github.cosmic_ime.TouchpadApplet";

fn touchpad_conf_path() -> PathBuf {
    let base = std::env::var("XDG_CONFIG_HOME")
        .ok()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".config")
        });
    base.join("cosmic/com.system76.CosmicComp/v1/input_touchpad")
}

fn read_touchpad_enabled() -> bool {
    fs::read_to_string(touchpad_conf_path())
        .map(|s| !s.contains("state: Disabled"))
        .unwrap_or(true)
}

#[derive(Clone, Debug)]
enum Message {
    Tick,
    Toggle,
    Surface(cosmic::surface::Action<Message>),
}

struct TouchpadApplet {
    core: Core,
    enabled: bool,
}

impl cosmic::Application for TouchpadApplet {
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
        (
            Self {
                core,
                enabled: read_touchpad_enabled(),
            },
            Task::none(),
        )
    }

    fn subscription(&self) -> Subscription<Message> {
        cosmic::iced::time::every(Duration::from_millis(800)).map(|_| Message::Tick)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tick => {
                self.enabled = read_touchpad_enabled();
            }
            Message::Toggle => {
                let toggle_bin = std::env::current_exe()
                    .ok()
                    .and_then(|p| p.parent().map(|d| d.join("cosmic-touchpad-toggle")))
                    .filter(|p| p.exists())
                    .unwrap_or_else(|| PathBuf::from("cosmic-touchpad-toggle"));
                let _ = Command::new(toggle_bin).status();
                self.enabled = read_touchpad_enabled();
            }
            Message::Surface(a) => {
                return cosmic::task::message(cosmic::Action::Surface(a));
            }
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let icon_name = if self.enabled {
            "input-touchpad-symbolic"
        } else {
            "touchpad-disabled-symbolic"
        };
        let tooltip = if self.enabled {
            "触摸板：已开启（点击关闭）"
        } else {
            "触摸板：已关闭（点击开启）"
        };

        let btn = self.core.applet.icon_button(icon_name).on_press(Message::Toggle);

        self.core
            .applet
            .autosize_window(self.core.applet.applet_tooltip::<Message>(
                btn,
                tooltip,
                false,
                Message::Surface,
                None,
            ))
            .into()
    }

    fn view_window(&self, _id: Id) -> Element<'_, Message> {
        "".into()
    }

    fn style(&self) -> Option<cosmic::iced::theme::Style> {
        Some(cosmic::applet::style())
    }
}

fn main() -> cosmic::iced::Result {
    cosmic::applet::run::<TouchpadApplet>(())
}
