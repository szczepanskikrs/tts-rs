use crate::gui::Message;
use crate::theme;
use iced::widget::{button, column, container, horizontal_space, row, text, text_editor};
use iced::{Alignment, Element, Length};

pub fn view<'a>(content: &'a text_editor::Content) -> Element<'a, Message> {
    let raw = content.text();
    let char_count = raw.chars().count();
    let word_count = raw.split_whitespace().count();
    let has_text = !raw.trim().is_empty();

    let stats_pill = container(
        text(format!("{word_count} words • {char_count} chars"))
            .size(11)
            .color(theme::SUBTEXT),
    )
    .style(theme::pill_badge)
    .padding([4, 10]);

    let clear_btn = button(text("Clear").size(12))
        .style(theme::secondary_btn)
        .padding([4, 10])
        .on_press_maybe(has_text.then_some(Message::ClearTextClicked));

    let header = row![
        text("TEXT INPUT").size(11).color(theme::OVERLAY),
        horizontal_space(),
        stats_pill,
        clear_btn,
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let editor = text_editor(content)
        .placeholder("Paste or type Polish / English text here to synthesize...")
        .on_action(Message::TextEditorAction)
        .style(theme::tts_editor)
        .padding(14)
        .size(14)
        .height(Length::Fill);

    container(column![header, editor].spacing(10))
        .style(theme::tiled_card)
        .padding(14)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}
