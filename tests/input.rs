//! Typing in the chat input, without a model: the test host starts and stops turns through
//! the panel's sink, as an app would, but runs nothing.

use agentai::Prompt;
use egui::accesskit::Role;
use egui::{Event, Key, KeyboardShortcut, Modifiers};
use egui_agent_chat::{
    Answer, ChatAction, ChatPanel, ChatSink, Choice, Question, QuestionLayout, SendShortcut,
    context_block, context_block_hidden,
};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::ops::{Deref, DerefMut};

/// A panel and a host that only tells it that a sent turn runs, until Stop.
struct Host {
    chat: ChatPanel,
    sink: ChatSink,
    actions: Vec<ChatAction>,
}

impl Host {
    fn handle(&mut self, actions: Vec<ChatAction>) {
        for action in actions {
            match &action {
                ChatAction::Send(prompt) => self.sink.turn_started(prompt),
                ChatAction::Stop => self.sink.turn_stopped(),
                _ => {}
            }
            self.actions.push(action);
        }
    }

    /// Stops the running turn, as the host's own Stop would.
    fn stop(&mut self) {
        self.sink.turn_stopped();
    }
}

impl Deref for Host {
    type Target = ChatPanel;
    fn deref(&self) -> &ChatPanel {
        &self.chat
    }
}

impl DerefMut for Host {
    fn deref_mut(&mut self) -> &mut ChatPanel {
        &mut self.chat
    }
}

fn harness(setup: impl FnOnce(&mut ChatPanel)) -> Harness<'static, Host> {
    harness_with_ui(setup, |ui, chat| chat.ui(ui))
}

fn harness_with_ui(
    setup: impl FnOnce(&mut ChatPanel),
    mut app: impl FnMut(&mut egui::Ui, &mut ChatPanel) -> Vec<ChatAction> + 'static,
) -> Harness<'static, Host> {
    let mut chat = ChatPanel::new();
    setup(&mut chat);
    let sink = chat.sink(|| {});
    let host = Host {
        chat,
        sink,
        actions: Vec::new(),
    };
    let mut harness = Harness::builder()
        .with_size(egui::vec2(400.0, 600.0))
        .with_context_setup(egui_agent_chat::ChatPanel::setup)
        .build_ui_state(
            move |ui, host: &mut Host| {
                let actions = app(ui, &mut host.chat);
                host.handle(actions);
            },
            host,
        );
    // As an app would, so attached images can be drawn
    egui_extras::install_image_loaders(&harness.ctx);
    harness.get_by_role(Role::MultilineTextInput).click();
    harness.run();
    harness
}

/// Lets the panel send and take in that the turn started.
fn send_steps(harness: &mut Harness<'_, Host>) {
    harness.run_steps(2);
}

/// Types two lines joined with `new_line`, then sends them with `send`.
fn type_and_send(shortcut: SendShortcut, new_line: Modifiers, send: Modifiers) {
    let mut harness = harness(|chat| chat.set_send_shortcut(shortcut));
    harness.event(Event::Text("first".into()));
    harness.key_press_modifiers(new_line, Key::Enter);
    harness.event(Event::Text("second".into()));
    harness.run();
    assert!(
        !harness.state().is_running(),
        "the new line sent the message"
    );
    assert_eq!(
        harness
            .get_by_role(Role::MultilineTextInput)
            .value()
            .as_deref(),
        Some("first\nsecond")
    );

    harness.key_press_modifiers(send, Key::Enter);
    send_steps(&mut harness);
    assert!(harness.state().is_running(), "the shortcut did not send");
}

#[test]
fn enter_sends_and_shift_enter_adds_a_line() {
    type_and_send(SendShortcut::Enter, Modifiers::SHIFT, Modifiers::NONE);
}

#[test]
fn shift_enter_sends_and_enter_adds_a_line() {
    type_and_send(SendShortcut::ShiftEnter, Modifiers::NONE, Modifiers::SHIFT);
}

