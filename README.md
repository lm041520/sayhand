# sayhand (Windows Voice Desktop Assistant)

[中文](README.zh-CN.md)

Voice control for the Windows desktop. You say what you want; a vision model looks at screenshots and operates the mouse and keyboard, or draws annotations and diagrams directly on the screen. Built with a Rust core and an Electron floating-orb desktop UI with Doubao Streaming ASR 2.0 — portable zip, zero browser extensions.

### Key Enhancements in This Fork

- **Desktop Floating Orb & Settings UI (`desktop/`)**: Crystal glass floating orb with a 348px live status capsule, system tray controls, and a Settings UI with step-by-step onboarding guides & links for **Doubao Streaming ASR 2.0 (single API Key)** and **DeepSeek / OpenAI**.
- **Voice Confirmation Intent**: Before irreversible actions (sending, deleting, closing), simply say "确认 / 可以 / 好的" to approve via intent recognition instead of pressing hotkeys.
- **Ultra-Fast DeepSeek with 94% Prompt Cache**: Exact 14px-grid 720p scaling (`1274×714`, zero server stretch), prefix-preserving multi-turn context (`keep_tokens = 44000`), HTTP/1.1 connection isolation, 8s `think` safety cap, and adaptive `plain` for repetitive actions. Real-world 14-minute multi-task run: **1.91s median latency, 3.07s P90, 92.9% median / 97.8% max cache hit, 0 errors, \$0.137 total cost**.
- **Long-Task & Desktop Awareness**: Includes upstream `v0.2.0` features (`second_look` 3-vote cropped aiming, `hands_off` 3s auto-resume, `remember` local preferences & 7-day `past_days` history, `watch` 20s fleeting-change replay), plus foreground window awareness, UIA fallback anchors on stalled clicks, and `take_note` Working Memory.
- **Models**: DeepSeek (recommended for cost/speed), OpenAI (API key or ChatGPT Plus/Pro plan), or any custom Responses-API-compatible provider.
- **Non-exclusive**: The program has its own pointer. Yours is borrowed only for the few milliseconds of a click and put back. Any click, wheel turn, or key press pauses it immediately and auto-resumes 3s after you let go.

