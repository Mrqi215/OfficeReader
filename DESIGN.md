# Office Reader 设计文档

> 版本：0.2
>
> 日期：2026-12-25
>
> 状态：Tauri + Vue 现有版本基线

## 1. 产品定位

Office Reader 是一个运行在 Windows 和 Linux 上的本地小说阅读器。它使用类似 Word 和 Excel 的视觉外观，让用户能够在熟悉的办公页面中阅读小说、管理书库、恢复阅读进度，并通过全局快捷键快速显示、隐藏和切换阅读模式。

当前版本使用 Tauri 2 + Vue 3，已经形成 TXT 导入、书库、章节阅读、阅读进度、托盘和在线书源的可运行闭环。桌面入口继续使用 Tauri，SQLite 数据、TXT 解析、书源、进度和平台能力由 Rust 核心层提供。

应用不依赖本机安装 Microsoft Office。Word 和 Excel 是阅读外观与交互隐喻，小说正文、章节、进度和设置都由应用自己的数据层管理。桌面版已增加 DOCX、XLSX 的正文导入和按章节导出，运行时阅读器仍然使用应用自己的渲染组件。

## 2. 设计目标

### 2.1 目标

- Windows 和 Linux 都能安装、启动和正常阅读。
- 支持 TXT，后续扩展 EPUB、Markdown、HTML。
- 自动识别章节并建立书库。
- 支持 Word 阅读模式和 Excel 阅读模式。
- 模式切换时同步更新页面主题、窗口标题、窗口图标、任务栏图标和托盘图标。
- 退出应用后再次打开能够恢复到接近上次位置。
- 支持全局老板键快速显示或隐藏窗口。
- 长章节滚动流畅，导入大文件时界面不冻结。
- 单个页面文件不超过 1000 行，推荐控制在 500 行以内。
- 默认完全离线运行，用户的书籍和进度保存在本机。

### 2.2 非目标

- 第一版不直接控制外部 Microsoft Word 或 Excel 窗口。
- 第一版不实现账号系统和云同步；在线书源只保留已有适配，不执行任意书源脚本。
- 第一版不实现复杂的 PDF 排版还原。
- 第一版不要求兼容所有 DOCX、XLSX 的版式。
- 第一版不把每一句正文拆成大量 Excel 单元格。

## 3. 用户场景

### 3.1 快速阅读

用户导入 TXT 小说后，在书库中点击书籍，应用恢复上次章节和阅读位置。用户可以使用 Word 模式连续阅读，也可以使用 Excel 模式保持工作表外观。

### 3.2 快速隐藏

用户按下全局快捷键，阅读窗口隐藏到后台；再次按下快捷键恢复窗口。窗口隐藏前保存阅读位置，恢复时保留窗口大小、位置、置顶状态和当前模式。

### 3.3 模式切换

用户按下模式快捷键或点击工具栏按钮，应用在 Word 和 Excel 外观之间切换。切换过程需要同步更新：

1. 阅读区域布局。
2. 颜色、间距和网格样式。
3. 窗口标题。
4. 窗口标题栏图标。
5. 任务栏或窗口列表图标。
6. 系统托盘图标。
7. 设置页中的当前模式。

## 4. 总体架构

本节前半部分描述当前可运行版本，后半部分描述目标架构。迁移期间两套实现可以短期并存，但领域数据模型只能有一个来源。

~~~mermaid
flowchart LR
    User[用户] --> Shell[Tauri 桌面壳]
    Shell --> Vue[Vue 3 前端]
    Shell --> Rust[Rust 应用服务]
    Vue --> Commands[Tauri Commands / Events]
    Commands --> Domain[领域服务]
    Domain --> SQLite[(SQLite)]
    Domain --> Files[本地文件系统]
    Domain --> Parser[文件解析器]
    Domain --> Mode[模式管理器]
    Mode --> Window[窗口管理]
    Mode --> Tray[托盘图标]
    Mode --> Shortcut[全局快捷键]
~~~

### 4.1 技术栈

| 层 | 选择 | 责任 |
|---|---|---|
| 桌面容器（当前） | Tauri 2 | 窗口、托盘、系统集成、打包 |
| 前端（当前） | Vue 3 + TypeScript | 页面、交互、阅读视图和主题 |
| 构建工具 | Vite | 前端开发与构建 |
| 后端 | Rust | 文件、数据库、解析、快捷键和窗口控制 |
| 数据库 | SQLite | 书籍、章节、进度和设置 |
| 状态管理 | Pinia 或轻量 Store | 前端会话状态 |
| 全局快捷键 | Tauri global-shortcut 插件 | 全局键盘注册和事件通知 |

