use iced::widget::{
    button, container, pick_list, progress_bar, row, slider, text, text_input, column,
};
use iced::{Alignment, Element, Length};
use tts_engine::{ComputeDevice, Language, ModelFamily};

use crate::gui::{Message, ModelState, PlaybackState, SynthesisState};
use crate::theme;

pub struct TtsBarState<'a> {
    pub model_family: ModelFamily,
    pub language: Language,
    pub device: ComputeDevice,
    pub model_path_label: Option<&'a str>,
    pub voice_instruct: &'a str,
    pub speed: f32,
    pub model_state: &'a ModelState,
    pub synthesis_state: &'a SynthesisState,
    pub playback_state: PlaybackState,
    pub has_text: bool,
    pub audio_duration_secs: Option<f32>,
    pub audio_sample_rate: Option<u32>,
}

pub fn view<'a>(state: TtsBarState<'a>) -> Element<'a, Message> {
    let is_loading = matches!(state.model_state, ModelState::Loading);
    let is_model_ready = matches!(state.model_state, ModelState::Ready);
    let is_synthesizing = matches!(state.synthesis_state, SynthesisState::Running { .. });

    // Row 1: Model, Language, Device, Weights path, Load button
    let model_picker = pick_list(
        ModelFamily::ALL,
        Some(state.model_family),
        Message::ModelFamilyChanged,
    )
    .style(theme::tts_pick_list)
    .text_size(12)
    .padding([5, 10]);

    let lang_picker = pick_list(
        Language::ALL,
        Some(state.language),
        Message::LanguageChanged,
    )
    .style(theme::tts_pick_list)
    .text_size(12)
    .padding([5, 10]);

    let device_picker = pick_list(
        ComputeDevice::ALL,
        Some(state.device),
        Message::DeviceChanged,
    )
    .style(theme::tts_pick_list)
    .text_size(12)
    .padding([5, 10]);

    let weights_label = state
        .model_path_label
        .map(|p| format!("Weights: {p}"))
        .unwrap_or_else(|| "Weights: HF Auto".to_string());

    let weights_btn = button(text(weights_label).size(12))
        .style(theme::secondary_btn)
        .padding([5, 10])
        .on_press_maybe((!is_loading && !is_synthesizing).then_some(Message::PickModelPathClicked));

    let load_btn_label = match state.model_state {
        ModelState::Unloaded => "Load Model",
        ModelState::Loading => "Loading...",
        ModelState::Ready => "Reload Model",
    };

    let load_btn = button(text(load_btn_label).size(12))
        .style(if is_model_ready {
            theme::secondary_btn
        } else {
            theme::primary_btn
        })
        .padding([5, 12])
        .on_press_maybe((!is_loading && !is_synthesizing).then_some(Message::LoadModelClicked));

    let status_pill_text = match state.model_state {
        ModelState::Unloaded => "IDLE",
        ModelState::Loading => "LOADING",
        ModelState::Ready => "CANDLE READY",
    };
    let status_pill_color = match state.model_state {
        ModelState::Unloaded => theme::OVERLAY,
        ModelState::Loading => theme::BLUE,
        ModelState::Ready => theme::GREEN,
    };

    let status_pill = container(text(status_pill_text).size(11).color(status_pill_color))
        .style(theme::pill_badge)
        .padding([4, 10]);

    let mut config_row = row![
        text("MODEL").size(11).color(theme::OVERLAY),
        model_picker,
        text("LANG").size(11).color(theme::OVERLAY),
        lang_picker,
        text("DEVICE").size(11).color(theme::OVERLAY),
        device_picker,
        weights_btn,
        load_btn,
        status_pill,
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    if state.language == Language::Polish && !state.model_family.supports_polish() {
        config_row = config_row.push(
            text("Note: OmniVoice recommended for Polish")
                .size(11)
                .color(theme::RED),
        );
    }

    // Row 2: Voice/Style prompt, Speed slider, Synthesize, Playback & Export
    let instruct_input = text_input(
        "Voice style / instruct (optional, e.g. calm narrator)...",
        state.voice_instruct,
    )
    .on_input(Message::VoiceInstructChanged)
    .style(theme::tts_input)
    .size(12)
    .padding([5, 10])
    .width(Length::FillPortion(2));

    let speed_control = row![
        text(format!("Speed {:.2}x", state.speed))
            .size(12)
            .color(theme::SUBTEXT),
        slider(0.75..=1.50, state.speed, Message::SpeedChanged)
            .step(0.05_f32)
            .style(theme::tts_slider)
            .width(Length::Fixed(110.0)),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let can_synth = !is_loading && !is_synthesizing && state.has_text;
    let synth_label = if is_model_ready {
        "Synthesize"
    } else {
        "Load & Synthesize"
    };

    let synth_btn = button(text(synth_label).size(12))
        .style(theme::primary_btn)
        .padding([6, 14])
        .on_press_maybe(can_synth.then_some(Message::SynthesizeClicked));

    let has_audio = state.audio_duration_secs.is_some();

    let play_label = match state.playback_state {
        PlaybackState::Stopped => "Play",
        PlaybackState::Playing => "Pause",
        PlaybackState::Paused => "Resume",
    };

    let play_btn = button(text(play_label).size(12))
        .style(theme::success_btn)
        .padding([6, 12])
        .on_press_maybe(has_audio.then_some(Message::TogglePlaybackClicked));

    let stop_btn = button(text("Stop").size(12))
        .style(theme::danger_btn)
        .padding([6, 10])
        .on_press_maybe(
            (has_audio && state.playback_state != PlaybackState::Stopped)
                .then_some(Message::StopPlaybackClicked),
        );

    let export_btn = button(text("Export WAV").size(12))
        .style(theme::secondary_btn)
        .padding([6, 12])
        .on_press_maybe((has_audio && !is_synthesizing).then_some(Message::ExportWavClicked));

    let controls_row = row![
        instruct_input,
        speed_control,
        synth_btn,
        play_btn,
        stop_btn,
        export_btn,
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let mut content = column![config_row, controls_row].spacing(10);

    // Optional Row 3: Progress or Audio Ready Info
    match state.synthesis_state {
        SynthesisState::Running { completed, total } => {
            let ratio = if *total == 0 {
                0.0
            } else {
                *completed as f32 / *total as f32
            };
            let progress_row = row![
                text(format!("Synthesizing chunk {completed}/{total}"))
                    .size(12)
                    .color(theme::ACCENT),
                progress_bar(0.0..=1.0, ratio)
                    .style(theme::tts_progress)
                    .height(Length::Fixed(8.0)),
            ]
            .spacing(12)
            .align_y(Alignment::Center);
            content = content.push(progress_row);
        }
        SynthesisState::Idle => {
            if let (Some(secs), Some(sr)) = (state.audio_duration_secs, state.audio_sample_rate) {
                content = content.push(
                    text(format!(
                        "Audio ready • {:.1}s • {} Hz mono",
                        secs, sr
                    ))
                    .size(12)
                    .color(theme::GREEN),
                );
            }
        }
    }

    container(content)
        .style(theme::tiled_card)
        .padding(12)
        .width(Length::Fill)
        .into()
}
