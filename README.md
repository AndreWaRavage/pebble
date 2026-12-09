# Pebble

极轻量的 Windows 个人交互工具箱（纯 Rust 原生单 `.exe`，120Hz 无 GC 卡顿，关窗即销毁 WebView2 保持低占用）。

## 核心功能

1. **历代 Mac 光标混搭（15 状态 × 3 风格池）**
   - 内置 3 套高清矢量风格：**Big Sur – Sonoma**、**Sequoia / Tahoe**、**Screen Studio 演示风**。
   - Windows 全部 15 种系统指针状态均支持独立混搭，开箱即用。
   - 遇到 Photoshop / Figma / 剪映等软件的自定义特殊光标，或 UAC/管理员窗口时，自动透传原生光标。
2. **Screen Studio 风格 120Hz 指针动效**
   - 内置 5 项动效（出厂已按 Screen Studio 默认手感调好，支持独立开关与滑块调节）：点击弹簧缩放、小手食指按压、拖拽握拳抓取、快速移动惯性微倾、点击扩散波纹。
3. **右下角托盘悬停滚轮无损调大小**
   - 鼠标移至任务栏右下角 Pebble 图标上滚动滚轮，即可在 `20px` – `96px` 之间无级缩放（±4px/格），无弹窗打扰，且彩球旋转与点击动效全程保持 120fps 不中断。
4. **B站 / YouTube PotPlayer 式鼠标快捷控制（适配 `ego lite` / Chrome / Edge）**
   - 鼠标侧键：视频快退 / 快进（支持默认跟随网站左右键，或自定义步长秒数）。
   - 鼠标中键：仅当指针停在视频画面区域时触发原生全屏（悬停右侧推荐视频依然正常新标签页打开）。
   - 其他网站 100% 保持原样，评论区打字自动避让。

## 云端一键编译下载 `.exe`（GitHub Actions）

1. 在 GitHub 新建一个私有或公开仓库，把本目录所有文件上传（Push）到 `main` 分支。
2. 打开仓库顶部的 **Actions** 标签页，等待 `Build Pebble (Windows Single EXE)` 跑完（约 2–3 分钟）。
3. 点击该次构建记录，在底部 **Artifacts** 下载 `Pebble-Windows-x64`，解压即可得到独立的 `Pebble.exe`。
4. 如果需要正式 Release，打一个 tag（如 `git tag v0.1.0 && git push origin v0.1.0`）会自动生成 Release 页面并附带 `Pebble.exe`。

## 配置 `ego lite` 配套极简扩展（仅需一次）

1. 运行 `Pebble.exe`，左键点击右下角托盘图标打开设置窗口。
2. 切到左侧 **视频快捷** 标签，点击 **一键导出扩展文件夹**（自动导出到桌面 `Pebble-Browser-Extension` 并打开文件夹）。
3. 在 `ego lite`（或 Chrome / Edge）地址栏打开 `chrome://extensions/`，开启右上角 **开发者模式**，点击 **加载已解压的扩展程序**，选中刚才导出的文件夹即可。
4. 设置页右上角状态指示灯变绿即表示已连通。
