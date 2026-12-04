pub mod editor;
pub mod top_bar;
pub mod tts_bar;

use crate::theme;
use iced::futures::SinkExt;
use iced::widget::{column, container, text, text_editor};
use iced::{Element, Task, Theme};
use std::path::PathBuf;
use std::sync::Arc;
use tts_engine::{
    split_into_chunks, write_wav_file, AudioPlayer, ChunkerConfig, ComputeDevice, EngineConfig,
    Language, LocalTtsEngine, ModelFamily, SynthesisParams, SynthesizedAudio,
};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum ModelState {
    #[default]
    Unloaded,
    Loading,
    Ready,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum SynthesisState {
    #[default]
    Idle,
    Running {
        completed: usize,
        total: usize,
    },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PlaybackState {
    #[default]
    Stopped,
    Playing,
    Paused,
}

#[derive(Debug, Clone)]
pub enum SynthesisEvent {
    Progress { completed: usize, total: usize },
    Finished(Result<SynthesizedAudio, String>),
}

pub struct App {
    text_content: text_editor::Content,
    error_message: Option<String>,
    status_message: Option<String>,

    // TTS configuration & runtime state
    engine_config: EngineConfig,
    synthesis_params: SynthesisParams,
    voice_instruct_input: String,
    model_state: ModelState,
    tts_engine: Option<Arc<LocalTtsEngine>>,
    pending_synthesis: bool,
    synthesis_state: SynthesisState,
    synthesized_audio: Option<SynthesizedAudio>,
    audio_player: Option<AudioPlayer>,
    playback_state: PlaybackState,
}

impl Default for App {
    fn default() -> Self {
        Self {
            text_content: text_editor::Content::new(),
            error_message: None,
            status_message: None,
            engine_config: EngineConfig::default(),
            synthesis_params: SynthesisParams::default(),
            voice_instruct_input: String::new(),
            model_state: ModelState::Unloaded,
            tts_engine: None,
            pending_synthesis: false,
            synthesis_state: SynthesisState::Idle,
            synthesized_audio: None,
            audio_player: None,
            playback_state: PlaybackState::Stopped,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    TextEditorAction(text_editor::Action),
    ClearTextClicked,

    ModelFamilyChanged(ModelFamily),
    LanguageChanged(Language),
    DeviceChanged(ComputeDevice),
    PickModelPathClicked,
    ModelPathPicked(Option<PathBuf>),
    LoadModelClicked,
    ModelLoaded(Result<Arc<LocalTtsEngine>, String>),

    VoiceInstructChanged(String),
    SpeedChanged(f32),
    SynthesizeClicked,
    SynthesisEvent(SynthesisEvent),

    TogglePlaybackClicked,
    StopPlaybackClicked,
    ExportWavClicked,
    WavExportPathPicked(Option<PathBuf>),
    WavExported(Result<PathBuf, String>),
}

impl App {
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::TextEditorAction(action) => {
                self.text_content.perform(action);
                Task::none()
            }
            Message::ClearTextClicked => {
                self.text_content = text_editor::Content::new();
                Task::none()
            }
            Message::ModelFamilyChanged(family) => {
                self.engine_config.model = family;
                self.invalidate_loaded_model();
                Task::none()
            }
            Message::LanguageChanged(language) => {
                self.synthesis_params.language = language;
                Task::none()
            }
            Message::DeviceChanged(device) => {
                self.engine_config.device = device;
                self.invalidate_loaded_model();
                if !device.is_available() {
                    self.error_message = Some(format!(
                        "{device} is not yet supported in this Candle build; select CPU (Candle)."
                    ));
                } else {
                    self.error_message = None;
                }
                Task::none()
            }
            Message::PickModelPathClicked => Task::perform(
                async {
                    rfd::AsyncFileDialog::new()
                        .pick_folder()
                        .await
                        .map(|handle| handle.path().to_path_buf())
                },
                Message::ModelPathPicked,
            ),
            Message::ModelPathPicked(path) => {
                if path.is_some() {
                    self.engine_config.model_path = path;
                    self.invalidate_loaded_model();
                }
                Task::none()
            }
            Message::LoadModelClicked => self.start_load_model(),
            Message::ModelLoaded(result) => {
                match result {
                    Ok(engine) => {
                        self.status_message = Some(format!(
                            "Model ready: {} ({} Hz)",
                            engine.config().model,
                            engine.sample_rate()
                        ));
                        self.tts_engine = Some(engine);
                        self.model_state = ModelState::Ready;
                        self.error_message = None;

                        if self.pending_synthesis {
                            self.pending_synthesis = false;
                            let raw_text = self.text_content.text();
                            if !raw_text.trim().is_empty() {
                                return self.start_synthesis(raw_text);
                            }
                        }
                    }
                    Err(err) => {
                        self.pending_synthesis = false;
                        self.tts_engine = None;
                        self.model_state = ModelState::Unloaded;
                        self.error_message = Some(format!("Failed to load TTS model: {err}"));
                    }
                }
                Task::none()
            }
            Message::VoiceInstructChanged(val) => {
                self.voice_instruct_input = val.clone();
                let trimmed = val.trim().to_string();
                self.synthesis_params.voice_instruct = if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed)
                };
                Task::none()
            }
            Message::SpeedChanged(speed) => {
                self.synthesis_params.speed = speed;
                Task::none()
            }
            Message::SynthesizeClicked => {
                let raw_text = self.text_content.text();
                tracing::info!(
                    text_len = raw_text.len(),
                    model_loaded = self.tts_engine.is_some(),
                    "SynthesizeClicked"
                );
                if raw_text.trim().is_empty() {
                    self.error_message =
                        Some("Paste or type some text before synthesizing.".to_string());
                    return Task::none();
                }
                if self.tts_engine.is_none() {
                    self.pending_synthesis = true;
                    return self.start_load_model();
                }
                self.start_synthesis(raw_text)
            }
            Message::SynthesisEvent(event) => {
                match event {
                    SynthesisEvent::Progress { completed, total } => {
                        self.synthesis_state = SynthesisState::Running { completed, total };
                    }
                    SynthesisEvent::Finished(Ok(audio)) => {
                        self.synthesis_state = SynthesisState::Idle;
                        self.status_message = Some(format!(
                            "Synthesized {:.1}s of audio ({} Hz)",
                            audio.duration_secs(),
                            audio.sample_rate
                        ));
                        self.stop_playback();
                        self.synthesized_audio = Some(audio);
                        self.error_message = None;
                    }
                    SynthesisEvent::Finished(Err(err)) => {
                        self.synthesis_state = SynthesisState::Idle;
                        self.error_message = Some(format!("Synthesis failed: {err}"));
                    }
                }
                Task::none()
            }
            Message::TogglePlaybackClicked => {
                let Some(audio) = &self.synthesized_audio else {
                    return Task::none();
                };
                match self.playback_state {
                    PlaybackState::Stopped => match AudioPlayer::play(audio) {
                        Ok(player) => {
                            self.audio_player = Some(player);
                            self.playback_state = PlaybackState::Playing;
                            self.error_message = None;
                        }
                        Err(err) => {
                            self.error_message = Some(format!("Audio playback failed: {err}"));
                        }
                    },
                    PlaybackState::Playing => {
                        if let Some(player) = &self.audio_player {
                            if player.is_finished() {
                                self.stop_playback();
                            } else {
                                player.pause();
                                self.playback_state = PlaybackState::Paused;
                            }
                        }
                    }
                    PlaybackState::Paused => {
                        if let Some(player) = &self.audio_player {
                            player.resume();
                            self.playback_state = PlaybackState::Playing;
                        }
                    }
                }
                Task::none()
            }
            Message::StopPlaybackClicked => {
                self.stop_playback();
                Task::none()
            }
            Message::ExportWavClicked => {
                if self.synthesized_audio.is_none() {
                    return Task::none();
                }

                Task::perform(
                    async move {
                        rfd::AsyncFileDialog::new()
                            .add_filter("WAV Audio", &["wav"])
                            .set_file_name("tts_output.wav")
                            .save_file()
                            .await
                            .map(|handle| handle.path().to_path_buf())
                    },
                    Message::WavExportPathPicked,
                )
            }
            Message::WavExportPathPicked(path) => {
                let (Some(path), Some(audio)) = (path, self.synthesized_audio.clone()) else {
                    return Task::none();
                };
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            write_wav_file(&path, &audio)
                                .map(|()| path)
                                .map_err(|e| e.to_string())
                        })
                        .await
                        .map_err(|e| format!("export worker panicked: {e}"))?
                    },
                    Message::WavExported,
                )
            }
            Message::WavExported(result) => {
                match result {
                    Ok(path) => {
                        self.status_message = Some(format!("Exported WAV to {}", path.display()));
                        self.error_message = None;
                    }
                    Err(err) => {
                        self.error_message = Some(format!("Failed to export WAV: {err}"));
                    }
                }
                Task::none()
            }
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        let top = top_bar::view(self.status_message.as_deref());
        let editor_panel = editor::view(&self.text_content);

        let model_path_label = self
            .engine_config
            .model_path
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str());

        let has_text = !self.text_content.text().trim().is_empty();

        let tts_panel = tts_bar::view(tts_bar::TtsBarState {
            model_family: self.engine_config.model,
            language: self.synthesis_params.language,
            device: self.engine_config.device,
            model_path_label,
            voice_instruct: &self.voice_instruct_input,
            speed: self.synthesis_params.speed,
            model_state: &self.model_state,
            synthesis_state: &self.synthesis_state,
            playback_state: self.playback_state,
            has_text,
            audio_duration_secs: self
                .synthesized_audio
                .as_ref()
                .map(SynthesizedAudio::duration_secs),
            audio_sample_rate: self.synthesized_audio.as_ref().map(|a| a.sample_rate),
        });

        let mut root = column![top].spacing(12).padding(12);

        if let Some(err) = &self.error_message {
            let error_card = container(text(err).size(12).color(theme::RED))
                .style(|_t| container::Style {
                    background: Some(iced::Background::Color(theme::BASE)),
                    border: iced::Border {
                        color: theme::RED,
                        width: 1.0,
                        radius: 6.0.into(),
                    },
                    ..Default::default()
                })
                .padding([8, 12]);
            root = root.push(error_card);
        }

        root.push(editor_panel).push(tts_panel).into()
    }

    pub fn theme(&self) -> Theme {
        Theme::custom(
            "hyprland-catppuccin".to_string(),
            iced::theme::Palette {
                background: theme::CRUST,
                text: theme::TEXT,
                primary: theme::ACCENT,
                success: theme::GREEN,
                danger: theme::RED,
            },
        )
    }

    fn invalidate_loaded_model(&mut self) {
        self.tts_engine = None;
        self.pending_synthesis = false;
        self.model_state = ModelState::Unloaded;
    }

    fn start_load_model(&mut self) -> Task<Message> {
        let config = self.engine_config.clone();
        if !config.device.is_available() {
            self.pending_synthesis = false;
            self.error_message = Some(format!(
                "{} is unavailable in this build. Please switch device to CPU (Candle).",
                config.device
            ));
            return Task::none();
        }
        self.model_state = ModelState::Loading;
        self.error_message = None;
        self.status_message = Some(format!("Loading {} via Candle...", config.model));

        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    LocalTtsEngine::load(config)
                        .map(Arc::new)
                        .map_err(|e| e.to_string())
                })
                .await
                .map_err(|e| format!("worker panicked: {e}"))?
            },
            Message::ModelLoaded,
        )
    }

    fn stop_playback(&mut self) {
        if let Some(player) = self.audio_player.take() {
            player.stop();
        }
        self.playback_state = PlaybackState::Stopped;
    }

    fn start_synthesis(&mut self, raw_text: String) -> Task<Message> {
        let Some(engine) = self.tts_engine.clone() else {
            self.error_message = Some("Load a TTS model before synthesizing.".to_string());
            return Task::none();
        };

        let chunks = split_into_chunks(&raw_text, &ChunkerConfig::default());
        if chunks.is_empty() {
            self.error_message = Some("Entered text has no synthesizable content.".to_string());
            return Task::none();
        }

        let total = chunks.len();
        let params = self.synthesis_params.clone();
        self.synthesis_state = SynthesisState::Running {
            completed: 0,
            total,
        };
        self.error_message = None;
        self.status_message = Some(format!("Synthesizing {total} chunks via Candle..."));

        let stream = iced::stream::channel(32, move |mut sender| async move {
            let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
            let handle = tokio::task::spawn_blocking(move || {
                engine.synthesize_chunks(&chunks, &params, 220, |progress| {
                    let _ = tx.send(SynthesisEvent::Progress {
                        completed: progress.completed,
                        total: progress.total,
                    });
                })
            });

            while let Some(event) = rx.recv().await {
                let _ = sender.send(event).await;
            }

            let final_event = match handle.await {
                Ok(Ok(audio)) => SynthesisEvent::Finished(Ok(audio)),
                Ok(Err(err)) => SynthesisEvent::Finished(Err(err.to_string())),
                Err(err) => SynthesisEvent::Finished(Err(format!("worker panicked: {err}"))),
            };
            let _ = sender.send(final_event).await;
        });

        Task::run(stream, Message::SynthesisEvent)
    }
}
