# MyComputerManager-tauri

![title.png](https://s2.loli.net/2022/07/07/o9rWHAm6fiZS4pQ.png)

原项目：<https://github.com/1357310795/MyComputerManager>（.NET / WPF）。
本仓库是其 Tauri 重构版，以便在不同版本的 Windows 下仍然轻量化使用。

## 功能

- 列出“此电脑”(MyComputer) 与“侧边栏”(Desktop) 命名空间下的所有快捷方式
  - 来源：`HKCU`（当前用户）与 `HKLM`（全部用户，仅此电脑）
  - 区分“已启用 / 已禁用”（`NameSpace` 与 `NameSpaceDisabled`）
- 一键 **启用 / 禁用**（在 `NameSpace` 与 `NameSpaceDisabled` 间移动）
- **新增 / 编辑**：名称、描述、悬停提示、图标路径、打开命令、所属位置、CLSID 根
- **删除** 条目（命名空间链接 + CLSID 定义）
- **在注册表编辑器中打开**：跳转到该条目的 CLSID 定义（写入 `Lastkey` 后启动 `regedit`）
- **导出 .reg**：生成可分享/备份的注册表文件

## 与原版对应关系

| 原版 (C#) | 本版 (Rust) |
| --- | --- |
| `NamespaceHelper.GetItemsInternal` | `registry::get_items_internal` |
| `NamespaceHelper.UpdateItem` | `registry::update_item` |
| `NamespaceHelper.SetEnabled` | `registry::set_enabled` |
| `NamespaceHelper.DeleteItem` | `registry::delete_item` |
| `RegistryEditor.OpenRegistryEditor` | `registry::open_in_regedit` |
| `Models.NamespaceItem` | `registry::NamespaceItem` |

## 构建与运行

前置依赖：

- [Rust](https://www.rust-lang.org/)（建议通过 `rustup` 安装，包含 `cargo`）
- [Node.js](https://nodejs.org/) 18+
- Windows 10/11（需系统自带 WebView2）

```bash
# 1. 安装前端依赖
npm install

# 2. 开发模式（热重载）
npm run tauri dev

# 3. 打包发布（生成安装包 / 独立 exe）
npm run tauri build
```

## 使用须知

- **HKLM（全部用户）下的条目需要管理员权限**才能写入；以普通用户运行时对 HKLM 的增删改会失败并返回错误信息。请以管理员身份运行本程序后再操作“全部用户”项。
- 修改注册表后，需要 **重启“文件资源管理器”**（或在任务管理器重建 `explorer.exe` 进程）才能让“此电脑”/桌面的变化生效。
- “注册表跳转”会关闭已运行的 `regedit` 再以指定键启动（regedit 仅在启动时读取 `Lastkey`）。

## 📚 说明

本 README 文档由 AI 辅助生成。如有问题，请提交 Issue 或[与我联系](https://github.com/xiaofeiTM233)！
