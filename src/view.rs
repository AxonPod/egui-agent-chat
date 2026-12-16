//! Drawing of the chat, straight from agentai messages.

use crate::context::{is_visible, split_context};
use crate::media::MediaCache;
use crate::question::Forms;
use crate::{Composer, InputSettings, Note, SendShortcut, SessionMarks, Toolbar, Turn};
use agentai::{Media, Message, Part, Prompt, Role, ToolCall, ToolResponse};
use egui::{
    Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea, TextEdit, TextStyle,
    Ui,
};
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};
#[cfg(feature = "icons")]
use lucide_icons::Icon;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::Path;

pub enum InputAction {
    Send(Prompt),
    Stop,
}

/// What drawing keeps between frames.
#[derive(Default)]
pub struct Caches {
    pub markdown: CommonMarkCache,
    pub media: MediaCache,
    /// The input's hint, with the send shortcut it was built for; it is rebuilt only when
    /// the shortcut changes.
    pub hint: Option<(SendShortcut, String)>,
    /// What each drawn user bubble computed from its text, keyed by whether it is in the
    /// history or the running turn and by the bubble's index in that list. An entry is
    /// remeasured when its message's text changed, and `set_history` clears them all. The
    /// widths are measured with the font and style of that moment: changing the theme or
    /// the fonts mid-session shows until the history is reloaded.
    pub bubbles: HashMap<(bool, usize), UserBubble>,
}

/// What a user bubble computed once from its message's text: its context blocks, its text
/// with hard breaks and the width of its longest line.
#[derive(Debug, Default)]
pub struct UserBubble {
    /// The group's text parts joined with `'\0'`; the entry is remeasured when the message
    /// changed.
    source: String,
    /// One entry per text part of the message.
    parts: Vec<PartBubble>,
    /// The width of the longest line without wrapping.
    width: f32,
}

/// One text part of a user bubble: what it shows instead of its context blocks.
#[derive(Debug, Default)]
struct PartBubble {
    /// The visible context blocks, (title, body), in order.
    contexts: Vec<(String, String)>,
    /// The text after the context blocks, with hard breaks; empty when nothing is left.
    text: String,
}

/// The hint shown in the empty input, cached in `cache` per send shortcut, so
/// `format_shortcut` runs only when the shortcut changes.
pub(crate) fn hint(cache: &mut Caches, shortcut: SendShortcut, ctx: &egui::Context) -> String {
    if cache.hint.as_ref().is_none_or(|(s, _)| *s != shortcut) {
        cache.hint = Some((shortcut, shortcut.hint(ctx)));
    }
    cache.hint.as_ref().expect("just set").1.clone()
}

/// Space between the chat and the edges of its `Ui`.
const MARGIN: i8 = 12;

/// Largest part of the chat's height the text field takes before it scrolls.
const MAX_INPUT_FRACTION: f32 = 0.25;

