# Sayhand Desktop

Windows x64。保留原项目 Rust 编译环境，安装 Node.js。仓库根目录执行 cargo build --release --locked，然后进入 desktop 创建 bin 并把 target/release/sayhand.exe 复制到 bin。运行 npm ci，再通过 npm install --no-save --package-lock=false electron@43.8.4 安装运行时，将 node_modules/electron/dist 复制成 runtime。使用 npm start 启动。Rust 更新后需重新编译复制。

配置使用独立的 bin/settings.toml。齿轮内填写火山引擎豆包语音新版 API Key，开通流式语音识别 2.0 小时版。DeepSeek Flash 可沿用 DEEPSEEK_API_KEY。豆包也可通过 DOUBAO_API_KEY 提供。界面保存的密钥优先，由 Electron safeStorage 加密，保存在 %APPDATA%/SayhandDesktop/profile.json。切换模型页支持原项目 ChatGPT 浏览器登录、模型列表、退出登录。选择支持图片与工具的模型。不要将密钥写入仓库。

点开始即真实执行。等待正在监听，直接说话。音频持续上传，不包含本地 VAD 或说话人识别。每个最终分句都可能变成桌面指令，建议在安静环境使用，离开前点结束。截图及指令发往所选模型，豆包计费不在 Rust 费用统计内。模型请求确认时按 Ctrl+Alt+Shift+Enter，连按 Esc 两次取消任务。断线后手动重新开始。

- AudioWorklet 采样，16 kHz 单声道 PCM16，每包 100 ms。
- 主进程通过 wss://openspeech.bytedance.com/api/v3/sauc/bigmodel_async 和 volc.seedasr.sauc.duration 接入豆包，按 definite 和 end_time 提交最终分句。
- stdin 用 JSON 字符串传递最终指令，单独的 `{"prepare":true}` 只预编码当前画面，EOF 触发 Agent 正常退出，保留 CLI 逻辑和全局急停。
- node test.js 做离线协议测试。node bridge-test.js 用独立配置和本机无服务端口测试 Rust 管道。runtime/electron.exe smoke.js 检查窗口和合成音频。

## GPT 推理强度

模型配置中可选智能调节或固定 none、low、medium、high。默认自动，范围 none 到 high，开启简单指令优先速度和失败升级。保存后下一次启动会话生效。规则仅用于桌面 GPT，不修改 DeepSeek、CLI 和授权信息。

自动模式依据最近一句的关键词、长度和任务反馈选择档位。首次复杂指令优先 medium，纠错、两次失败或三次相同操作且画面无变化可升到 high，正常推进后回到 low。简单指令和快速启动分支可用 none。悬浮栏显示最近一次带截图请求的目标档位。bin/logs 内 ask 事件的 effort 和 route 记录请求档位与原因，不代表服务端实际使用的推理量。各模型支持的档位可能不同。

## 响应速度

使用 Release 构建。桌面端在语音识别返回中间结果时最多每 600 ms 预编码一帧。只有屏幕位置、像素、尺寸和质量都相同才复用整图。查看日志 answered.usage 下的 encoded_ms 和 cache_hit 可区分本地编码和复用。临时识别文本不会交给执行器，打开应用仍由模型判断。

OpenAI 长连接支持无认证 HTTP CONNECT 代理。查看 line_up、line_down 和 ask.line 判断实际连接情况。默认 hedge_ms 为 2500 时，桌面版会等待长连接 3500 ms 或短连接 4500 ms 再尝试备用请求，备用请求不会继续派生。自定义其他数值仍按原配置执行。