### 4.2 职责边界

#### Vue 负责

- 页面布局和可视化。
- Word、Excel 两种阅读器外观。
- 书库列表、章节目录和设置页。
- 滚动状态、视图状态和局部交互。
- 接收 Rust 事件并更新界面。

#### Rust 负责

- 读取和解析本地文件。
- 章节拆分和导入任务。
- SQLite 读写和迁移。
- 进度保存和恢复。
- 全局快捷键注册、冲突检测和事件发送。
- 窗口显示、隐藏、置顶、位置恢复和图标切换。
- 系统托盘和安装包相关能力。

前端不直接读取任意本地文件，也不在多个页面里重复注册快捷键。所有系统级行为集中到 Rust 服务中。

### 4.3 当前桌面入口

Tauri 负责窗口、托盘、系统文件选择器、全局快捷键和安装包；Vue 负责书库、阅读器、设置页和交互状态。reader-core 与 reader-platform 提供共享的数据库、解析、进度和平台能力。

## 5. 页面与模块结构

~~~text
src/
├── app/
│   ├── App.vue
│   ├── router.ts
│   └── layout/
├── components/
│   ├── AppToolbar.vue
│   ├── BookList.vue
│   ├── ChapterList.vue
│   ├── ProgressBar.vue
│   └── ShortcutInput.vue
├── modules/
│   ├── library/
│   │   ├── LibraryPage.vue
│   │   ├── LibraryToolbar.vue
│   │   ├── BookGrid.vue
│   │   ├── BookList.vue
│   │   ├── BookCard.vue
│   │   └── useLibrary.ts
│   ├── reader/
│   │   ├── ReaderPage.vue
│   │   ├── ReaderToolbar.vue
│   │   ├── ReaderSidebar.vue
│   │   ├── ReaderContent.vue
│   │   ├── ReaderStatusBar.vue
│   │   ├── WordReader.vue
│   │   ├── ExcelReader.vue
│   │   ├── ChapterList.vue
│   │   ├── ProgressIndicator.vue
│   │   ├── useReaderController.ts
│   │   ├── useReaderProgress.ts
│   │   └── reader.types.ts
│   ├── importer/
│   │   ├── ImportDialog.vue
│   │   ├── ImportProgress.vue
│   │   └── useImporter.ts
│   ├── settings/
│   │   ├── SettingsPage.vue
│   │   ├── AppearanceSettings.vue
│   │   ├── ShortcutSettings.vue
│   │   └── StorageSettings.vue
│   └── shell/
│       ├── WindowShell.vue
│       ├── TrayState.ts
│       └── ModeState.ts
├── stores/
│   ├── bookStore.ts
│   ├── readerStore.ts
│   ├── settingsStore.ts
│   └── modeStore.ts
├── styles/
│   ├── tokens.css
│   ├── base.css
│   ├── word-theme.css
│   └── excel-theme.css
└── tauri/
    ├── commands.ts
    ├── events.ts
    └── models.ts
~~~

### 5.1 页面行数约束

这是工程规则，不靠人工记忆。

| 文件 | 规则 |
|---|---|
| 页面 .vue | 不超过 1000 行，推荐不超过 500 行 |
| 通用组件 .vue | 推荐不超过 350 行 |
| TypeScript 业务文件 | 推荐不超过 700 行 |
| 单个 Rust 模块 | 推荐不超过 700 行 |
| 超过 900 行 | CI 警告 |
| 超过 1000 行 | CI 失败 |

拆分规则：

- 页面只组合组件和绑定页面级状态。
- 文件导入、快捷键、进度保存和滚动计算放入 composable 或 Rust 服务。
- Word 和 Excel 阅读器分别实现，不用一个文件堆叠大量条件分支。
- 可复用的工具栏、章节列表和进度组件放在模块内部，确认复用后再提升到全局 components。

## 6. 阅读模式设计

### 6.1 Word 模式

Word 模式用于连续阅读。

- 中央显示纸张区域。
- 支持页边距、最大阅读宽度、段落间距和行距。
- 标题、正文和章节信息使用文档层级。
- 侧栏可显示书库、章节和阅读进度。
- 支持隐藏工具栏进入紧凑阅读。

### 6.2 Excel 模式

Excel 模式用于保持工作表视觉隐喻。

- 顶部显示列标。
- 左侧显示行号。
- 背景显示网格线。
- 当前阅读行或当前段落可以高亮。
- 章节可以显示成工作表页签。
- 正文放在专用阅读区域，不把每个句子拆成独立单元格。