> [!WARNING]
> When execution is enabled, a language model operates your PC and can misread the screen or click the wrong thing. Screenshots are sent to the provider you choose, and speech is sent to Doubao / your selected transcription service. Read [Privacy](#privacy) and [Safety](#safety) first.

## Quick Start (Portable Desktop Zip)

1. Download **`Sayhand-Desktop-Windows-Portable.zip`** from [Releases](https://github.com/lm041520/sayhand/releases) (no Rust, Node.js, or Python required).
2. Extract to a dedicated folder and double-click **`启动 Sayhand.vbs`** (no console window) or **`启动 Sayhand.bat`**.
3. On first launch, follow the built-in Settings onboarding guide to enter your **DeepSeek API Key** (or OpenAI / ChatGPT sign-in) and **Doubao Streaming ASR 2.0 API Key**.
4. Save and click the floating orb to start speaking.

## Requirements

### Running the portable package / executable

Download the zip from [Releases](https://github.com/lm041520/sayhand/releases) and unpack it into a folder of its own. The binaries are not code-signed, so Windows SmartScreen may warn on first start.

| | |
|---|---|
| OS | Windows 10 version 2004 (build 19041) or later, or Windows 11, x64 (macOS is not supported) |
| Runtime | None. C runtime and Electron runtime are bundled; no Rust, Node.js, Python, or Visual C++ Redistributable |
| Rights | A normal user. Administrator rights are needed only to operate windows that run as administrator |
| Hardware | A GPU driver with DXGI desktop duplication and a microphone |
| Account | One of the following |

| Setup | Needs | Speech |
|---|---|---|
| DeepSeek (Recommended) | `DEEPSEEK_API_KEY` | Built-in Doubao Streaming ASR 2.0 (or CLI push-to-talk) |
| OpenAI, API key | `OPENAI_API_KEY` | Doubao Streaming ASR 2.0, Live, or push-to-talk |
| OpenAI, ChatGPT plan | `sayhand login` (one-click in Settings) | Pair with Doubao Streaming ASR 2.0 (or typing only) |

### Building from source

- Rust stable, MSVC toolchain, edition 2024 (built with 1.100.1)
- Visual Studio 2022 Build Tools, workload "Desktop development with C++": compiler, linker and Windows SDK
- CMake in `PATH`, for libopus
- Optional: NASM in `PATH`, for a faster H.264 encoder

```powershell
cargo build --release
```

The result is `target\release\sayhand.exe`. Copy it to a folder of its own: it keeps its settings, prompts and logs beside itself.

## Usage

```powershell
.\sayhand.exe check           # writes settings.toml and prompts\, shows keys, microphones and displays. Offline
.\sayhand.exe run             # dry run
.\sayhand.exe run --execute   # operates the PC
```

`Ctrl+Alt+Shift+F9` starts and stops a session. Without Live, hold `F8` while speaking or type into the terminal. `Esc Esc` stops the current task. `sayhand --help` lists all commands.

### Keys

A key is looked up in this order:

1. the environment variable named by `key_env`
2. the user environment in the registry (`HKCU\Environment`), so that a variable set a moment ago works without a new terminal
3. a `.env` file beside `settings.toml`, see [.env.example](.env.example)

Keys are not accepted in `settings.toml`, are never logged, and are removed from error messages.

### ChatGPT plan

```powershell
.\sayhand.exe login
.\sayhand.exe run --auth chatgpt --execute    # or auth = "chatgpt" in [provider.openai]
```

This uses [Sign in with ChatGPT](https://developers.openai.com/siwc), which OpenAI offers for open-source projects and personal projects that run locally. It is a preview, for Plus and Pro. Requests count against your own plan; see your [usage](https://chatgpt.com/settings/usage). Tokens are stored in `%USERPROFILE%\.sayhand\chatgpt.dat`, encrypted with DPAPI for your Windows account. When the limit of the plan is reached the session ends; the program never switches to a paid API key by itself. Voice is not part of the plan: with `live` set, it is billed to `OPENAI_API_KEY`. OpenAI's [terms](https://openai.com/policies/sign-in-with-chatgpt-terms/) apply, among them: one's own account only, no sharing or reselling.

### Settings

`settings.toml` is created on first start, with a comment for every key; the source is [defaults/settings.toml](defaults/settings.toml). The keys most likely to be changed:

| Key | Meaning |
|---|---|
| `[model] provider` | `openai`, `deepseek`, or a custom `[provider.<name>]` |
| `[provider.*] model`, `effort`, `tier` | model id, reasoning effort, service tier |
| `[provider.*] live` | `""` turns the always-on session off and push to talk on |
| `[audio] microphone` | part of a device name; empty: the Windows default. `sayhand mic` measures all of them |
| `[session] ask_first` | ask before irreversible steps |
| `[budget] daily_usd`, `total_usd` | stop at an estimated cost; 0: no limit |
| `[log] keep_days`, `max_total_mb` | retention of run logs, by default 14 days and 200 MB |

The prompts and tool descriptions are plain files in `prompts\<provider>\`. `sayhand prompt` prints what is sent. `sayhand restore` moves edited files to `backup-<time>\` and writes the defaults again.

### How early it acts

With Live, the model is asked while you are still speaking. It is told to guess: take steps that can be undone (open a program or page, switch windows, place the cursor, search for what was said so far) before the details are known, and correct them when the next words do not fit. Sending, deleting and paying wait for the whole request and for `ask_confirm`. Speech that is not addressed to the assistant is ignored.

| Setting | Default | Acts earlier | Acts later |
|---|---|---|---|
| `[live] ask_every_ms`: look at new words at least this often | 1000 | 500 | 3000; 0: only by the probability |
| `[live] act_gate`: Live's probability that a step can be done now | 0.3 | 0.1 | 0.6 |
| `[live] pause_ms`: look after this long without a new word | 700 | 400 | 1200 |
| `[live] gate`: Live's probability that you are talking to the assistant | 0.6 | lower also reacts to conversations in the room | 0.8 |
| `prompts\<provider>\system.md`, section `# 听` | guess first | | "wait until the request is complete" |
| `prompts\live\questions.toml`, `watch.md` | | what Live is asked, and when it calls the model by itself | |

Every additional look costs one request with a screenshot. `ask_every_ms = 0` with `act_gate = 0.6` asks only when Live is fairly sure.

Why there is a timer: Live's probability alone is unreliable for long requests. In 55 requests of 25 characters or more from real use, 26 were started before the sentence ended; one of 90 characters never got above 0.10. Over 1234 pieces of speech, answers to those rated 0.3 to 0.6 led to a step no less often than answers to those rated above 0.6. With the defaults above, a first trial had 3 long requests begun from rest: all 3 started 1.7 to 2.6 s after the first word, 5 to 8 s before the last one. That is a small sample. The same 3.5 minutes of steady use cost about 1.5 USD with an OpenAI API key and Live.

`speech_eagerness` of the Live API is not a setting here: it is documented only for how soon Live starts to *speak*, and Live is kept silent.

### Setup by a coding agent

Paste this into an agent that can run commands on the PC:

```text
Set up sayhand (this repository) on my Windows PC.
1. Read README.md and defaults/settings.toml. If there is a release, use its sayhand.exe; otherwise check for Rust (MSVC),
   VS 2022 Build Tools with C++ and CMake, tell me what is missing, and build with `cargo build --release`.
2. Put sayhand.exe into a folder of its own and run `sayhand check` there.
3. Ask me which provider I want: OpenAI with an API key, OpenAI with my ChatGPT plan, or DeepSeek. Edit settings.toml accordingly.
   Do not ask me to paste a key into the chat. Tell me which environment variable or .env line to fill in myself.
4. Run `sayhand mic` if the default microphone is not the right one, and set [audio] microphone.
5. Start with `sayhand run` (dry run). Use --execute only when I say so.
To change behaviour later, edit settings.toml and prompts/<provider>/ and restart; `sayhand restore` undoes everything.
```

## Architecture

```mermaid
flowchart LR
  mic[Microphone] --> listener[listener / live_rtc<br>gpt-live-1.2, WebRTC]
  mic --> ptt[push_to_talk<br>transcriber]
  kb[Terminal input] --> agent
  screen[DXGI duplication] --> frames[(FrameStore)]
  frames --> listener
  listener -->|transcript, decisions| agent
  ptt -->|text| agent
  frames --> agent[agent<br>single-threaded state]
  agent -->|screenshot, news| vision[vision / conversation]
  vision <-->|streamed tool calls| api[(OpenAI / DeepSeek)]
  vision -->|actions| agent
  agent --> executor --> input[SendInput]
  agent --> annotate[annotate / Direct2D]
  frames --> executor
  hook[input_hook] -->|user input| executor
  hook --> agent
```

All state lives in one event loop ([agent.rs](src/agent.rs)). Capture, executor, drawing, input hooks and network each run on their own thread or task and talk to it through channels.

| Module | Responsibility |
|---|---|
| [agent.rs](src/agent.rs), [push_to_talk.rs](src/push_to_talk.rs) | when to ask, what to put into a request, which answers still apply, confirmations, stopping |
| [vision.rs](src/vision.rs), [conversation.rs](src/conversation.rs), [crops.rs](src/crops.rs) | requests, streaming parser, WebSocket continuation, enlarged crops |
| [action.rs](src/action.rs), [prompts.rs](src/prompts.rs) | tool schemas, incremental JSON reading, prompt files |
| [listener.rs](src/listener.rs), [live_rtc.rs](src/live_rtc.rs), [transcriber.rs](src/transcriber.rs), [audio.rs](src/audio.rs) | Live session, screen as H.264 and audio as Opus over WebRTC, transcription, microphone |
| [capture.rs](src/capture.rs), [frame.rs](src/frame.rs), [displays.rs](src/displays.rs) | screen capture, "has it changed / settled", coordinates, multiple displays |
| [executor.rs](src/executor.rs), [input.rs](src/input.rs), [pointer_lease.rs](src/pointer_lease.rs), [overlay.rs](src/overlay.rs) | pointer path, last-moment checks, `SendInput`, borrowing the system pointer, pointer overlay |
| [annotate.rs](src/annotate.rs), [annotate_window.rs](src/annotate_window.rs), [track.rs](src/track.rs) | annotations and keeping them on moving content |
| [auth.rs](src/auth.rs), [key.rs](src/key.rs), [chatgpt.rs](src/chatgpt.rs), [wincrypt.rs](src/wincrypt.rs) | API keys, ChatGPT sign-in (OAuth with PKCE), DPAPI |
| [ledger.rs](src/ledger.rs), [log.rs](src/log.rs) | cost tracking and limits, logs and their retention |

### Life of a request

1. **Speech.** Live streams a transcript and answers, for each new piece of it, "is this addressed to the assistant" and "can a step be done now" as probabilities. A request with a screenshot starts when the second one reaches `act_gate`, and in any case every `ask_every_ms` while new words come in, so that the first step can be taken before the sentence ends; see [How early it acts](#how-early-it-acts). With push to talk the whole utterance is transcribed when the key is released.
2. **Two requests in parallel** (`quick = true`). A text-only one may only open a program, erase annotations or wait; the other one carries the screenshot. Whichever has a valid first action wins.
3. **Screenshot.** The newest frame of the display in use, scaled and encoded as JPEG in about 10 ms. For OpenAI it has as many pixels as a 1067x600 picture; the model can ask for one with as many as 1920x1080. For DeepSeek it has the largest size the service does not scale down (1722x966 for 16:9).
4. **Streaming.** The tool call is parsed while it arrives. A step runs as soon as its JSON object is complete, while the model is still writing the next ones.
5. **Checks before each input event.** The step is refused, and the model gets a new screenshot with the reason, if another window came to the front, the display changed, the area around the target looks different from the screenshot, the target is covered by an annotation, or the user is holding a key.
6. **Settling.** After an action the program waits for the screen to change and then to be quiet for `quiet_ms`, at most `max_settle_ms`, and asks again.
7. **End.** The model calls `done`, `reply` or `wait`. The program does not decide by itself that a task is finished.

### Action format

Input goes through one function, `act`, that takes a list of steps:

```json
{"name": "act", "arguments": {"steps": [
  {"do": "click", "x": 312, "y": 88},
  {"do": "type_text", "text": "weather tomorrow"},
  {"do": "hotkey", "keys": "enter"},
  {"do": "wait"}
]}}
```

One function with a list instead of one function per step, because the model otherwise returns a single step per answer. On a simulated keypad, nine clicks took 2.6 s in one answer and 10.9 s one by one. Steps are `click`, `double_click`, `right_click`, `move`, `drag`, `hold`, `release`, `scroll`, `type_text`, `hotkey`, `open_app`, `pause`, `wait`, `task`, `take_note`.

Other functions: `draw`, `label`, `edit_text`, `move_mark`, `restyle`, `erase` (annotations), `look_closer`, `look_back`, `switch_display` (screenshots), `ask_confirm`, `reply`, `wait`, `done`.

Coordinates are pixels of the screenshot in the request. They are mapped to physical pixels of the display and then to the virtual desktop. Displays may have different resolutions, scalings, orientations and negative origins, and may be plugged in or removed while the program runs.

### Providers

| | OpenAI, API key | OpenAI, ChatGPT plan | DeepSeek |
|---|---|---|---|
| Transport | Responses API over one WebSocket, HTTP as fallback | the same | Responses-style API over HTTP |
| Context | `previous_response_id` within the connection, `store: false` | the same | the whole conversation is sent with every request |
| Long conversations | restarted from a summary of the state at `keep_tokens` | the same | the same, with a smaller limit |
| Small text | the model asks for a larger screenshot | the same | the model asks for an enlarged crop |
| Request form | plain tools, `service_tier: fast` | tools in a namespace, `service_tier: priority`, some fields left out | plain tools |

A custom provider names its protocol with `api = "openai"` or `"deepseek"` and gets its own copy of the prompts.

## Latency and cost

Measured in December 2026 on a Windows 11 PC with a 2560×1440 display and a home connection:

| Metric | Measured Result |
|---|---|
| **DeepSeek (this fork, 720p + 94% cache)** | **1.91s median, 3.07s P90, 3.91s P95**; 14-min continuous run (60 utterances / 207 steps), **0 errors, \$0.137 total** |
| DeepSeek prompt cache hit rate | **92.9% median**, **97.8% max** |
| Request to first action, `gpt-6.1-terra`, `fast` | 0.75–0.85 s |
| Text-only request to open a program | about 0.5 s |
| Same screenshot request on a ChatGPT plan vs API key | 0.36 s slower in the median (12 pairs) |
| Request with a screenshot, OpenAI | about \$0.006 on average; text-only about \$0.0013 |
| Live | \$0.05 per minute, \$0.07 with the screen |

Trade-offs behind the defaults:

- `effort = "none"` for OpenAI: most steps are perception, not reasoning, and reasoning delays the first action. When Live finds that a task needs planning, the first request uses `think` instead.
- `tier = "fast"` costs twice as much and saves about a second per request.
- 600 lines instead of 1080 saves upload time and tokens; the model asks for a larger picture when it needs one.
- DeepSeek costs about 1/20. In our simulated scenes it passed 53 of 60 short tasks (`gpt-6.1-terra`: 80 of 80) and 7 of 34 long ones (32 of 36). It suits short, simple requests.

## Safety

- Without `--execute` no input event is sent.
- `Esc Esc`, the stop button at the top of the screen and `Ctrl+C` stop at once and release every key held down. Clicks, wheel and keys of the user pause the task; plain mouse movement does not.
- With `ask_first = true` the prompt tells the model to call `ask_confirm` before sending, deleting or paying. This is an instruction to the model, not a technical barrier.
- Text on the screen is declared to the model as content, not instructions. Prompt injection remains possible. Do not leave the program unattended on untrusted pages.
- The program cannot operate windows that run as administrator, unless it does so itself, nor the UAC and lock screens.

## Privacy

There is no server of this project and no telemetry. Data goes from your PC to the provider you select, under your account and its terms:

- With Live: microphone audio, and with `watch = true` the screen, to OpenAI for as long as the session is open.
- With push to talk: the recording made while the key is held, to the transcription service.
- For each step: a screenshot of one display and the text of the conversation. Requests to OpenAI are made with `store: false`; the provider's own retention rules still apply.

Earlier screens are kept in memory only. Logs are local and hold the length instead of the content of speech and typed text, unless `[log] text = true`. Screenshots are not written to disk.

## Known limits

- The UI language, default prompts and local stop/confirm phrases are Chinese. A confirmation in another language goes through the hotkey.
- One display is visible to the model at a time; it can switch.
- A screenshot has at most as many pixels as 1920x1080. On a 4K display at 100% scaling small text is hard to read for OpenAI models; DeepSeek gets enlarged crops.
- Protected content (DRM video, some password managers) is black in screen captures.
- Before Windows 10 2004 the pointer overlay would show up in the screenshots.
- Remote desktop sessions, virtual machines and laptops that force the program onto a GPU that does not drive the display may refuse desktop duplication.
- Upright displays and changes of the display setup are covered by offline tests, not by tests on real hardware.
- No x86 or ARM64 build. ARM64 PCs would run the x64 build under emulation; untested.
- Costs are estimated from published prices, not read from the provider.

## Development

```powershell
$env:RUST_TEST_THREADS = 4; cargo test
```

The tests are offline: local stand-ins play the APIs, and [sim.rs](src/sim.rs) replaces the desktop with still pictures and rules such as "a click in this box shows that picture". A few tests measure time and are meant for the debug profile, not `--release`.

The same simulated desktop works for manual runs against a real model, which cost money:

```powershell
.\target\release\sayhand.exe run --provider deepseek --sim testdata\sim\sim.json --say "打开计算器" --once 60
```

The pictures in `testdata/sim` are drawn by the scripts in [tools](tools) (Python with Playwright). `python tools/third_party.py THIRD-PARTY-LICENSES.txt` collects the licence texts of all dependencies; ship that file with every binary release. Rust embeds the paths of the dependencies, and with them your Windows user name: build a release with `CARGO_HOME` set to a folder outside your user profile.

## License

[MIT](LICENSE). Not affiliated with or endorsed by OpenAI or DeepSeek. Product names belong to their owners.
