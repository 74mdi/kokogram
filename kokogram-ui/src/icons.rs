//! Icons from design/icons, recolored at draw time. The SVGs use `currentColor`; iced's svg style supplies it.
use iced::widget::svg::{self, Svg};
use iced::{Color, Length};

macro_rules! icons {
    ($($name:ident => $file:literal),* $(,)?) => {
        $(pub const $name: &[u8] = include_bytes!(concat!("../../design/icons/", $file, ".svg"));)*
    };
}

icons! {
    HASH => "hash", DM => "dm", PLUS => "plus", JOIN => "join", SEARCH => "search", MEMBERS => "members",
    SETTINGS => "settings", SUN => "sun", MOON => "moon", LOGOUT => "logout", SEND => "send", CLOSE => "close",
    CHECK => "check", MORE => "more", REPLY => "reply", EDIT => "edit", TRASH => "trash", SHIELD => "shield",
    KICK => "kick", WIFI => "wifi", WIFI_OFF => "wifi-off", REFRESH => "refresh", ALERT => "alert",
    BACK => "back", MENU => "menu", COPY => "copy", INVITE => "invite", LOCK => "lock", AT => "at", LINK => "link",
    PIN => "pin", MUTE => "bell-off", IMAGE => "image",
}

/// A square icon of `size` logical pixels tinted with `color`.
pub fn icon<'a>(bytes: &'static [u8], size: f32, color: Color) -> Svg<'a> {
    Svg::new(svg::Handle::from_memory(bytes)).width(Length::Fixed(size)).height(Length::Fixed(size)).style(move |_, _| svg::Style { color: Some(color) })
}
