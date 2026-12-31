//! Panel Agent AI: ide, izin, perkiraan biaya, rencana, persetujuan, dan hasil.
use super::lang::S;
use super::theme::{bold, modal, pal, wide};
use super::{App, Msg};
use crate::agent::{Consent, Phase, Plan, Task, estimate, frames};
use crate::llm::{Client, Provider, cli_logged_in, cli_path, load_prices};
use crate::model::*;
use crate::store::Settings;
use crate::{llm, secrets};
use eframe::egui::{self, RichText};
use egui_phosphor::regular as ic;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;

pub struct AgentUi {
    pub idea: String,
    pub consent: Consent,
    pub models: Vec<String>,
    pub logged_in: Option<bool>,
    key: String,
    has_key: bool,
    checked: Option<Provider>,
    /// Menunggu jawaban di dialog izin.
    ask: Option<Vec<String>>,
    plan: Option<Plan>,
    task: Option<Arc<Task>>,
    edit_connection: bool,
}
impl AgentUi {
    pub fn new(_: &Settings) -> AgentUi {
        AgentUi { idea: String::new(), consent: Consent::default(), models: vec![], logged_in: None, key: String::new(), has_key: false, checked: None, ask: None, plan: None, task: None, edit_connection: false }
    }
}

impl App {
    pub(crate) fn client(&self) -> Client {
        let p = Provider::from_id(&self.settings.provider);
        Client { provider: p, model: self.settings.models.get(p.id()).cloned().unwrap_or_else(|| p.default_model().into()), local_url: self.settings.local_url.clone() }
    }
    fn refresh_provider(&mut self, p: Provider) {
        self.agent_ui.checked = Some(p);
        self.agent_ui.models.clear();
        self.agent_ui.key.clear();
        self.agent_ui.logged_in = None;
        self.agent_ui.has_key = self.client().key().is_some();
        let (tx, lib) = (self.tx.clone(), self.lib.clone());
        std::thread::spawn(move || {
            if p.is_cli() {
                if cli_path(p).is_some() {
                    let _ = tx.send(Msg::Login(cli_logged_in(p).unwrap_or(false)));
                }
            } else if p != Provider::Local && load_prices().is_ok() {
                let _ = tx.send(Msg::Prices);
            }
            lib.ping();
        });
    }
    /// Periksa sambungan sekali untuk penyedia yang sedang dipilih.
    pub(crate) fn check_provider(&mut self) {
        let p = self.client().provider;
        if self.agent_ui.checked != Some(p) {
            self.refresh_provider(p);
        }
    }
    pub(crate) fn ready(&self, cl: &Client) -> bool {
        match cl.provider {
            Provider::ClaudeCli | Provider::CodexCli => cli_path(cl.provider).is_some() && self.agent_ui.logged_in != Some(false),
            Provider::Local => !cl.model.is_empty(),
            _ => self.agent_ui.has_key && !cl.model.is_empty(),
        }
    }

