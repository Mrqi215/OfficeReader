# Office Reader

Office Reader 是一个离线优先的本地小说阅读器，使用 Word 和 Excel 的视觉隐喻承载自己的阅读数据。当前可运行版本支持 TXT、Markdown、HTML、EPUB 导入，以及桌面版 DOCX/XLSX 导入导出；同时提供章节识别、书库、阅读进度、窗口状态恢复和 Word / Excel 两种阅读模式。

## 当前已实现

- TXT、Markdown、HTML、EPUB 分块读取、导入进度、取消导入和失败清理。
- 章节识别、重复书籍检测、SQLite 书库、阅读位置、设置和快捷键。
- SQLite FTS5 章节索引，支持书库搜索与阅读页搜索。
- Word 连续阅读和 Excel 网格阅读，支持长章节虚拟渲染；Excel 工具栏的“目录”按钮可显示或隐藏章节目录。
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

### 检查和发布更新

Windows 单文件便携版从 GitHub Releases 检查并下载更新。检查地址为 `https://github.com/Mrqi215/OfficeReader/releases/latest/download/latest.json`；每个版本发布两个附件：`OfficeReader.exe` 和 `latest.json`。清单记录纯语义版本号和 EXE 的 SHA-256，客户端校验通过后才替换旧程序。更新文件由 GitHub Releases 分发，不依赖本机更新服务或 Cloudflare Tunnel。

目前版本基线为 `0.0.1`。已有同版本客户端不会把 `0.0.1` 识别为更新；下一次可在线升级的版本必须递增，例如 `0.0.2`。

发布新版：

1. 同步修改 `package.json`、`package-lock.json`、`src-tauri/Cargo.toml` 和 `src-tauri/tauri.conf.json` 的版本号。
2. 安装并登录 GitHub CLI：`gh auth login`。
3. 运行 `python3 tools/build_tui.py publish-update`。命令构建 Windows 单文件 EXE、生成校验清单，并创建 `v<版本号>` GitHub Release。
4. 不要重复使用已经发布的版本号；发布脚本会拒绝覆盖已有 Release。

用户在应用的 **软件更新 → 检查更新** 中检查新版本并下载。第一次在线更新还要求当前安装的是支持自动更新的 Windows 单文件便携版，并且应用所在目录可写。