Excel 模式的网格只是视觉层。正文仍由段落阅读组件负责渲染，以避免大量单元格造成性能和选中行为问题。

### 6.3 模式状态

模式和颜色主题分离：

~~~text
readerMode: Word | Excel
colorTheme: Light | Dark | System
fontScale: Small | Medium | Large
compactMode: Boolean
alwaysOnTop: Boolean
~~~

因此可以组合出 Word + 深色、Excel + 深色、Word + 紧凑等状态，不把颜色主题和页面模式绑定。

## 7. 模式切换与图标同步

### 7.1 统一模式管理器

模式切换由 Rust 的 ModeManager 作为唯一入口。Vue 按钮、全局快捷键和托盘菜单都调用同一个命令：

~~~text
set_reader_mode(mode)
~~~

切换流程：

~~~text
请求切换模式
  ↓
校验目标模式
  ↓
保存当前阅读位置和当前模式
  ↓
更新窗口标题
  ↓
更新窗口图标
  ↓
更新任务栏图标策略
  ↓
更新托盘图标
  ↓
发送 mode-changed 事件
  ↓
Vue 更新主题和阅读组件
~~~

### 7.2 图标资源

~~~text
src-tauri/icons/modes/
├── word.svg
├── word.ico
├── word.png
├── excel.svg
├── excel.ico
└── excel.png
~~~

发布包中需要包含 16、20、24、32、48、64、128 和 256 像素的栅格资源。SVG 作为设计源文件，ICO 用于 Windows，PNG 用于 Linux 和运行时加载。

图标需要保持明显但克制的差异：Word 使用文档页形状，Excel 使用网格页形状；两者都保留应用自己的主色，避免直接复制 Office 商标。

### 7.3 任务栏图标策略

任务栏或窗口列表图标在不同桌面环境的刷新能力不完全一致，因此设计为分层策略：

1. 首选运行时修改窗口图标。
2. Windows 使用窗口级图标更新，并保留应用窗口的稳定身份。
3. Linux X11 环境使用窗口图标更新。
4. Linux Wayland 或不刷新运行时图标的桌面环境使用“重建窗口”策略：先保存窗口状态，隐藏旧窗口，按目标模式创建新窗口并恢复位置、大小、置顶状态和阅读状态。
5. 重建窗口必须使用同一个 Rust 进程和同一个数据库连接，不能让用户看到两个应用实例。

重建窗口只在运行时图标没有反映到任务栏时使用。切换过程需要避免闪烁，目标是用户感知不到窗口重启。

~~~text
TaskbarIconStrategy
├── RuntimeWindowIcon
└── RecreateWindowPreservingState
~~~

启动时先读取上次的 readerMode，再创建窗口和图标，避免窗口短暂显示默认图标。

### 7.4 托盘图标

托盘图标每次模式切换都直接更新。托盘菜单的第一项显示当前模式：

~~~text
当前模式：Word
切换到 Excel 模式
显示窗口
打开书库
退出
~~~

## 8. 快捷键设计

### 8.1 默认快捷键

| 快捷键 | 动作 |
|---|---|
| Ctrl + Alt + Shift + Z | 显示或隐藏窗口（老板键） |
| Esc | 退出紧凑模式 |

快捷键只在用户启用时注册。注册失败要返回具体原因，例如系统占用、格式无效或权限不足。

### 8.2 ShortcutManager

~~~text
ShortcutManager
├── register(action, shortcut)
├── unregister(action)
├── update(action, shortcut)
├── detect_conflict(shortcut)
├── restore_defaults()
└── dispatch(action)
~~~

Rust 负责注册和注销，Vue 只负责设置界面。快捷键事件统一转换为应用动作，再由动作路由调用阅读器、窗口或模式服务。

## 9. 书库和数据模型

### 9.1 books

~~~text
id
title
author
source_type
source_path
cover_path
total_chars
current_percent
created_at
updated_at
last_opened_at
~~~

### 9.2 chapters

~~~text
id
book_id
chapter_index
title
content
start_offset
end_offset
~~~

### 9.3 reading_positions

~~~text
book_id
chapter_id
paragraph_index
char_offset
percent
last_read_text
updated_at
~~~

保存字符位置、段落索引和附近文本片段，而不是只保存页码。这样用户改变字体、窗口大小或阅读模式后，仍然可以恢复到相近位置。

### 9.4 tags 和 book_tags

用于书库分类、筛选和后续收藏功能。

### 9.5 settings

保存窗口、模式、主题、字体、阅读宽度、自动保存和导入选项。