/// The input at the bottom: the label of the pending context, the attached images, the text
/// field and, unless the toolbar is off, the toolbar with the host's widgets from `add_widgets`
/// on the left and Send or Stop on the right. The text field grows with its text up to
/// [`MAX_INPUT_FRACTION`] of the chat's height, then scrolls.
#[allow(clippy::too_many_arguments)]
pub fn input(
    ui: &mut Ui,
    id: egui::Id,
    composer: &mut Composer,
    running: bool,
    settings: InputSettings,
    pending_label: Option<&str>,
    cache: &mut Caches,
    add_widgets: impl FnOnce(&mut Toolbar<'_>),
) -> Option<InputAction> {
    let mut action = None;
    let max_text_height = ui.available_height() * MAX_INPUT_FRACTION;
    let margin = Margin {
        left: MARGIN,
        right: MARGIN,
        top: 8,
        bottom: MARGIN,
    };
    egui::Panel::bottom(id.with("input"))
        .frame(Frame::new().inner_margin(margin))
        .show(ui, |ui| {
            let id = ui.scope_id().with("chat_input_text");
            let focused = ui.memory(|m| m.has_focus(id));
            // Taken before the text field, which would add a line
            let mut send = focused && ui.input_mut(|i| settings.send_shortcut.consume(i));
            if settings.capabilities.images && ui.input(|i| !i.raw.hovered_files.is_empty()) {
                #[cfg(feature = "icons")]
                ui.label(
                    RichText::new(format!("{} Drop images to attach", char::from(Icon::Image)))
                        .weak(),
                );
                #[cfg(not(feature = "icons"))]
                ui.label(RichText::new("Drop images to attach").weak());
            }
            if let Some(label) = pending_label {
                #[cfg(feature = "icons")]
                ui.label(RichText::new(format!("{} {label}", char::from(Icon::Paperclip))).weak());
                #[cfg(not(feature = "icons"))]
                ui.label(RichText::new(label).weak());
            }
            attachments(ui, &mut composer.attachments, &mut cache.media);
            ScrollArea::vertical()
                .id_salt(id.with("scroll"))
                .max_height(max_text_height)
                .auto_shrink([false, true])
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    ui.add(
                        TextEdit::multiline(&mut composer.text)
                            .id(id)
                            .desired_rows(3)
                            .hint_text(hint(cache, settings.send_shortcut, ui.ctx()))
                            .desired_width(f32::INFINITY),
                    );
                });
            if settings.toolbar {
                ui.add_space(4.0);
                egui::Sides::new().show(
                    ui,
                    |ui| {
                        add_widgets(&mut Toolbar::new(
                            ui,
                            composer,
                            running,
                            settings.capabilities,
                        ))
                    },
                    |ui| {
                        if running {
                            #[cfg(feature = "icons")]
                            let label = format!("{} Stop", char::from(Icon::Square));
                            #[cfg(not(feature = "icons"))]
                            let label = "Stop";
                            if ui.button(label).clicked() {
                                action = Some(InputAction::Stop);
                            }
                        } else {
                            #[cfg(feature = "icons")]
                            let label = format!("{} Send", char::from(Icon::Send));
                            #[cfg(not(feature = "icons"))]
                            let label = "Send";
                            if ui.button(label).clicked() {
                                send = true;
                            }
                        }
                    },
                );
            }
            if send
                && !running
                && let Some(prompt) = composer.take_prompt()
            {
                action = Some(InputAction::Send(prompt));
            }
        });
    action
}

/// Largest size of an image in the message being written.
const ATTACHMENT_SIZE: egui::Vec2 = egui::vec2(96.0, 64.0);
/// Largest size of an image in a sent message.
const MESSAGE_IMAGE_SIZE: egui::Vec2 = egui::vec2(240.0, 240.0);

/// The images attached to the message being written, each with a button that removes it.
fn attachments(ui: &mut Ui, attachments: &mut Vec<Media>, cache: &mut MediaCache) {
    if attachments.is_empty() {
        return;
    }
    let mut remove = None;
    ui.horizontal_wrapped(|ui| {
        for (i, media) in attachments.iter().enumerate() {
            ui.push_id(i, |ui| {
                let name = media.name.as_deref().unwrap_or("image");
                match cache.image(media) {
                    Some(image) => {
                        let image = image
                            .fit_to_original_size(1.0)
                            .max_size(ATTACHMENT_SIZE)
                            .corner_radius(CornerRadius::same(6));
                        ui.add(image).on_hover_text(name);
                    }
                    None => {
                        #[cfg(feature = "icons")]
                        ui.label(format!("{} {name}", char::from(Icon::Paperclip)));
                        #[cfg(not(feature = "icons"))]
                        ui.label(name);
                    }
                }
                #[cfg(feature = "icons")]
                let button = ui
                    .small_button(char::from(Icon::X).to_string())
                    .on_hover_text("Remove");
                #[cfg(not(feature = "icons"))]
                let button = ui.small_button("×").on_hover_text("Remove");
                // Screen readers say "Remove", not the icon
                button
                    .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Remove"));
                if button.clicked() {
                    remove = Some(i);
                }
            });
        }
    });
    if let Some(i) = remove {
        attachments.remove(i);
    }
    ui.add_space(4.0);
}

