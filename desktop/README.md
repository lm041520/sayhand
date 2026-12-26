# Sayhand Desktop

Windows x64。保留原项目 Rust 编译环境，安装 Node.js。仓库根目录执行 cargo build --locked，然后进入 desktop 创建 bin 并把 target/debug/sayhand.exe 复制到 bin。运行 npm ci，再通过 npm install --no-save --package-lock=false electron@43.8.4 安装运行时，将 node_modules/electron/dist 复制成 runtime。使用 npm start 启动。Rust 更新后需重新编译复制。

配置使用独立的 bin/settings.toml。齿轮内填写火山引擎豆包语音新版 API Key，开通流式语音识别 2.0 小时版。DeepSeek Flash 可沿用 DEEPSEEK_API_KEY。豆包也可通过 DOUBAO_API_KEY 提供。界面保存的密钥优先，由 Electron safeStorage 加密，保存在 %APPDATA%/SayhandDesktop/profile.json。切换模型页支持原项目 ChatGPT 浏览器登录、模型列表、退出登录。选择支持图片与工具的模型。不要将密钥写入仓库。

点开始即真实执行。等待正在监听，直接说话。音频持续上传，不包含本地 VAD 或说话人识别。每个最终分句都可能变成桌面指令，建议在安静环境使用，离开前点结束。截图及指令发往所选模型，豆包计费不在 Rust 费用统计内。模型请求确认时按 Ctrl+Alt+Shift+Enter，连按 Esc 两次取消任务。断线后手动重新开始。

- AudioWorklet 采样，16 kHz 单声道 PCM16，每包 100 ms。
- 主进程通过 wss://openspeech.bytedance.com/api/v3/sauc/bigmodel_async 和 volc.seedasr.sauc.duration 接入豆包，按 definite 和 end_time 提交最终分句。
- stdin 传递 JSON 字符串，EOF 触发 Agent 正常退出，保留 CLI 逻辑和全局急停。
- node test.js 做离线协议测试。node bridge-test.js 用独立配置和本机无服务端口测试 Rust 管道。runtime/electron.exe smoke.js 检查窗口和合成音频。
