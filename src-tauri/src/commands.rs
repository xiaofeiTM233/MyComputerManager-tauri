//! Tauri 命令层：将前端的 invoke 调用转发到 registry 核心逻辑。

use crate::registry;
use crate::registry::{CommonResult, NamespaceItem};
use tauri::command;

/// 列出全部命名空间条目
#[command]
pub fn get_items() -> Vec<NamespaceItem> {
    registry::get_items()
}

/// 新增或更新条目
#[command]
pub fn update_item(item: NamespaceItem) -> CommonResult {
    registry::update_item(&item)
}

/// 启用 / 禁用条目
#[command]
pub fn set_enabled(item: NamespaceItem, enabled: bool) -> CommonResult {
    registry::set_enabled(&item, enabled)
}

/// 删除条目
#[command]
pub fn delete_item(item: NamespaceItem) -> CommonResult {
    registry::delete_item(&item)
}

/// 在注册表编辑器中打开该条目的 CLSID 定义
#[command]
pub fn open_in_regedit(clsid: String, clsid_root: String) -> CommonResult {
    registry::open_in_regedit(&clsid, &clsid_root)
}

/// 生成该条目的 .reg 导出文本
#[command]
pub fn build_reg_content(item: NamespaceItem) -> String {
    registry::build_reg_content(&item)
}

/// 将文本写入文件（用于导出 .reg）
#[command]
pub fn save_text_file(path: String, content: String) -> CommonResult {
    registry::save_text_file(&path, &content)
}

/// 生成一个新的 CLSID
#[command]
pub fn generate_clsid() -> String {
    registry::generate_clsid()
}