/// The stored history, then the running or unfinished turn.
pub fn conversation(
    ui: &mut Ui,
    id: egui::Id,
    cache: &mut Caches,
    history: &[Message],
    turn: Option<&Turn>,
    marks: &SessionMarks,
    forms: &mut Forms,
) {
    ScrollArea::vertical()
        .id_salt(id.with("messages"))
        .auto_shrink(false)
        .stick_to_bottom(true)
        .show(ui, |ui| {
            Frame::new()
                .inner_margin(Margin::symmetric(MARGIN, 0))
                .show(ui, |ui| messages(ui, cache, history, turn, marks, forms));
        });
}

fn messages(
    ui: &mut Ui,
    cache: &mut Caches,
    history: &[Message],
    turn: Option<&Turn>,
    marks: &SessionMarks,
    forms: &mut Forms,
) {
    ui.set_width(ui.available_width());
    if history.is_empty() && turn.is_none() && !forms.has_pending() {
        ui.add_space(24.0);
        ui.vertical_centered(|ui| ui.weak("No messages yet"));
    }
    ui.push_id("history", |ui| {
        show_messages(
            ui,
            cache,
            history,
            &marks.failed_tools,
            &marks.notes,
            forms,
            false,
            false,
        );
    });
    if let Some(turn) = turn {
        ui.push_id("turn", |ui| {
            // The notes are for the history, not for the turn
            let no_notes = HashMap::new();
            show_messages(
                ui,
                cache,
                &turn.messages,
                &marks.failed_tools,
                &no_notes,
                forms,
                true,
                true,
            );
        });
    }
    ui.push_id("questions", |ui| forms.show_rest(ui, cache));
    ui.add_space(8.0);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Speaker {
    User,
    Agent,
}

/// One bubble: a user message, or everything the agent did in reply to it.
#[derive(Debug)]
struct Group<'a> {
    speaker: Speaker,
    messages: Vec<&'a Message>,
    /// The index of the group's last message in the list it came from.
    last: usize,
}

/// Groups messages into bubbles: the assistant messages and tool results that follow a user
/// message form one group. Other roles are not shown.
fn groups(messages: &[Message]) -> Vec<Group<'_>> {
    let mut groups: Vec<Group> = Vec::new();
    for (i, message) in messages.iter().enumerate() {
        let speaker = match message.role {
            Role::User => Speaker::User,
            Role::Assistant | Role::Tool => Speaker::Agent,
            _ => continue,
        };
        match groups.last_mut() {
            Some(group) if speaker == Speaker::Agent && group.speaker == Speaker::Agent => {
                group.messages.push(message);
                group.last = i;
            }
            _ => groups.push(Group {
                speaker,
                messages: vec![message],
                last: i,
            }),
        }
    }
    groups
}

/// The result of the tool call `call_id`, `None` while the tool runs.
fn tool_result<'a>(messages: &[&'a Message], call_id: &str) -> Option<&'a ToolResponse> {
    messages
        .iter()
        .flat_map(|m| &m.parts)
        .find_map(|part| match part {
            Part::ToolResponse(response) if response.call_id == call_id => Some(response),
            _ => None,
        })
}

/// `running` adds a spinner to the last bubble, and an empty agent bubble if the agent has
/// not answered yet. `turn` says the list is the running turn, so its bubbles do not share
/// cache keys with the history's.
#[allow(clippy::too_many_arguments)]
fn show_messages(
    ui: &mut Ui,
    cache: &mut Caches,
    messages: &[Message],
    failed_tools: &HashSet<String>,
    notes: &HashMap<usize, Note>,
    forms: &mut Forms,
    running: bool,
    turn: bool,
) {
    let mut groups = groups(messages);
    if running && groups.last().is_none_or(|g| g.speaker != Speaker::Agent) {
        groups.push(Group {
            speaker: Speaker::Agent,
            messages: Vec::new(),
            last: usize::MAX,
        });
    }
    let last = groups.len().saturating_sub(1);
    for (i, group) in groups.iter().enumerate() {
        let note = notes.get(&group.last);
        let bubble = group.speaker == Speaker::Agent || user_is_visible(group);
        if !bubble && note.is_none() {
            continue;
        }
        ui.add_space(GROUP_SPACING);
        ui.push_id(i, |ui| {
            match group.speaker {
                Speaker::User if bubble => show_user(ui, cache, (turn, i), group),
                Speaker::User => {}
                Speaker::Agent => {
                    show_agent(ui, cache, group, failed_tools, forms, running && i == last)
                }
            }
            if let Some(note) = note {
                show_note(ui, note);
            }
        });
    }
}