### 9.6 shortcuts

~~~text
action
shortcut
enabled
updated_at
~~~

## 10. 阅读进度

### 10.1 保存时机

- 滚动停止 500 毫秒后保存。
- 切换章节时立即保存。
- 切换模式时立即保存。
- 窗口隐藏前立即保存。
- 应用退出前立即保存。
- 可选每 10 秒执行一次轻量保存。

滚动事件使用防抖，不能每一帧写数据库。

### 10.2 恢复顺序

1. 按书籍 ID 找到最近阅读记录。
2. 按章节 ID 恢复章节。
3. 按段落索引和字符位置恢复滚动位置。
4. 如果章节结构发生变化，使用 last_read_text 在当前章节中寻找附近位置。
5. 恢复失败时打开当前章节开头，并给出轻量提示。

## 11. 文件导入

### 11.1 第一版格式

- TXT。

### 11.2 后续格式

- EPUB。
- Markdown。
- HTML。
- DOCX。
- XLSX。

### 11.3 导入流程

~~~text
选择文件
  ↓
Rust 读取文件
  ↓
识别格式和编码
  ↓
提取正文
  ↓
识别章节
  ↓
检查重复书籍
  ↓
写入临时导入表
  ↓
事务提交为正式书籍
  ↓
通知 Vue 刷新书库
~~~

导入使用临时数据和事务，取消或失败时不留下半本书。

### 11.4 章节识别

默认支持：

- 第十二章。
- 第12章。
- Chapter 12。
- 12.。
- 卷一、卷二。

后续提供自定义正则表达式。导入后允许用户修改书名、作者、章节标题、章节顺序和封面。

### 11.5 重复导入

检测文件路径、文件名、书名、作者和章节数量。如果发现可能重复，提供：

- 更新原书。
- 作为新书导入。
- 取消。

## 12. 长章节和性能

### 12.1 虚拟滚动

长章节不能一次性渲染为完整 DOM。章节按段落或固定字符块切分，视口附近保留少量缓冲区，离开视口的内容释放或复用。

### 12.2 异步任务

文件解析、章节拆分、全文索引和备份在 Rust 异步任务中运行。前端收到进度事件：

~~~text
import-started
import-progress
import-cancelled
import-finished
import-failed
~~~

### 12.3 取消导入

取消导入时设置取消令牌，解析器在文件块和章节边界检查令牌。任务停止后清理临时数据，不影响已有书籍。

## 13. 窗口、托盘和生命周期

### 13.1 窗口状态

保存：

- 位置。
- 宽度和高度。
- 最大化状态。
- 置顶状态。
- 当前模式。
- 紧凑模式。

首次启动时使用适合阅读的默认尺寸，后续启动恢复上次状态。

### 13.2 关闭行为

默认点击关闭按钮时隐藏到托盘，托盘菜单提供真正退出。设置页允许用户选择“关闭窗口即退出”。

### 13.3 退出顺序

~~~text
停止导入任务
  ↓
保存当前阅读进度
  ↓
保存窗口状态
  ↓
注销全局快捷键
  ↓
关闭数据库连接
  ↓
退出进程
~~~

## 14. Tauri 命令和事件

### 14.1 命令

~~~text
list_books
get_book
import_book
cancel_import
delete_book
rename_book
get_chapters
get_chapter_content
save_progress
get_progress
set_reader_mode
get_reader_mode
update_settings
register_shortcuts
update_shortcut
toggle_window
set_window_state
create_backup
restore_backup
~~~

### 14.2 事件

~~~text
global-shortcut-triggered
book-import-started
book-import-progress
book-import-finished
book-import-failed
progress-saved
mode-changed
window-state-changed
~~~

前后端使用统一 DTO，字段命名和可空规则固定，避免 Vue 和 Rust 各自定义不一致的数据结构。

## 15. 安全和数据保护

- 文件路径只在 Rust 边界校验。
- 前端只调用白名单命令。
- 不执行导入文件中的脚本。
- HTML 导入时清理脚本、内联事件和危险 URL。
- 数据库写入使用参数化查询。
- 备份文件由用户主动选择位置。
- 默认不上传书籍、阅读记录或日志。
- 错误日志不记录正文内容。

## 16. 真实 Office 文件支持

内部数据模型与 Office 文件格式解耦。当前桌面版已提供：

~~~text
内部书籍数据
├── DOCX 读取和导出
└── XLSX 读取和导出
~~~

Word 导出按章节生成标题和段落；Excel 导出按章节生成工作表。导出的文件用于交换和备份，阅读进度仍然保存在应用自己的 SQLite 中。

