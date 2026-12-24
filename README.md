# PixSee

极简、丝滑的原生跨平台看图工具，基于 **Rust + 纯 GPUI + Tokio** 构建（零 Electron / WebView，零重型组件库，Release 单文件约 10.5 MB）。

## 核心特性

- **原生 GPU 渲染 & 极简窗口**：自定义一体化标题栏、自动隐藏悬浮胶囊工具栏、深色/浅色主题跟随系统、简体中文/English 双语支持。
- **丝滑浏览体验**：
  - 鼠标滚轮与触控板捏合默认以**光标 / 手指为锚点**缩放；双击在「适应窗口 ↔ 100% 原尺寸」之间切换；放大后左键拖拽漫游。
  - 后台 `N±2` 异步预解码 + 内存受限 LRU 缓存，目录自然排序，翻图零白屏。
  - 目录文件实时监听（外部新增/删除自动同步）。
- **高频专业格式全覆盖**：
  - 常规与动图：PNG / APNG / JPEG / WebP（含动图）/ GIF / BMP / ICO / TIFF / QOI / TGA / HDR / PNM。
  - **SVG**：矢量解析 + 高倍率缩放动态重栅格化，放大不发虚。
  - **HEIC / HEIF / AVIF**：Windows 原生 WIC 高速解码 + 完整 EXIF 解析。
  - **PSD**：直接读取合成图层预览 + 色彩模式/位深/图层数信息。
  - **相机 RAW**（CR2 / CR3 / NEF / ARW / DNG / RAF / ORF / RW2 等）：两阶段出图——毫秒秒开内嵌高清预览，按 `Shift+D` 或点击徽标随时解码全尺寸 RAW 原片。
- **专业 EXIF 与元数据检视面板（`I` 键）**：
  - 相机与镜头摘要、焦距/光圈/快门/ISO/EV 曝光条、实时 RGB/亮度直方图。
  - 文件详情、拍摄参数、GPS 坐标（一键复制 / 打开地图）、可折叠可搜索的全部原始 EXIF 标签（单击任意行复制）。
- **实用系统操作（纯看图，无臃肿编辑）**：
  - 平滑 90° 旋转动画与水平/垂直翻转、透明棋盘格底纹切换、macOS Preview 风格左侧缩略图侧边栏（`B`，多选或打开文件夹自动展开）、幻灯片（`S`）、窗口置顶（`T`）、全屏（`F` / `F11`）与窗口状态记忆。
  - 单实例多选合并打开（资源管理器/访达多选文件自动汇总到同一窗口）、设置中一键设为默认图片打开器、拖放打开、`Ctrl+V` 直接粘贴查看剪贴板截图、`Ctrl+C` 复制图片、`F2` 重命名、`Delete` 安全移入回收站。
- **自动更新与 CI 发布**：
  - 内置 GitHub Releases 自动更新检查与 minisign 验签安装（设置面板 + `pixsee --update-check`）。
  - 配套 GitHub Actions 跨平台 CI（Windows / macOS / Linux 测试与 Clippy）、安全审计以及 `v*` 标签自动打包 Draft Release（NSIS 安装包 + 便携 zip / macOS DMG / Linux AppImage）。

## 从源码运行

```bash
cargo run -p pixsee-app
# 或直接打开指定图片 / 目录
cargo run -p pixsee-app -- "D:\Photos\sample.arw"
# 检查 GitHub Releases 新版本
cargo run -p pixsee-app -- --update-check
# 构建 Release 版本
cargo build -p pixsee-app --release
```

## 常用快捷键

| 操作 | 快捷键 |
| :--- | :--- |
| 光标锚点缩放 | 鼠标滚轮 / 触控板捏合 / `+` / `-` |
| 适应窗口 / 100% 原尺寸 | 双击 / `0` / `1` |
| 上一张 / 下一张 | `←` / `→`、`A` / `D`、`PageUp` / `PageDown` |
| 首张 / 末张 | `Home` / `End` |
| 旋转 / 翻转 | `R` / `Shift+R` / `H` / `V` |
| EXIF 信息面板 / 缩略图条 | `I` / `B` |
| 全屏 / 置顶 / 幻灯片 | `F` (`F11`) / `T` / `S` |
| RAW 预览 ↔ 原片切换 | `Shift+D` |
| 动图暂停与逐帧 | `Space` / `,` / `.` |
| 切换画布背景（含棋盘格） | `G` |
| 打开 / 复制图片 / 粘贴剪贴板 | `Ctrl+O` / `Ctrl+C` / `Ctrl+V` |
| 重命名 / 移入回收站 / 定位文件 | `F2` / `Delete` / `Ctrl+Shift+R` |
| 设置 / 快捷键帮助 / 关闭浮层 | `Ctrl+,` / `?` / `Esc` |