/// How a turn that is in the history ended early.
fn show_note(ui: &mut Ui, note: &Note) {
    match note {
        Note::Stopped => {
            ui.weak("Stopped.");
        }
        Note::Failed(error) => {
            ui.colored_label(ui.visuals().error_fg_color, format!("Error: {error}"));
        }
    }
}

/// Space between the bubbles.
pub(crate) const GROUP_SPACING: f32 = 12.0;

/// A spinner as tall as a line of text.
fn spinner(ui: &mut Ui) {
    let size = ui.text_style_height(&TextStyle::Body);
    ui.add(egui::Spinner::new().size(size));
}

/// Whether the user's message has anything to show: media, text or a context block that is not
/// hidden.
fn user_is_visible(group: &Group) -> bool {
    group
        .messages
        .iter()
        .flat_map(|m| &m.parts)
        .any(|part| match part {
            Part::Text(text) => is_visible(text),
            Part::Media(_) => true,
            _ => false,
        })
}

/// The user's message: a bubble in the accent color, on the right.
fn show_user(ui: &mut Ui, cache: &mut Caches, key: (bool, usize), group: &Group) {
    let fill = ui.visuals().selection.bg_fill;
    let margin = Margin::symmetric(12, 8);
    let max_width = ui.available_width() * 0.8 - margin.sum().x;
    let parts = || group.messages.iter().flat_map(|m| &m.parts);
    let has_media = parts().any(|part| matches!(part, Part::Media(_)));
    // Split the caches, so the measured bubble can be read while the markdown and the media
    // of the frame are drawn
    let Caches {
        markdown,
        media: media_cache,
        bubbles,
        ..
    } = cache;
    // or_insert would keep a stale entry whose message changed, so replace it
    if bubbles
        .get(&key)
        .is_none_or(|bubble| bubble.source != UserBubble::source_of(group))
    {
        bubbles.insert(key, UserBubble::measure(ui, group));
    }
    let bubble = &bubbles[&key];
    let mut width = bubble.width;
    if has_media {
        width = width.max(MESSAGE_IMAGE_SIZE.x);
    }
    let width = width.min(max_width);
    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
        Frame::new()
            .fill(fill)
            .corner_radius(CornerRadius::same(12))
            .inner_margin(margin)
            .show(ui, |ui| {
                ui.set_width(width);
                ui.visuals_mut().override_text_color = Some(ui.visuals().strong_text_color());
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    // Pictures first, as chat apps show them, then the text
                    if has_media {
                        ui.horizontal_wrapped(|ui| {
                            for media in parts().filter_map(|part| match part {
                                Part::Media(media) => Some(media),
                                _ => None,
                            }) {
                                show_media(ui, media_cache, media);
                            }
                        });
                    }
                    for (i, part) in bubble.parts.iter().enumerate() {
                        ui.push_id(i, |ui| show_user_text(ui, markdown, part));
                    }
                });
            });
    });
}

/// An image of a sent message, or the name of a file that is not one.
fn show_media(ui: &mut Ui, cache: &mut MediaCache, media: &Media) {
    let name = media.name.as_deref().unwrap_or(&media.content_type);
    match cache.image(media) {
        Some(image) => {
            // Its own size, not the height of the row it is in, up to the maximum
            let image = image
                .fit_to_original_size(1.0)
                .max_size(MESSAGE_IMAGE_SIZE)
                .corner_radius(CornerRadius::same(8));
            ui.add(image).on_hover_text(name);
        }
        None => {
            #[cfg(feature = "icons")]
            ui.label(format!("{} {name}", char::from(Icon::Paperclip)));
            #[cfg(not(feature = "icons"))]
            ui.label(name);
        }
    }
}