#[test]
fn custom_shortcut_sends_and_enter_adds_a_line() {
    let shortcut = SendShortcut::Custom(KeyboardShortcut::new(Modifiers::COMMAND, Key::Enter));
    type_and_send(shortcut, Modifiers::NONE, Modifiers::COMMAND);
}

#[test]
fn empty_input_is_not_sent() {
    let mut harness = harness(|_| {});
    harness.event(Event::Text("  ".into()));
    harness.key_press(Key::Enter);
    harness.step();
    assert!(!harness.state().is_running());
}

#[test]
fn sending_and_stopping_are_reported() {
    let mut harness = harness(|_| {});
    harness.event(Event::Text("hi".into()));
    harness.key_press(Key::Enter);
    send_steps(&mut harness);
    assert_eq!(
        harness.state().actions,
        [ChatAction::Send(Prompt::text("hi"))]
    );
    assert!(harness.state().is_running());

    harness.get_by_label_contains("Stop").click();
    harness.run();
    assert_eq!(
        harness.state().actions,
        [ChatAction::Send(Prompt::text("hi")), ChatAction::Stop]
    );
    assert!(!harness.state().is_running());
    // The stopped turn stays
    assert_eq!(harness.state().history().len(), 1);
}

#[test]
fn toolbar_can_be_hidden() {
    assert!(harness(|_| {}).query_by_label_contains("Send").is_some());

    let mut harness = harness(|chat| chat.set_toolbar(false));
    assert!(harness.query_by_label_contains("Send").is_none());
    // The shortcut still sends
    harness.event(Event::Text("hi".into()));
    harness.key_press(Key::Enter);
    send_steps(&mut harness);
    assert!(harness.state().is_running());
}

#[test]
fn own_toolbar_widgets_can_change_the_input() {
    let mut harness = harness_with_ui(
        |_| {},
        |ui, chat| {
            chat.ui_with_toolbar(ui, |toolbar| {
                if toolbar.button("Attach").clicked() {
                    toolbar.input().push_str("/tmp/file.txt");
                }
            })
        },
    );
    harness.event(Event::Text("Read ".into()));
    harness.run();
    harness.get_by_label("Attach").click();
    harness.run();
    assert_eq!(
        harness
            .get_by_role(Role::MultilineTextInput)
            .value()
            .as_deref(),
        Some("Read /tmp/file.txt")
    );
    // The built-in button is still there
    harness.get_by_label_contains("Send").click();
    send_steps(&mut harness);
    assert!(harness.state().is_running());
}

/// A small PNG.
fn image() -> agentai::Media {
    let image = image::RgbImage::from_pixel(8, 8, image::Rgb([220, 20, 20]));
    let mut png = std::io::Cursor::new(Vec::new());
    image.write_to(&mut png, image::ImageFormat::Png).unwrap();
    agentai::Media::from_bytes("image/png", png.into_inner()).with_name("red.png")
}

#[test]
fn images_need_the_capability() {
    let mut harness = harness(|_| {});
    assert!(
        !harness.state_mut().attach(image()),
        "text-only model took an image"
    );

    harness
        .state_mut()
        .set_capabilities(egui_agent_chat::ModelCapabilities::default().with_images(true));
    assert!(harness.state_mut().attach(image()));
    harness.run();
    assert!(
        harness.query_by_label("Remove").is_some(),
        "no attachment shown"
    );

    // Turning images off drops the attached ones
    harness
        .state_mut()
        .set_capabilities(egui_agent_chat::ModelCapabilities::default());
    harness.run();
    assert!(harness.query_by_label("Remove").is_none());
}