    fn connection(&mut self, ui: &mut egui::Ui, cl: &Client) {
        let c = pal(ui.ctx());
        let p = cl.provider;
        egui::ComboBox::from_id_salt("penyedia").width(ui.available_width() - 10.0).selected_text(p.label()).show_ui(ui, |ui| {
            // Program langganan (Claude Code, Codex) hanya ada di komputer.
            for x in Provider::ALL.into_iter().filter(|x| !crate::sistem::PONSEL || !x.is_cli()) {
                if ui.selectable_label(p == x, x.label()).clicked() {
                    self.settings.provider = x.id().into();
                    self.save_settings();
                }
            }
        });
        if p.is_cli() {
            let name = if p == Provider::ClaudeCli { "Claude Code" } else { "Codex" };
            let (t, col) = match (cli_path(p).is_some(), self.agent_ui.logged_in) {
                (false, _) => (self.tf1(S::NotInstalledCli, name), c.danger),
                (_, None) => (self.tf1(S::CheckingCli, name), c.dim),
                (_, Some(true)) => (self.tf2(S::CliReady, ic::CHECK, name), c.ok),
                (_, Some(false)) => (self.tf2(S::CliNotLoggedIn, name, name), c.danger),
            };
            ui.label(RichText::new(t).color(col));
            ui.label(RichText::new(self.t(S::CliOfficialNote)).color(c.dim).small());
            return;
        }
        if p == Provider::Local {
            ui.label(self.t(S::ServerAddress));
            let r = ui.add(egui::TextEdit::singleline(&mut self.settings.local_url).desired_width(f32::INFINITY));
            if r.lost_focus() {
                self.save_settings();
                // Kunci yang tersimpan hanya berlaku untuk server yang sama.
                self.agent_ui.has_key = self.client().key().is_some();
            }
            ui.label(RichText::new(self.t(S::LocalServerNote)).color(c.dim).small());
        }
        if self.agent_ui.has_key {
            ui.horizontal(|ui| {
                ui.label(RichText::new(self.tf1(S::ApiKeySaved, ic::CHECK)).color(c.ok));
                if ui.button(self.t(S::DeleteKey)).clicked() {
                    match secrets::delete(p.id()) {
                        Ok(()) => self.agent_ui.has_key = false,
                        Err(e) => self.fail(format!("{e:#}")),
                    }
                }
            });
        } else {
            ui.label(if p == Provider::Local { self.t(S::ApiKeyOptional) } else { self.t(S::ApiKey) });
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.agent_ui.key).password(true).desired_width(ui.available_width() - 90.0));
                if ui.add_enabled(!self.agent_ui.key.trim().is_empty(), egui::Button::new(self.t(S::SaveKey))).clicked() {
                    match self.client().save_key(&self.agent_ui.key) {
                        Ok(()) => {
                            self.agent_ui.has_key = true;
                            self.agent_ui.key.clear();
                        }
                        Err(e) => self.fail(format!("{e:#}")),
                    }
                }
            });
            ui.label(RichText::new(if crate::sistem::PONSEL { self.t(S::KeyStoredEncrypted) } else { self.t(S::KeyStoredWindows) }).color(c.dim).small());
        }
        ui.label(self.t(S::Model));
        let mut m = cl.model.clone();
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut m).desired_width(ui.available_width() - 110.0));
            if ui.button(self.t(S::LoadList)).clicked() {
                let (cl, tx, lib) = (cl.clone(), self.tx.clone(), self.lib.clone());
                std::thread::spawn(move || {
                    let _ = tx.send(Msg::Models(cl.models().map_err(|e| format!("{e:#}"))));
                    lib.ping();
                });
            }
        });
        if !self.agent_ui.models.is_empty() {
            egui::ComboBox::from_id_salt("daftar-model").width(ui.available_width() - 10.0).selected_text(self.t(S::PickFromList)).show_ui(ui, |ui| {
                for x in &self.agent_ui.models {
                    ui.selectable_value(&mut m, x.clone(), x);
                }
            });
        }
        if m != cl.model {
            self.settings.models.insert(p.id().into(), m);
            self.save_settings();
        }
    }

    pub(crate) fn agent_tab(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        let cl = self.client();
        self.check_provider();
        let phase = self.agent.phase();
        if matches!(phase, Phase::Review(_)) {
            // Selalu terlihat, sepanjang apa pun naskahnya.
            egui::Panel::bottom("setuju").frame(egui::Frame::new().inner_margin(egui::Margin { top: 8, ..Default::default() })).show(ui, |ui| self.decide(ui, &cl));
        }
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.set_max_width(ui.available_width() - 6.0);
            let ok = self.ready(&cl);
            if ok && !self.agent_ui.edit_connection {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{} {}", ic::PLUGS_CONNECTED, cl.provider.label())).color(c.dim));
                    if !self.agent.busy() && ui.button(self.t(S::ChangeConnection)).clicked() {
                        self.agent_ui.edit_connection = true;
                    }
                });
            } else {
                ui.label(bold(self.t(S::ConnectAi)));
                self.connection(ui, &cl);
                if ok && ui.button(self.t(S::Done)).clicked() {
                    self.agent_ui.edit_connection = false;
                }
                ui.separator();
            }
            match &phase {
                Phase::Idle | Phase::Failed(_) => {
                    if let Phase::Failed(e) = &phase {
                        ui.label(RichText::new(format!("{} {e}", ic::WARNING)).color(c.danger));
                        self.undo_button(ui);
                    }
                    self.idea(ui, &cl, ok);
                }
                Phase::Planning => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(self.t(S::AgentMakingScript));
                    });
                    self.log(ui);
                    self.stop(ui);
                }
                Phase::Review(p) => {
                    if self.agent_ui.plan.is_none() {
                        self.agent_ui.plan = Some(p.clone());
                    }
                    self.review(ui);
                }
                Phase::Working => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(self.t(S::AgentEditingTimeline));
                    });
                    self.log(ui);
                    self.stop(ui);
                }
                Phase::Done(s) => {
                    ui.label(bold(self.tf1(S::DoneHeading, ic::CHECK_CIRCLE)).color(c.ok).size(16.0));
                    ui.label(s);
                    let u = self.agent.state.lock().unwrap().usage;
                    ui.label(RichText::new(self.tf1(S::Estimate, if u == llm::Usage::default() { self.t(S::UsageNotReported).into() } else { cl.cost_text(u) })).color(c.dim).small());
                    ui.horizontal(|ui| {
                        if ui.add(egui::Button::new(bold(self.t(S::Export)).color(c.on_accent)).fill(c.accent)).clicked() {
                            self.open_export();
                        }
                        self.undo_button(ui);
                    });
                    if ui.button(self.t(S::NewIdea)).clicked() {
                        self.agent.reset();
                    }
                    self.log(ui);
                }
            }
        });
        self.consent_dialog(ui.ctx());
    }
    fn undo_button(&mut self, ui: &mut egui::Ui) {
        let mark = self.agent.state.lock().unwrap().undo_mark;
        if mark.is_some_and(|m| self.editor.lock().unwrap().undo_depth() > m) && ui.button(self.tf1(S::UndoAllAgent, ic::ARROW_U_UP_LEFT)).clicked() {
            self.agent.undo_all();
            self.agent.reset();
        }
    }
    fn stop(&mut self, ui: &mut egui::Ui) {
        if ui.button(self.tf1(S::Stop, ic::STOP)).clicked() {
            self.agent.cancel.store(true, Relaxed);
        }
    }
    fn log(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        for l in &self.agent.state.lock().unwrap().log {
            let (i, col) = if l.ok { (ic::CHECK, c.dim) } else { (ic::X, c.danger) };
            ui.horizontal_top(|ui| {
                ui.label(RichText::new(i).color(col));
                ui.add(egui::Label::new(RichText::new(&l.text).color(col)).wrap());
            });
        }
    }

    fn idea(&mut self, ui: &mut egui::Ui, cl: &Client, ok: bool) {
        let c = pal(ui.ctx());
        ui.label(bold(self.t(S::VideoIdea)));
        let hint = self.t(S::IdeaVideoHint);
        let r = ui.add(egui::TextEdit::multiline(&mut self.agent_ui.idea).desired_rows(5).desired_width(f32::INFINITY).hint_text(hint));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, self.t(S::IdeaVideoA11y)));
        ui.add_space(4.0);
        ui.label(bold(self.t(S::SendableMediaData)));
        let speech_text = self.t(S::SpeechTextFromVideo);
        let speech_hover = self.t(S::SpeechTextHover);
        ui.checkbox(&mut self.agent_ui.consent.transcript, speech_text).on_hover_text(speech_hover);
        ui.add_enabled_ui(!cl.provider.is_cli(), |ui| {
            if cl.provider.is_cli() {
                self.agent_ui.consent.frames = false;
            }
            let small_frames = self.t(S::SmallFrameClips);
            let frames_hover = self.t(S::SmallFramesHover);
            let sub_unavail = self.t(S::SubscriptionUnavailable);
            ui.checkbox(&mut self.agent_ui.consent.frames, small_frames).on_hover_text(frames_hover).on_disabled_hover_text(sub_unavail);
        });
        ui.label(RichText::new(self.tf1(S::WithoutConsentNote, cl.receiver())).color(c.dim).small());
        let u = estimate(&self.p, &self.lib, &self.agent_ui.idea, self.agent_ui.consent);
        ui.label(RichText::new(self.tf1(S::Estimate, cl.cost_text(u))).color(c.dim));
        if self.p.media.is_empty() {
            ui.label(RichText::new(self.t(S::ImportMediaFirst)).color(c.danger));
        }
        let go = ok && !self.p.media.is_empty() && !self.agent_ui.idea.trim().is_empty();
        if wide(ui, go, self.t(S::MakeScriptPlan)) {
            let k = self.agent_ui.consent;
            if k.transcript || k.frames {
                let mut v = vec![];
                if k.transcript {
                    v.extend(self.p.media.iter().filter(|m| m.kind == MediaKind::Video && m.has_audio).map(|m| self.tf1(S::SpeechTextFromFile, m.name.clone())));
                }
                if k.frames {
                    let f = frames(&self.p, &self.lib);
                    let kb: usize = f.iter().map(|x| x.1.len()).sum::<usize>() / 1024;
                    v.push(self.tf2(S::SmallFrameClipsCount, f.len(), kb));
                }
                self.agent_ui.ask = Some(v);
            } else {
                self.begin();
            }
        }
    }
    fn begin(&mut self) {
        self.agent_ui.plan = None;
        let t = Arc::new(Task { client: self.client(), idea: self.agent_ui.idea.trim().into(), consent: self.agent_ui.consent, speech_model: self.settings.whisper_model.clone(), language: self.settings.language.clone() });
        self.agent_ui.task = Some(t.clone());
        self.agent.start_plan(t);
    }
    fn consent_dialog(&mut self, ctx: &egui::Context) {
        let Some(v) = self.agent_ui.ask.clone() else { return };
        let who = self.client().receiver();
        modal(ctx, "izin").show(ctx, |ui| {
            super::theme::fit(ui, 420.0);
            ui.heading(self.t(S::AllowSend));
            ui.label(self.tf1(S::WillSendTo, who));
            for x in &v {
                ui.label(format!("• {x}"));
            }
            ui.label(if self.agent_ui.consent.transcript { self.t(S::AlwaysSentList) } else { self.t(S::AlwaysSentListNoTranscript) });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let c = pal(ui.ctx());
                if ui.add(egui::Button::new(bold(self.t(S::AllowAndContinue)).color(c.on_accent)).fill(c.accent)).clicked() {
                    self.agent_ui.ask = None;
                    self.begin();
                }
                if ui.button(self.t(S::Cancel)).clicked() {
                    self.agent_ui.ask = None;
                }
            });
        });
    }

    fn review(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        let review_plan = self.t(S::ReviewPlan);
        let nothing_changed = self.t(S::NothingChangedYet);
        let title_l = self.t(S::Title);
        let script_l = self.t(S::Script);
        let steps_l = self.t(S::Steps);
        let remove_step = self.t(S::RemoveStep);
        let add_step = self.tf1(S::AddStep, ic::PLUS);
        let dur_label = self.agent_ui.plan.as_ref().filter(|p| p.duration > 0.0).map(|p| self.tf1(S::EstimatedDuration, p.duration));
        let Some(p) = &mut self.agent_ui.plan else { return };
        ui.label(bold(review_plan).size(16.0));
        ui.label(RichText::new(nothing_changed).color(c.dim));
        ui.label(title_l);
        ui.add(egui::TextEdit::singleline(&mut p.title).desired_width(f32::INFINITY));
        ui.label(script_l);
        ui.add(egui::TextEdit::multiline(&mut p.script).desired_rows(6).desired_width(f32::INFINITY));
        ui.label(steps_l);
        let mut del = None;
        for (i, s) in p.steps.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!("{}.", i + 1));
                ui.add(egui::TextEdit::multiline(s).desired_rows(1).desired_width(ui.available_width() - 40.0));
                if ui.button(ic::X).on_hover_text(remove_step).clicked() {
                    del = Some(i);
                }
            });
        }
        if let Some(i) = del {
            p.steps.remove(i);
        }
        if ui.button(add_step).clicked() {
            p.steps.push(String::new());
        }
        if let Some(l) = dur_label {
            ui.label(l);
        }
        if !p.notes.trim().is_empty() {
            ui.label(RichText::new(&p.notes).color(c.dim));
        }
    }
    fn decide(&mut self, ui: &mut egui::Ui, cl: &Client) {
        let c = pal(ui.ctx());
        let Some(plan) = self.agent_ui.plan.clone() else { return };
        let u = estimate(&self.p, &self.lib, &self.agent_ui.idea, self.agent_ui.consent);
        ui.label(RichText::new(self.tf1(S::WorkEstimate, cl.cost_text(u))).color(c.dim).small());
        if wide(ui, !plan.steps.iter().all(|s| s.trim().is_empty()), self.t(S::ApproveAndDo))
            && let Some(t) = self.agent_ui.task.clone()
        {
            self.agent.approve(t, plan);
        }
        if ui.button(self.t(S::Cancel)).clicked() {
            self.agent_ui.plan = None;
            self.agent.reset();
        }
    }
}
