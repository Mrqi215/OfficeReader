# Office Reader

Office Reader 是一个离线优先的本地小说阅读器，使用 Word 和 Excel 的视觉隐喻承载自己的阅读数据。当前可运行版本支持 TXT、Markdown、HTML、EPUB 导入，以及桌面版 DOCX/XLSX 导入导出；同时提供章节识别、书库、阅读进度、窗口状态恢复和 Word / Excel 两种阅读模式。

## 0.0.3 更新

- **接着读**：书库首页显示最近阅读的章节和进度。用 `Ctrl+Alt+Space` 在书库和最近读过的书之间切换。读到末章可点「读完」返回书库。
- **找书和跳章**：按「在读 / 未读 / 已读完」筛选，可叠加收藏、标签和搜索。`Ctrl+F` 在书库搜书，在阅读页搜本书。目录中输入章节序号或名称，按回车跳转。
- **调整阅读外观**：Word 纸张与 Excel 网格共用分组工具栏。可调整字体、字号、加粗、倾斜、下划线和对齐方式，仅影响阅读显示。紧凑阅读隐藏工具栏和目录，按 `Esc` 恢复。
- **摘录与回跳**：选中文字后点「摘录笔记」，按 `Ctrl+Enter` 保存。打开书卡「更多操作 → 标签与笔记」或阅读页「笔记」，点「回到原文」定位并高亮对应段落或单元格。
- 书库记住列表或网格视图、排序及侧栏状态。改善长章节调整字号时的位置保持，修复 640×480 窗口下目录不可见、标签输入被覆盖等问题。

## 0.0.2 更新

- 修复 Windows 更新下载未使用系统代理；软件更新页可选择自动跟随系统代理或手动配置 HTTP / HTTPS / SOCKS5 / SOCKS5H 代理，检查清单和下载附件共用代理。
- 整理书库与设置页，侧栏收起按钮移至顶部品牌栏；改善深色主题、键盘焦点和 640×480 小窗口布局。
- 修复 Word 目录与章节切换，优化长章节虚拟渲染和阅读位置恢复；Excel 随窗口宽度换行，调整字号或窗口大小时保留位置。
- 修复收藏/标签与全文搜索联动、过期搜索结果、空书库恢复、桌面删除和在线章节缓存；笔记保存失败时保留草稿。

## 当前已实现

- TXT、Markdown、HTML、EPUB 分块读取、导入进度、取消导入和失败清理。
- 章节识别、重复书籍检测、SQLite 书库、阅读位置、设置和快捷键。
- SQLite FTS5 章节索引，支持书库搜索与阅读页搜索。
- Word 连续阅读和 Excel 网格阅读，支持长章节虚拟渲染；两种模式顶部的“目录”按钮可显示或隐藏章节目录。
- 打开书籍、切换模式、读取章节、书源搜索、备份恢复和导出等操作提供加载动画。
- Windows 单文件便携版支持检查版本、实时下载进度、文件校验和重启更新。
- 窗口状态恢复、托盘、全局老板键、阅读快捷键和模式切换。
- JSON 备份恢复、标签、收藏、阅读笔记，以及桌面版 DOCX/XLSX 导入导出。
- 构建工具提供 Linux AppImage、deb 和 Windows 单文件便携 EXE。

浏览器预览使用 localStorage 和 IndexedDB；Tauri 桌面版使用应用数据目录中的 SQLite。书籍正文不会上传网络。

## 开发

    npm install
    npm run dev
    npm run build
    npm run check:lines
    npm run tauri dev

浏览器交互回归（需要 Node.js 20+ 和可用的 Chromium）：

    npx playwright install chromium
    npm run test:ui

也可使用已安装的 Chrome，例如 Linux 下运行 `PLAYWRIGHT_CHROMIUM_EXECUTABLE=/usr/bin/google-chrome npm run test:ui`。脚本自行在 1431 端口启动测试服务，使用独立浏览器上下文，并将截图保存在 `.cache-tools/proxy-fix/ui/`。

统一构建工具：

    npm run build:tui
    npm run clean:all

## Rust 工作区

工作区使用 Tauri 2 + Vue 3 作为桌面入口：