impl UserBubble {
    /// Computes what the bubble shows and how wide it is, once: the context blocks and the
    /// hard breaks of the drawing, and the width of the user's text without wrapping, so
    /// short messages get small bubbles. The width is measured on the Markdown source, code
    /// blocks in the monospace font; context blocks take all the width.
    fn measure(ui: &Ui, group: &Group) -> Self {
        let measure = |line: &str, style: TextStyle| {
            egui::WidgetText::from(line)
                .into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, style)
                .size()
                .x
        };
        // Room for the frame and the copy button of code blocks
        const CODE_BLOCK_PADDING: f32 = 48.0;
        // Room for the background of inline code
        const CODE_PADDING: f32 = 16.0;
        let mut bubble = Self::default();
        let mut width: f32 = 0.0;
        for part in group.messages.iter().flat_map(|m| &m.parts) {
            let Part::Text(text) = part else { continue };
            if !bubble.source.is_empty() {
                bubble.source.push('\0');
            }
            bubble.source.push_str(text);
            let (contexts, rest) = split_context(text);
            let contexts: Vec<_> = contexts
                .iter()
                .filter(|c| !c.hidden)
                .map(|c| (c.title.to_owned(), c.body.to_owned()))
                .collect();
            if contexts.is_empty() {
                let mut in_code = false;
                for line in rest.lines() {
                    if line.trim_start().starts_with("```") {
                        in_code = !in_code;
                    } else if in_code {
                        width = width.max(measure(line, TextStyle::Monospace) + CODE_BLOCK_PADDING);
                    } else {
                        let padding = if line.contains('`') {
                            CODE_PADDING
                        } else {
                            0.0
                        };
                        width = width.max(measure(line, TextStyle::Body) + padding);
                    }
                }
            } else {
                width = f32::INFINITY;
            }
            bubble.parts.push(PartBubble {
                contexts,
                text: if rest.is_empty() {
                    String::new()
                } else {
                    hard_line_breaks(&rest)
                },
            });
        }
        bubble.width = width;
        bubble
    }

    /// The group's text parts joined: the identity of what [`measure`](Self::measure) saw.
    fn source_of(group: &Group) -> String {
        let mut source = String::new();
        for part in group.messages.iter().flat_map(|m| &m.parts) {
            if let Part::Text(text) = part {
                if !source.is_empty() {
                    source.push('\0');
                }
                source.push_str(text);
            }
        }
        source
    }
}

/// The agent's answer, on the background: its reasoning, tool calls and text, in order.
fn show_agent(
    ui: &mut Ui,
    cache: &mut Caches,
    group: &Group,
    failed_tools: &HashSet<String>,
    forms: &mut Forms,
    running: bool,
) {
    ui.horizontal(|ui| {
        #[cfg(feature = "icons")]
        ui.label(RichText::new(format!("{} Agent", char::from(Icon::Bot))).strong());
        #[cfg(not(feature = "icons"))]
        ui.label(RichText::new("Agent").strong());
        if running {
            spinner(ui);
        }
    });
    ui.spacing_mut().item_spacing.y = 2.0;
    for (i, message) in group.messages.iter().enumerate() {
        // agentai stores the reasoning after the tool calls it led to; it came first
        let (reasoning, rest): (Vec<_>, Vec<_>) = message
            .parts
            .iter()
            .enumerate()
            .partition(|(_, part)| matches!(part, Part::Reasoning(_)));
        for (j, part) in reasoning.into_iter().chain(rest) {
            ui.push_id((i, j), |ui| match part {
                Part::Text(text) if !text.trim().is_empty() => {
                    CommonMarkViewer::new().show(ui, &mut cache.markdown, text);
                }
                Part::Reasoning(text) if !text.trim().is_empty() => {
                    #[cfg(feature = "icons")]
                    let thinking =
                        RichText::new(format!("{} Thinking", char::from(Icon::Brain))).weak();
                    #[cfg(not(feature = "icons"))]
                    let thinking = RichText::new("Thinking").weak();
                    egui::CollapsingHeader::new(thinking)
                        .default_open(false)
                        .show(ui, |ui| ui.label(RichText::new(text).weak().italics()));
                }
                Part::ToolCall(call) => {
                    show_tool(
                        ui,
                        &mut cache.media,
                        call,
                        tool_result(&group.messages, &call.id),
                        failed_tools.contains(&call.id),
                    );
                    forms.show(ui, cache, &call.id);
                }
                _ => {}
            });
        }
    }
}