## 17. 错误处理

错误分为用户可处理和系统错误两类。

| 错误 | 用户反馈 | 恢复动作 |
|---|---|---|
| 文件不存在 | 显示路径和书名 | 重新定位文件 |
| 编码无法识别 | 显示编码选择 | 用户选择编码后重试 |
| 章节解析失败 | 导入为单章节 | 用户手动拆分 |
| 快捷键注册失败 | 显示冲突信息 | 修改或禁用快捷键 |
| 数据库写入失败 | 保留当前界面状态 | 重试并写入错误日志 |
| 图标切换失败 | 保留页面模式 | 使用默认图标并提示 |

模式切换失败时不能让页面状态和图标状态各自停留在不同模式。应以 Rust 返回的最终模式为准，前端重新同步。

## 18. 开发阶段

以下阶段一至五描述当前 Tauri + Vue 版本的交付历史和兼容边界。

### 阶段一：工程骨架

- 创建 Tauri 2 + Vue 3 + TypeScript 项目。
- 创建 SQLite 初始化和迁移。
- 创建主窗口和托盘。
- 加入模式状态和图标资源。
- 加入单文件行数检查。

### 阶段二：书库闭环

- TXT 导入。
- 章节识别。
- 书籍列表、搜索、删除和重命名。
- 最近阅读。

### 阶段三：阅读器闭环

- Word 阅读器。
- Excel 阅读器。
- 阅读进度保存与恢复。
- 字体、行距、主题和阅读宽度。

### 阶段四：系统集成

- 全局快捷键。
- 窗口显示隐藏。
- 模式切换时的任务栏图标和托盘图标。
- 紧凑模式和置顶。

### 阶段五：完善

- EPUB、Markdown 和 HTML。
- 全文搜索。
- 标签、收藏和笔记已接入 SQLite。
- 备份和恢复。
- Windows 安装包。
- Linux AppImage、deb 包和必要的桌面文件。

## 19. 验收标准

### 核心功能

- 可以在 Windows 和 Linux 启动。
- 可以导入 TXT 小说。
- 可以识别章节并在书库中显示。
- 可以打开 Word 和 Excel 两种阅读模式。
- 切换模式后页面外观和窗口标题同步变化。
- 切换模式后窗口图标和托盘图标同步变化。
- 任务栏或窗口列表图标在目标桌面环境中显示当前模式；若环境不支持运行时刷新，使用无感知窗口重建完成同步。
- 全局快捷键可以显示或隐藏窗口。
- 全局老板键可以显示或隐藏窗口。
- 阅读页内快捷键可以切换 Word / Excel 模式和章节。
- 关闭后重新打开可以恢复阅读位置。
- 导入任务可以取消。
- 导入失败不会损坏已有书库。
- 长章节滚动不会因一次性渲染全文而明显卡顿。
- 单个页面文件不超过 1000 行。
- 无网络时可以正常阅读和管理书库。

### 跨平台检查

- Windows 10。
- Windows 11。
- Ubuntu GNOME。
- KDE Plasma。
- 至少一个 Wayland 环境。

重点检查模式切换后的任务栏图标、窗口列表图标、托盘图标、窗口标题和页面外观是否一致。

## 20. 关键设计决策

| 问题 | 决策 | 原因 |
|---|---|---|
| 是否直接依赖 Office | 不依赖 | 降低安装要求，确保 Linux 可用 |
| Excel 模式是否使用真实单元格 | 不使用 | 避免长文本带来的性能和交互问题 |
| 阅读进度是否只保存页码 | 不使用 | 页面尺寸和字体变化会使页码失效 |
| 快捷键放在哪里 | Rust 统一管理 | 防止重复注册和页面间冲突 |
| 模式切换是否只改 CSS | 不使用 | 图标、标题和托盘状态必须保持一致 |
| 长章节是否一次性渲染 | 不使用 | 控制 DOM 数量和内存占用 |
| 导入是否直接写正式表 | 不使用 | 取消或失败时可能留下半本书 |
| 页面是否允许超过 1000 行 | 不允许 | 保持边界清晰，降低维护成本 |

## 21. 推荐的第一版边界

第一版交付以下完整闭环：

~~~text
TXT 导入
  → 章节识别
  → 书库
  → Word / Excel 阅读模式
  → 进度保存和恢复
  → 全局快捷键
  → 模式对应的窗口、任务栏和托盘图标
  → Windows / Linux 打包
~~~

EPUB、全文搜索、笔记、真实 DOCX/XLSX 导入导出和云同步放在核心闭环稳定后继续扩展。