- crates/reader-core：SQLite 模型、迁移、文件解析、导入、阅读进度、显示设置和书源服务。
- crates/reader-platform：阅读模式、窗口状态、任务栏图标策略和快捷键接口。
- src-tauri：Tauri 命令、托盘、全局快捷键、窗口生命周期和桌面文件导入导出。

常用检查：

    cargo fmt --all -- --check
    cargo check --workspace
    cargo test --workspace

## 打包

桌面打包命令调用 Tauri CLI：

    python3 tools/build_tui.py package
    python3 tools/build_tui.py package-deb
    python3 tools/build_tui.py package-exe

Linux 和 Windows 的打包目标配置在 src-tauri/tauri.conf.json；浏览器预览通过 npm run dev 启动。


### Windows 单文件便携版

运行 `python3 tools/build_tui.py package-exe`，或在 `tools` 目录运行 `./build_tui.py`，选择“打包 Windows EXE”。Linux 交叉编译需要 `x86_64-pc-windows-gnu` Rust 目标和 MinGW 工具链。

Linux 构建结果：`target/x86_64-pc-windows-gnu/release/OfficeReader.exe`；Windows 构建结果：`target/release/OfficeReader.exe`。

只需复制这一个 EXE，双击运行，无需安装，不会显示控制台黑框。WebView2Loader.dll 已嵌入 EXE，运行时临时解包，退出后清理。目标 Windows 仍需具备 Microsoft Edge WebView2 Runtime。

拖住页面顶部标题栏的文字或空白区域可移动窗口，双击可最大化或还原。拖住窗口四边或四角可调整大小；最大化时需先点击右上角“还原窗口”。书库、Word 和 Excel 阅读页都使用页面内的窗口控件。

书库会根据窗口的可用宽度自动调整书卡列数、工具栏排列和侧栏显示；窄窗口中仍可使用搜索、筛选和更多操作。桌面窗口最小尺寸为 640×480。

### 检查和发布更新

Windows 单文件便携版从 GitHub Releases 检查并下载更新。检查地址为 `https://github.com/Mrqi215/OfficeReader/releases/latest/download/latest.json`；在线更新需要两个附件：`OfficeReader.exe` 和 `latest.json`；完整 Release 另提供 Linux AppImage。清单记录纯语义版本号和 EXE 的 SHA-256，客户端校验通过后才替换旧程序。更新文件由 GitHub Releases 分发，不依赖本机更新服务或 Cloudflare Tunnel。

Windows 便携版可在「软件更新」中检查并安装新版本，也可以手动下载 `OfficeReader.exe` 替换旧程序。Linux 用户下载对应版本的 AppImage，赋予执行权限后运行。

发布新版：

1. 同步修改 `package.json`、`package-lock.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json` 和根目录 `Cargo.lock` 中应用条目的版本号。
2. 安装并登录 GitHub CLI：`gh auth login`。
3. 运行 `python3 tools/build_tui.py publish-update`。命令构建 Windows 单文件 EXE、生成校验清单，并创建 `v<版本号>` GitHub Release。
4. 不要重复使用已经发布的版本号；发布脚本会拒绝覆盖已有 Release。

如需同时发布两个平台，先构建 Windows，并将 EXE 复制到 `release/`，再构建 Linux。打包前置步骤会清理整个 `target/`，切勿把尚未保存的另一个平台产物留在其中。将 AppImage 与上述两个在线更新附件一并上传到对应版本 Release。

默认使用系统代理（Windows 手动代理设置，或 `HTTP_PROXY` / `HTTPS_PROXY` / `ALL_PROXY` 环境变量；保留 `NO_PROXY` 规则）。仅浏览器扩展或 PAC 代理不会自动传给桌面下载器：可在 **软件更新 → 更新代理 → 手动配置** 填写代理软件实际监听的地址，例如 `http://127.0.0.1:7890` 或 `socks5h://127.0.0.1:1080`，端口以代理软件为准。切回“自动”恢复系统代理，并保留手动地址供下次使用；手动地址会覆盖自动代理，连接失败时会报错，不会静默改为直连。地址不接受账号、密码、路径或查询参数。

用户在应用的 **软件更新 → 检查更新** 中检查新版本并下载。第一次在线更新还要求当前安装的是支持自动更新的 Windows 单文件便携版，并且应用所在目录可写。