/// The user's text, plain, after its context blocks that are not hidden.
fn show_user_text(ui: &mut Ui, markdown: &mut CommonMarkCache, part: &PartBubble) {
    for (i, (title, body)) in part.contexts.iter().enumerate() {
        #[cfg(feature = "icons")]
        let title = RichText::new(format!("{} {}", char::from(Icon::Paperclip), title)).weak();
        #[cfg(not(feature = "icons"))]
        let title = RichText::new(title.as_str()).weak();
        egui::CollapsingHeader::new(title)
            .id_salt(("context", i))
            .default_open(false)
            .show(ui, |ui| {
                CommonMarkViewer::new().show(ui, markdown, body);
            });
    }
    if !part.text.is_empty() {
        CommonMarkViewer::new().show(ui, markdown, &part.text);
    }
}

/// Makes every line break outside code blocks a Markdown hard break, so the user's message
/// keeps the lines it was typed in.
fn hard_line_breaks(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_code = false;
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        out.push_str(line);
        if line.trim_start().starts_with("```") {
            in_code = !in_code;
        } else if !in_code
            && !line.trim().is_empty()
            && lines.peek().is_some_and(|next| continues_paragraph(next))
        {
            out.push('\\');
        }
        out.push('\n');
    }
    out
}

/// Whether `line` continues the paragraph above it, rather than being empty or starting a
/// block (a break before a block would show as a backslash).
fn continues_paragraph(line: &str) -> bool {
    let line = line.trim_start();
    let starts_list_item = || {
        let digits = line.chars().take_while(char::is_ascii_digit).count();
        digits > 0 && matches!(line[digits..].chars().next(), Some('.' | ')'))
    };
    !line.is_empty()
        && !line.starts_with(['-', '*', '+', '#', '>', '|'])
        && !line.starts_with("```")
        && !starts_list_item()
}

fn show_tool(
    ui: &mut Ui,
    cache: &mut MediaCache,
    call: &ToolCall,
    response: Option<&ToolResponse>,
    is_error: bool,
) {
    let result = response.map(|r| r.text().unwrap_or_default());
    #[cfg(feature = "icons")]
    let header = {
        let status = match (&result, is_error) {
            (None, _) => char::from(Icon::Hourglass),
            (Some(_), true) => char::from(Icon::TriangleAlert),
            (Some(_), false) => char::from(Icon::Check),
        };
        RichText::new(format!(
            "{} {} {status}",
            char::from(Icon::Wrench),
            call.name
        ))
    };
    #[cfg(not(feature = "icons"))]
    let header = RichText::new(call.name.clone());
    let header = if is_error {
        header.color(ui.visuals().error_fg_color)
    } else {
        header
    };
    egui::CollapsingHeader::new(header)
        .default_open(false)
        .show(ui, |ui| {
            ui.label(RichText::new("Arguments").strong());
            json_tree(ui, &call.arguments);
            match &result {
                None => {
                    ui.horizontal(|ui| {
                        spinner(ui);
                        ui.weak("Running…");
                    });
                }
                Some(result) => {
                    ui.label(RichText::new("Result").strong());
                    code(ui, result);
                }
            }
        });
    // Pictures in or named in the result are shown below the call, always visible
    for media in response
        .iter()
        .flat_map(|r| &r.content)
        .filter_map(|part| match part {
            Part::Media(media) => Some(media),
            _ => None,
        })
    {
        show_media(ui, cache, media);
    }
    if let Some(result) = &result {
        for path in image_paths(result) {
            ui.add(
                egui::Image::new(format!("file://{path}"))
                    .max_width(320.0)
                    .corner_radius(CornerRadius::same(6)),
            )
            .on_hover_text(path);
        }
    }
}