#[test]
fn an_image_alone_can_be_sent_and_removed() {
    let mut harness = harness(|chat| {
        chat.set_capabilities(egui_agent_chat::ModelCapabilities::default().with_images(true));
    });
    harness.state_mut().attach(image());
    harness.state_mut().attach(image());
    harness.run();
    harness.get_all_by_label("Remove").next().unwrap().click();
    harness.run();
    assert_eq!(harness.get_all_by_label("Remove").count(), 1);

    harness.get_by_role(Role::MultilineTextInput).click();
    harness.run();
    harness.key_press(Key::Enter);
    send_steps(&mut harness);
    assert!(
        harness.state().is_running(),
        "an image without text was not sent"
    );
    // The spinner keeps repainting, so step instead of waiting to settle
    harness.run_steps(2);
    assert!(
        harness.query_by_label("Remove").is_none(),
        "the attachment stayed"
    );
}

#[test]
fn two_chats_in_one_frame_have_their_own_input() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(800.0, 600.0))
        .with_context_setup(egui_agent_chat::ChatPanel::setup)
        .build_ui_state(
            |ui, (left, right): &mut (ChatPanel, ChatPanel)| {
                ui.columns(2, |columns| {
                    left.ui(&mut columns[0]);
                    right.ui(&mut columns[1]);
                });
            },
            (ChatPanel::new(), ChatPanel::new()),
        );
    harness.run();
    harness
        .get_all_by_role(Role::MultilineTextInput)
        .next()
        .unwrap()
        .click();
    harness.run();
    harness.event(Event::Text("left".into()));
    harness.run();
    let values: Vec<_> = harness
        .get_all_by_role(Role::MultilineTextInput)
        .map(|input| input.value())
        .collect();
    assert_eq!(values, [Some("left".to_owned()), Some(String::new())]);
}

/// A chat with nothing typed; its actions are in the host.
fn harness_with_events() -> Harness<'static, Host> {
    harness(|_| {})
}

fn colors() -> Question {
    Question::new(
        "q1",
        "Which color?",
        vec![Choice::text("red", "Red"), Choice::text("blue", "Blue")],
    )
}

fn submit_disabled(harness: &Harness<'_, Host>) -> bool {
    harness
        .get_by_label("Submit")
        .accesskit_node()
        .is_disabled()
}

