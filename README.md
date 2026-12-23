# cosmic-ime

一套面向 **COSMIC Desktop (Wayland)** 与 **Arch / CachyOS** 的现代中文输入法增强套件，基于 **Fcitx5 + Rime + libcosmic** 构建，同时附带 COSMIC 原生顶栏触摸板快捷开关。

## 核心特性

### 1. Rime 引擎增强（`fcitx5-addons/rime-cloud`）
- **异步云拼音 + SQLite WAL 本地缓存**：支持 Google / 百度双通道自动回退，低延迟且断网可命中历史缓存。
- **扩展 D-Bus `/rime` 接口**：提供 `GetDetailedStatus`、`SetOption`、`SetCloudPinyin`、`CommitText`、`Deploy`、`Sync`，方便桌面 Applet 与设置中心实时双向控制。
- **修复 NumLock 数字键偏移 Bug**：仅过滤 `Ctrl | Mod1 | Super | Shift` 修饰键，解决开启小键盘锁时数字选词整体错位问题。
- **程序员友好配置（`rime-config/`）**：支持按应用自动切换中英状态、万象中文 N-gram 语法模型及合并大词库。

### 2. COSMIC 原生风矢量候选窗（`fcitx5-addons/modern-ui`）
- 圆角卡片式现代视觉，实时跟随 COSMIC 系统主题与强调色。
- 云拼音来源徽标、多行候选展开（`▼`）、右键遗忘误学词、中键一键固定为自定义短语。

### 3. 原生 Rust / `libcosmic` 桌面生态组件（`crates/`）
- **`cosmic-ime-applet`**：COSMIC 顶部面板原生输入法状态与快捷切换小组件。
- **`cosmic-ime-settings`**：图形化输入法设置中心（云拼音开关、自定义短语管理、搜狗 `.scel` 词库导入、一键部署与同步）。
- **`cosmic-ime-daemon`**：剪贴板与后台同步守护服务（配套 systemd user service / timer）。
- **`cosmic-ime-scel`**：搜狗 `.scel` 细胞词库命令行解析与导入工具。
- **`cosmic-touchpad-applet`**：COSMIC 顶栏原生触摸板一键开关 Applet。

## 目录结构

```text
cosmic-ime/
├── crates/                  # Rust + libcosmic 原生桌面组件工作区
├── fcitx5-addons/
│   ├── rime-cloud/          # 增强版 fcitx5-rime（云拼音 + 扩展 D-Bus + NumLock 修复）
│   └── modern-ui/           # 现代 COSMIC 风格 fcitx5 classicui 候选窗补丁
├── rime-config/             # Rime 词库与程序员按应用默认英文配置
└── packaging/               # Arch Linux PKGBUILD、systemd 服务与桌面入口
```

## 快速构建

```bash
# 构建所有 Rust 桌面组件（Applet / 设置中心 / 守护进程 / 词库工具）
cargo build --release

# 构建增强版 fcitx5-rime 插件（需 cmake 与 fcitx5 / librime 开发头文件）
cmake -S fcitx5-addons/rime-cloud -B fcitx5-addons/rime-cloud/build
cmake --build fcitx5-addons/rime-cloud/build -j
```

> Arch / CachyOS 用户可参考 `packaging/PKGBUILD` 进行打包安装。