/// Shows JSON as a tree: one row per field, objects and arrays as collapsible nodes.
fn json_tree(ui: &mut Ui, value: &Value) {
    match value {
        Value::Object(map) if map.is_empty() => {
            ui.weak("none");
        }
        Value::Object(map) => {
            for (key, value) in map {
                json_node(ui, key, value);
            }
        }
        Value::Array(items) => {
            for (i, value) in items.iter().enumerate() {
                json_node(ui, &format!("[{i}]"), value);
            }
        }
        scalar => json_scalar(ui, scalar),
    }
}

fn json_node(ui: &mut Ui, key: &str, value: &Value) {
    ui.push_id(key, |ui| match value {
        Value::Object(map) if !map.is_empty() => {
            egui::CollapsingHeader::new(RichText::new(format!("{key} {{{}}}", map.len())).strong())
                .default_open(true)
                .show(ui, |ui| json_tree(ui, value));
        }
        Value::Array(items) if !items.is_empty() => {
            egui::CollapsingHeader::new(RichText::new(format!("{key} [{}]", items.len())).strong())
                .default_open(true)
                .show(ui, |ui| json_tree(ui, value));
        }
        scalar => {
            ui.horizontal_top(|ui| {
                ui.label(RichText::new(format!("{key}:")).strong());
                json_scalar(ui, scalar);
            });
        }
    });
}

fn json_scalar(ui: &mut Ui, value: &Value) {
    let text = match value {
        Value::String(text) => RichText::new(text),
        Value::Null => RichText::new("null").weak(),
        Value::Object(_) => RichText::new("{}").weak(),
        Value::Array(_) => RichText::new("[]").weak(),
        other => RichText::new(other.to_string()).monospace(),
    };
    ui.add(egui::Label::new(text).wrap());
}

fn code(ui: &mut Ui, text: &str) {
    Frame::new()
        .fill(ui.visuals().code.bg_color)
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::same(6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(text).monospace().color(Color32::GRAY));
        });
}

/// Paths of existing image files mentioned in `text`.
fn image_paths(text: &str) -> Vec<&str> {
    text.split_whitespace()
        .map(|token| token.trim_matches(|c| matches!(c, '.' | ',' | '(' | ')' | '"' | '\'' | '`')))
        .filter(|token| {
            let lower = token.to_ascii_lowercase();
            [".png", ".jpg", ".jpeg", ".webp"]
                .iter()
                .any(|ext| lower.ends_with(ext))
                && Path::new(token).is_absolute()
                && Path::new(token).is_file()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn typed_lines_become_hard_breaks() {
        let text = "one\ntwo\n\nthree\n- a\n- b\n```\nx\ny\n```";
        assert_eq!(
            hard_line_breaks(text),
            "one\\\ntwo\n\nthree\n- a\n- b\n```\nx\ny\n```\n"
        );
    }

    #[test]
    fn run_is_grouped_and_tool_results_are_paired() {
        let call = ToolCall::new("c1", "generate_image", json!({"prompt": "fox"}));
        let history = vec![
            Message::user("hi"),
            Message::new(
                Role::Assistant,
                vec![
                    Part::Reasoning("think".into()),
                    Part::ToolCall(call.clone()),
                ],
            ),
            Message::tool_response(ToolResponse::new(&call, "saved /a.png")),
            Message::assistant("done"),
            Message::user("thanks"),
        ];
        let groups = groups(&history);
        let speakers: Vec<_> = groups.iter().map(|g| g.speaker).collect();
        assert_eq!(speakers, [Speaker::User, Speaker::Agent, Speaker::User]);
        assert_eq!(groups[1].messages.len(), 3);
        let result = tool_result(&groups[1].messages, "c1").and_then(ToolResponse::text);
        assert_eq!(result.as_deref(), Some("saved /a.png"));
        assert_eq!(tool_result(&groups[1].messages, "c2"), None);
    }

    #[test]
    fn hint_is_cached_until_the_shortcut_changes() {
        let ctx = egui::Context::default();
        let mut cache = Caches::default();
        let first = hint(&mut cache, SendShortcut::Enter, &ctx);
        let again = hint(&mut cache, SendShortcut::Enter, &ctx);
        assert_eq!(first, again);
        let other = hint(&mut cache, SendShortcut::ShiftEnter, &ctx);
        assert_ne!(first, other);
    }
}