fn answered(harness: &Harness<'_, Host>) -> Vec<(String, Answer)> {
    harness
        .state()
        .actions
        .iter()
        .filter_map(|action| match action {
            ChatAction::QuestionAnswered { id, answer } => Some((id.clone(), answer.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn a_question_is_answered_with_one_choice() {
    let mut harness = harness_with_events();
    harness.state_mut().ask(colors());
    harness.run();
    assert!(submit_disabled(&harness), "nothing chosen yet");

    harness.get_by_label("Red").click();
    harness.run();
    harness.get_by_label("Blue").click();
    harness.run();
    harness.get_by_label("Submit").click();
    harness.run();
    let chosen = Answer::Chosen {
        choices: vec!["blue".into()],
        other: None,
    };
    assert_eq!(answered(&harness), [("q1".into(), chosen)]);
    assert!(
        harness.query_by_label("Submit").is_none(),
        "the form stayed"
    );
}

#[test]
fn other_takes_the_users_own_answer() {
    let mut harness = harness_with_events();
    harness
        .state_mut()
        .ask(colors().with_other("Another color"));
    harness.run();
    harness
        .get_by_role_and_label(Role::RadioButton, "Another color")
        .click();
    harness.run();
    assert!(submit_disabled(&harness), "Other without text");

    // The text field has the focus
    harness.event(Event::Text("green".into()));
    harness.run();
    // A multi-line field: Enter adds a line, it does not submit
    harness.key_press(Key::Enter);
    harness.event(Event::Text("but darker".into()));
    harness.run();
    assert!(answered(&harness).is_empty());
    harness.get_by_label("Submit").click();
    harness.run();
    let chosen = Answer::Chosen {
        choices: Vec::new(),
        other: Some("green\nbut darker".into()),
    };
    assert_eq!(answered(&harness), [("q1".into(), chosen)]);
    assert!(harness.state().history().is_empty());
}

#[test]
fn several_images_can_be_chosen_side_by_side() {
    let mut harness = harness_with_events();
    harness
        .state_mut()
        .set_question_layout(QuestionLayout::Horizontal);
    let question = Question::new(
        "q2",
        "Which pictures?",
        vec![
            Choice::image("one", "First", image()),
            Choice::image("two", "Second", image()),
        ],
    )
    .with_multiple(true);
    harness.state_mut().ask(question);
    harness.run();
    // The picture and its checkbox both choose
    harness.get_by_role_and_label(Role::Image, "Second").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::CheckBox, "First")
        .click();
    harness.run();
    harness.get_by_label("Submit").click();
    harness.run();
    let chosen = Answer::Chosen {
        choices: vec!["one".into(), "two".into()],
        other: None,
    };
    assert_eq!(answered(&harness), [("q2".into(), chosen)]);
}

#[test]
fn a_question_can_be_declined_or_dismissed() {
    let mut harness = harness_with_events();
    harness.state_mut().ask(colors());
    harness.run();
    harness.get_by_label("Skip").click();
    harness.run();
    assert_eq!(answered(&harness), [("q1".into(), Answer::Declined)]);

    harness.state_mut().ask(colors().with_declinable(false));
    harness.run();
    assert!(harness.query_by_label("Skip").is_none());
    harness.state_mut().dismiss_question("q1");
    harness.run();
    assert!(harness.query_by_label("Submit").is_none());
    assert_eq!(answered(&harness).len(), 1);
}

#[test]
fn writing_in_the_other_field_chooses_it() {
    let mut harness = harness_with_events();
    harness.state_mut().ask(
        colors()
            .with_other("Something is wrong")
            .with_other_hint("What should change?"),
    );
    harness.run();
    assert!(
        harness
            .query_by_label("Choose an answer to submit")
            .is_some(),
        "Submit does not say what is missing"
    );

    harness.get_by_label("Red").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::RadioButton, "Something is wrong")
        .click();
    harness.run();
    assert!(
        harness
            .query_by_label("Write your answer to submit")
            .is_some()
    );
    // Back to Red: the field stays, and writing in it chooses Other again
    harness.get_by_label("Red").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MultilineTextInput, "Something is wrong")
        .click();
    harness.run();
    harness.event(Event::Text("too dark".into()));
    harness.run();
    harness.get_by_label("Submit").click();
    harness.run();
    let chosen = Answer::Chosen {
        choices: Vec::new(),
        other: Some("too dark".into()),
    };
    assert_eq!(answered(&harness), [("q1".into(), chosen)]);
}

#[test]
fn the_decline_button_can_be_named() {
    let mut harness = harness_with_events();
    harness
        .state_mut()
        .ask(colors().with_declinable_label("None of them"));
    harness.run();
    assert!(harness.query_by_label("Skip").is_none());
    harness.get_by_label("None of them").click();
    harness.run();
    assert_eq!(answered(&harness), [("q1".into(), Answer::Declined)]);
}

#[test]
fn an_image_can_be_shown_large() {
    let mut harness = harness_with_events();
    let question = Question::new("q3", "Which?", vec![Choice::image("one", "First", image())])
        .with_image_size(egui::vec2(48.0, 48.0));
    harness.state_mut().ask(question);
    harness.run();
    harness.get_by_label("Enlarge").click();
    harness.run();
    assert!(harness.query_by_label("Close").is_some(), "not enlarged");
    harness.get_by_label("Close").click();
    harness.run();
    assert!(harness.query_by_label("Close").is_none(), "not closed");
    // Enlarging does not choose
    assert!(submit_disabled(&harness));
    assert!(answered(&harness).is_empty());
}

/// The text of the first message in the history.
fn first_text(chat: &ChatPanel) -> String {
    match &chat.history()[0].parts[..] {
        [agentai::Part::Text(text)] => text.clone(),
        parts => panic!("not one text part: {parts:?}"),
    }
}

#[test]
fn pending_context_goes_with_the_next_message() {
    let label = "Project changes will be sent with your message";
    let mut harness = harness(|chat| {
        chat.set_pending_context(
            vec![("Project changes".into(), "main.rs: +1".into())],
            Some(label.into()),
        )
    });
    assert!(harness.query_by_label_contains(label).is_some());
    harness.event(Event::Text("hi".into()));
    harness.key_press(Key::Enter);
    send_steps(&mut harness);
    harness.state_mut().stop();
    harness.run();
    assert!(harness.query_by_label_contains(label).is_none());
    assert_eq!(
        first_text(harness.state()),
        format!(
            "{}\n\nhi",
            context_block_hidden("Project changes", "main.rs: +1")
        )
    );
    // The model gets it, the user sees only what they wrote
    assert!(harness.query_by_label_contains("hi").is_some());
    assert!(harness.query_by_label_contains("Project changes").is_none());

    // Sent once only
    assert_eq!(
        harness.state_mut().with_pending_context("again"),
        Prompt::text("again")
    );
}

#[test]
fn an_empty_pending_context_shows_no_label() {
    let harness =
        harness(|chat| chat.set_pending_context(Vec::new(), Some("Changes will be sent".into())));
    assert!(
        harness
            .query_by_label_contains("Changes will be sent")
            .is_none()
    );
}

#[test]
fn hidden_context_is_not_drawn() {
    let harness = harness(|chat| {
        chat.set_history(vec![
            agentai::Message::user(context_block_hidden("Secret state", "a = 1")),
            agentai::Message::assistant("Noted."),
            agentai::Message::user(format!(
                "{}\n\n{}\n\nShown text",
                context_block_hidden("Other state", "b = 2"),
                context_block("Shown notes", "c")
            )),
        ])
    });
    assert!(harness.query_by_label_contains("Noted.").is_some());
    assert!(harness.query_by_label_contains("Shown text").is_some());
    assert!(harness.query_by_label_contains("Shown notes").is_some());
    assert!(harness.query_by_label_contains("Secret state").is_none());
    assert!(harness.query_by_label_contains("Other state").is_none());
}

#[test]
fn set_history_replaces_the_drawn_user_bubble() {
    let mut harness =
        harness(|chat| chat.set_history(vec![agentai::Message::user("first message")]));
    assert!(harness.query_by_label_contains("first message").is_some());
    harness
        .state_mut()
        .set_history(vec![agentai::Message::user("second message")]);
    harness.run();
    assert!(harness.query_by_label_contains("second message").is_some());
    assert!(harness.query_by_label_contains("first message").is_none());
}

#[test]
fn each_turn_draws_its_own_user_bubble() {
    let mut harness = harness(|_| {});
    harness.event(Event::Text("alpha".into()));
    harness.key_press(Key::Enter);
    send_steps(&mut harness);
    harness.state_mut().stop();
    harness.run();
    assert!(harness.query_by_label_contains("alpha").is_some());

    // The second turn's prompt lands on the same cache key as the first one's
    harness.event(Event::Text("beta".into()));
    harness.key_press(Key::Enter);
    send_steps(&mut harness);
    assert!(
        harness.query_by_label_contains("beta").is_some(),
        "the second turn drew the first turn's user bubble"
    );
}

#[test]
fn a_long_input_scrolls_within_a_quarter_of_the_chat() {
    let mut harness = harness(|_| {});
    let text = (1..=60).map(|i| format!("line {i}")).collect::<Vec<_>>();
    harness.event(Event::Text(text.join("\n")));
    // Back to the start, so the top of the field is the top of what is shown
    harness.key_press_modifiers(Modifiers::COMMAND, Key::ArrowUp);
    harness.run_steps(3);
    let top = harness.get_by_role(Role::MultilineTextInput).rect().min.y;
    let send = harness.get_by_label_contains("Send").rect().min.y;
    assert!(
        send - top <= 600.0 / 4.0 + 12.0,
        "the input takes {} of 600 points",
        send - top
    );
}
