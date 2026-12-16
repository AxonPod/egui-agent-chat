# Migration

## From 0.7 to 0.8

0.8 takes the icons from the [lucide-icons](https://docs.rs/lucide-icons) crate instead of a
bundled font, moves the font's installation to your app, and drops the `sendable` history fix:
filtering is agentai's job now.

```toml
# 0.7
agentai = "0.7.5"
# 0.8
agentai = "0.7.6"
```

### 1. Install the icon font once at startup

The panel no longer installs the font on its first frame. Call `setup` once when your app
starts, e.g. as the first line of eframe's creation closure:

```rust
egui_agent_chat::ChatPanel::setup(&cc.egui_ctx);
```

It is a no-op with the `icons` feature off, and adding the font twice is harmless. Without
the call, the icons render as tofu boxes. In `egui_kittest` harnesses, install it with
`.with_context_setup(egui_agent_chat::ChatPanel::setup)` on the builder: it must run before the
harness's first frame, which `build_ui_state` renders during construction.

### 2. Use `lucide_icons::Icon` instead of the constants

The `&str` constants in `egui_agent_chat::icons` (`SEND`, `BOT`, ...) are removed. Depend on
`lucide-icons = "1.92"` yourself and mix the glyph into text with `char::from`:

```rust
// 0.7
format!("{} Send", egui_agent_chat::icons::SEND)
// 0.8
use lucide_icons::Icon;
format!("{} Send", char::from(Icon::Send))
```

The old constants were glyphs, so `format!("{SEND} Send")` worked; `Display` for `Icon`
prints the icon's *name*, not its glyph, so go through `char::from`. The mapping:

| 0.7 constant     | 0.8 variant            |
| ---------------- | ---------------------- |
| `BOT`            | `Icon::Bot`            |
| `BRAIN`          | `Icon::Brain`          |
| `CIRCLE_HELP`    | `Icon::CircleHelp`     |
| `CHECK`          | `Icon::Check`          |
| `HOURGLASS`      | `Icon::Hourglass`      |
| `IMAGE`          | `Icon::Image`          |
| `IMAGE_PLUS`     | `Icon::ImagePlus`      |
| `MAXIMIZE`       | `Icon::Maximize`       |
| `PAPERCLIP`      | `Icon::Paperclip`      |
| `SEND`           | `Icon::Send`           |
| `SQUARE`         | `Icon::Square`         |
| `TRIANGLE_ALERT` | `Icon::TriangleAlert`  |
| `USER`           | `Icon::User`           |
| `WRENCH`         | `Icon::Wrench`         |
| `X`              | `Icon::X`              |

### 3. egui 0.38

0.8 uses egui 0.38, so your `egui`, `eframe` and `egui_extras` dependencies must move to
the same line:

```toml
# 0.7
egui = "0.37"
eframe = "0.37"
# 0.8
egui = "0.38"
eframe = "0.38"
```

The only API change the widget needed was `visuals().code_bg_color` becoming
`visuals().code.bg_color`; your own code may need more.

### 4. The new `icons` feature (optional)

`icons` is on by default. With it off, the widget draws plain text instead of icons and
`lucide-icons` is not compiled into your app at all:

```toml
egui-agent-chat = { version = "0.8", default-features = false, features = ["tokio"] }
```

### 5. `sendable` is removed

Dropping assistant messages that hold only reasoning, like a turn stopped while the model was
thinking, is agentai's job now, not the widget's; `sendable` and its module are gone. Pass
your history to the agent as it is:

```rust
// 0.7
let history_in = egui_agent_chat::sendable(&history);
agent.run_stream::<String>(prompt).with_history(&history_in).await?
// 0.8
agent.run_stream::<String>(prompt).with_history(history).await?
```

The `Driver` sends its history as it is too. This needs agentai 0.7.6 or later: it leaves
out of the request the thinking Claude models would reject, while your history keeps
everything.

## From 0.6 to 0.7

0.7 needs agentai 0.7.5 or later, which keeps the final answer's reasoning, signed thinking
blocks included, in `AgentResult::new_messages`:

```toml
agentai = "0.7.5"
egui-agent-chat = "0.7"
```

`with_final_reasoning` is gone. If you run the agent in your own loop, save `new_messages` as
they are:

```rust
// 0.6
Ok(result) => history.extend(with_final_reasoning(&result)),
// 0.7
Ok(result) => history.extend(result.new_messages),
```

Do not add `result.reasoning_content` to the last message yourself: it is already there.
Code that uses `Driver` needs no change.

## From 0.5 to 0.6

0.6 uses agentai 0.7 instead of 0.6. The chat's API has not changed, but it takes and gives
agentai types (`Agent`, `Message`, `Prompt`, `EventListener`), so your `agentai` dependency
must move to the same line:

```toml
# 0.5
agentai = "0.6"
egui-agent-chat = "0.5"
# 0.6
agentai = "0.7"
egui-agent-chat = "0.6"
```

Then port your own agentai code with agentai's `MIGRATION.md` (section 0.6.0 → 0.7.0). What
matters most in a chat app:

- A hand-written `ToolBox` returns `ToolResult<ToolReturn>`: wrap the output with `.into()`.
  `#[toolbox]` methods need no change.
- An empty prompt fails with `AgentError::EmptyPrompt`. The panel never sends one; check
  prompts you send from code with `Driver::send` or your own loop.
- Tools that return `ToolReturn::Deferred` (background tasks) need a host that starts the
  tasks and passes their handles to the next run. `Driver` does not do that yet: its runs drop
  unstarted tasks, so use your own loop for such tools.

## From 0.4 to 0.5

In 0.5 the panel is a view, not the agent's driver. `ChatPanel` no longer holds the agent or
runs turns. Your app runs the agent, either with the ready-made `Driver` or with its own loop.
The panel shows the run through a `ChatSink`, and `ui()` returns what the person did
(`ChatAction`) instead of what the agent did (`ChatEvent`).

What you get for the change: a turn runs whether or not the panel is drawn, the conversation
exists before any panel and without one, and one run can be shown in several panels.

The look, the composer, the questions, attachments, the toolbar and `ModelCapabilities` work
as before.

### 1. Create a `Driver` and a panel, and connect them

Before:

```rust
let chat = ChatPanel::new(runtime.handle().clone(), agent);
```

After:

```rust
use egui_agent_chat::{ChatPanel, Driver};

let mut driver = Driver::new(runtime.handle().clone(), agent);
let chat = ChatPanel::new();
let ctx = cc.egui_ctx.clone(); // e.g. from eframe's CreationContext
driver.add_sink(chat.sink(move || ctx.request_repaint()));
```

`Driver::new` takes the same arguments `ChatPanel::new` took: any `Spawn` (a tokio `Handle`,
`SmolGlobal`, `Arc<smol::Executor>` or a closure) and an `Agent` or `Arc<Agent>`. Keep the
driver in your app next to the panel. The `wake` closure of `sink` asks egui for a repaint
when something arrives; before, the panel did that itself.

### 2. Pass the panel's actions to the driver

Before:

```rust
for event in chat.ui(ui) {
    // ...
}
```

After:

```rust
for action in chat.ui(ui) {
    driver.handle(&action);
}
```

`ui()` and `ui_with_toolbar()` now return `Vec<ChatAction>`. Without `driver.handle`, Send
and Stop do nothing.

### 3. Replace the methods that moved

| 0.4 (`ChatPanel`)              | 0.5                                                          |
| ------------------------------ | ------------------------------------------------------------ |
| `chat.send(ctx, prompt)`       | `driver.send(chat.with_pending_context(prompt))`             |
| `chat.cancel()`                | `driver.stop()`                                              |
| `chat.history()`               | `driver.history()` (a `Vec`, also with no panel)             |
| `chat.set_history(messages)`   | `driver.set_history(messages)` (also updates its panels)     |
| `chat.is_running()`            | `driver.is_running()`                                        |

`chat.with_pending_context(prompt)` adds the context set with `set_pending_context`, as `send`
did; leave it out when you don't use pending context. `chat.history()`, `chat.set_history()`
and `chat.is_running()` still exist, but they are about what the panel shows: they change on
the panel's next `ui()`, and `chat.set_history` no longer stops a turn.

### 4. Replace the events

`ChatEvent` is gone. What the person did comes as `ChatAction`; what the agent did, your app
knows from the driver or from its own loop.

| 0.4 `ChatEvent`                    | 0.5                                                                  |
| ---------------------------------- | -------------------------------------------------------------------- |
| `TurnStarted`                      | `ChatAction::Send(prompt)`, or your own call to `driver.send`        |
| `TurnFinished`, `TurnStopped`      | `driver.is_running()` turns `false`; the turn is in `driver.history()` |
| `TurnFailed { error }`             | The error is shown in the chat and kept in the history               |
| `ToolCalled`, `ToolFinished`       | Your own listener, see step 6                                        |
| `QuestionAnswered { id, answer }`  | `ChatAction::QuestionAnswered { id, answer }`                        |

For example, to save the history when a turn ends:

```rust
let was_running = driver.is_running();
for action in chat.ui(ui) {
    driver.handle(&action);
}
if was_running && !driver.is_running() {
    save(&driver.history());
}
```

### 5. Questions from tools

`chat.ask(question)` and `chat.dismiss_question(id)` work as before. A tool can now show its
question itself, from the agent's task, with a clone of the panel's sink:
`sink.ask(question)`. That replaces the channel from the tool to the app; the answer still
comes back as `ChatAction::QuestionAnswered`, and your app passes it to the waiting tool.
`examples/chat/ask.rs` shows the whole tool.

### 6. Running the agent yourself (optional)

Without the `Driver`, run the agent on your runtime and give a clone of the sink to agentai's
`listen`. `ChatSink` is an agentai `EventListener`; tell it what agentai's events do not
carry:

```rust
use egui_agent_chat::{sendable, with_final_reasoning};

sink.turn_started(&prompt);
let history_in = sendable(&history);
let run = async {
    agent.run_stream::<String>(prompt).with_history(&history_in).await?
        .listen(sink.clone()).await
};
match run.await {
    Ok(result) => history.extend(with_final_reasoning(&result)),
    Err(error) => sink.turn_failed(&error),
}
```

On `ChatAction::Stop`, drop or abort the run's future and call `sink.turn_stopped()`.
`sendable` and `with_final_reasoning` are the two history fixes the panel used to make
internally. To watch tool calls (the old `ToolCalled` and `ToolFinished`), write your own
`EventListener` that handles `RunEvent::ToolCall` and `RunEvent::ToolResult` and passes every
event on to the sink's `on_event`.

### 7. Cargo features

`Spawn`, `Task` and `Driver` are behind the new feature `driver`. The features `tokio` (the
default) and `smol` turn it on, so most apps change nothing. With
`default-features = false` and no runtime feature, there is no `Driver`: run the agent
yourself (step 6), or add `features = ["driver"]` and use a closure as the `Spawn`.
