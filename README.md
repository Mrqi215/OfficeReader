# Office Reader

Office Reader 是一个离线优先的本地小说阅读器，使用 Word 和 Excel 的视觉隐喻承载自己的阅读数据。当前可运行版本支持 TXT、Markdown、HTML、EPUB 导入，以及桌面版 DOCX/XLSX 导入导出；同时提供章节识别、书库、阅读进度、窗口状态恢复和 Word / Excel 两种阅读模式。

**从旧版换到新版 0.0.1**：本次发布重置了版本号。旧版 0.0.1、0.0.2 和 0.0.3 不会收到自动更新提示。请从 [GitHub Releases](https://github.com/Mrqi215/OfficeReader/releases/latest) 下载对应平台的程序，完全退出旧版后替换程序文件，保留原有书库和 `OfficeReaderData` 文件夹。

## 拖拽导入与在线书源

把文档拖到「我的书库」，也可以点击「导入文档」多选。单个文档导入后直接打开，批量导入后留在书库。桌面版支持 TXT、Markdown、HTML、EPUB、DOCX 和 XLSX，浏览器预览支持前三种。

打开「在线书源」和查看「书源状态」无需联网。点击「导入 JSON」，或把文件拖入书库或书源窗口，即可导入 UTF-8 JSON（每个文件最大 16 MB）。支持单个条目、条目数组，或下面这样的混合文件：

    {
      "sources": [
        { "bookSourceName": "七猫", "bookSourceUrl": "https://api-bc.wtzw.com", "bookSourceGroup": "小说" }
      ],
      "books": [
        { "id": "2085985", "title": "朱门春闺", "author": "琼玉" }
      ]
    }

书源按网址合并，书单按七猫书籍 ID 合并。在「导入的书单」中按书名或作者筛选，点「加入书库」获取目录。导入的列表保存在本机，「清空导入」不会移除已加入书库的书。

目前桌面版只适配七猫的搜索、目录和正文。其他书源仅保存名称、网址和分组，不执行 JSON 中的脚本。联网刷新书源列表失败时仍可使用本地列表；搜索、获取目录和读取未缓存的章节需要网络。Office Reader 备份请从「阅读设置」恢复。

## 直连、离线阅读与追更

- 在「在线书源 → 书源状态」点击「检测七猫」，会实际测试搜索、目录和一章正文，显示总耗时。灰点表示尚未检测或未适配，绿点表示检测成功，红点表示失败。未适配的 JSON 网址不会被探测。
- 「自动选择」让七猫直连，刷新书源列表跟随系统代理；「强制直连」对两者均不使用代理；「系统代理」让两者跟随系统。软件更新的代理设置独立。
- 阅读在线书籍时会将正文保存在本地，并预加载后 5 章。书卡上可以选「后续 50 章」「后续 100 章」或「全本」，再点「离线缓存」。后台任务逐章保存，暂停时当前章可能仍会完成。退出或网络中断后，点「继续下载」从缺少的章节继续。更多操作里的「下载 TXT」也会使用本地缓存。
- 书卡「更多操作 → 清除缓存」只清除该书的离线正文，保留目录和进度。移除书籍会一并清除缓存。
- 桌面版默认每 6 小时检查已加入书库的在线书籍，启动时补查到期目录；也可以在书库点「检查新章节」。只追加末尾的新章节，遇到目录截断或顺序变化会保留原目录。打开书籍后清除新增提示。
- 「阅读设置 → 在线阅读」可以切换连接方式，关闭预加载或自动检查。关闭二者后，阅读已缓存章节无需访问书源。

## 带着书库换电脑

1. 先完全退出 Office Reader（若关闭窗口后仍在托盘，请从托盘退出）。在 Windows 单文件 EXE 或 Linux AppImage **旁边**新建一个可写的 `OfficeReaderData` 文件夹，再启动程序。
2. 到「阅读设置 → 书库位置」确认显示「便携模式」。空文件夹会开启独立书库，不会自动移动原有数据。原有本地文档可先在本机模式导出备份，再在空的便携书库中恢复。桌面备份不含在线书单、在线进度或缓存。
3. 完全退出后，把程序和整个 `OfficeReaderData` 一起复制到同系统的另一台电脑。保留其中的 SQLite 文件和 `WebView` 文件夹，后者包含在线书单、阅读进度、缓存和偏好。不要在运行时拔出移动磁盘。
4. 如需切回本机书库，退出后将 `OfficeReaderData` 移到别处或改名。仅更新程序时保留该文件夹。

## 窗口和阅读快捷键

- 启动或从托盘恢复时，窗口会回到前台。如需一直显示在其他窗口上方，在「阅读设置 → 窗口与保存」打开「窗口置顶」。
- 要在点 × 时彻底退出，进入「阅读设置 → 窗口与保存 → 关闭窗口时」，选择「退出应用」。选择「最小化到托盘」则会保留后台进程。
- 在 Word 或 Excel 阅读页，按 `↓` 向下滚动，按 `↑` 向上滚动，长按可连续滚动。在搜索框、笔记或下拉选项中，方向键仍用于当前控件。

## 书库、阅读与摘录

- **接着读**：书库首页显示最近阅读的章节和进度。用 `Ctrl+Alt+Space` 在书库和最近读过的书之间切换。读到末章可点「读完」返回书库。
- **找书和跳章**：按「在读 / 未读 / 已读完」筛选，可叠加收藏、标签和搜索。`Ctrl+F` 在书库搜书，在阅读页搜本书。目录中输入章节序号或名称，按回车跳转。
- **调整阅读外观**：Word 纸张与 Excel 网格共用分组工具栏。可调整字体、字号、加粗、倾斜、下划线和对齐方式，仅影响阅读显示。紧凑阅读隐藏工具栏和目录，按 `Esc` 恢复。
- **摘录与回跳**：选中文字后点「摘录笔记」，按 `Ctrl+Enter` 保存。打开书卡「更多操作 → 标签与笔记」或阅读页「笔记」，点「回到原文」定位并高亮对应段落或单元格。
- 书库记住列表或网格视图、排序及侧栏状态。改善长章节调整字号时的位置保持，修复 640×480 窗口下目录不可见、标签输入被覆盖等问题。

## 旧版修复记录（0.0.2）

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

浏览器预览使用 localStorage 和 IndexedDB；Tauri 桌面版使用 SQLite 保存本地文档，使用 WebView 本地存储保存在线书籍和缓存。书籍正文不会上传网络。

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
