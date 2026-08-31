//! 注册表命名空间核心逻辑。
//!
//! 移植自原版 C# 项目 MyComputerManager 的 `NamespaceHelper`：
//! 通过读写 Windows 注册表来管理“此电脑”(MyComputer) 与“桌面”(Desktop)
//! 命名空间下的快捷方式（流氓软件和自定义项），以及其 CLSID 定义。
//!
//! 仅能在 Windows 上真正生效（注册表为 Windows 专有）。

use serde::{Deserialize, Serialize};
use winreg::enums::*;
use winreg::{RegKey, RegValue};

/// Explorer 命名空间根路径（位于 HKCU / HKLM 之下）
const EXPLORER_NS: &str = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer";

/// 统一返回结构（与原版 CommonResult 对应）
#[derive(Serialize, Clone)]
pub struct CommonResult {
    pub success: bool,
    pub message: String,
}

impl CommonResult {
    pub fn ok(msg: &str) -> Self {
        Self {
            success: true,
            message: msg.to_string(),
        }
    }
    pub fn err(msg: &str) -> Self {
        Self {
            success: false,
            message: msg.to_string(),
        }
    }
}

/// 命名空间条目（用于在 Rust 后端与前端之间序列化）
#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct NamespaceItem {
    /// 显示名称
    pub name: String,
    /// 作者/描述（System.ItemAuthors）
    pub desc: String,
    /// 悬停提示（InfoTip）
    pub tip: String,
    /// 打开命令（Shell\Open\Command）
    pub exe_path: String,
    /// 图标路径（不含 ,索引）
    pub icon_path: String,
    /// 命名空间所在根：HKCU / HKLM
    pub root: String,
    /// CLSID 定义所在根：HKCU / HKLM
    pub clsid_root: String,
    /// 是否启用（false 时位于 NameSpaceDisabled）
    pub enabled: bool,
    /// CLSID（含花括号）
    pub clsid: String,
    /// 类型：MyComputer / Desktop
    pub item_type: String,
}

/// 将根字符串映射到预定义根键
fn root_predef(root: &str) -> RegKey {
    if root.eq_ignore_ascii_case("HKLM") {
        RegKey::predef(HKEY_LOCAL_MACHINE)
    } else {
        RegKey::predef(HKEY_CURRENT_USER)
    }
}

/// 以可写方式打开子键（忽略不存在）
fn open_writable(root: &str, path: &str) -> Option<RegKey> {
    root_predef(root)
        .open_subkey_with_flags(path, KEY_ALL_ACCESS)
        .ok()
}

/// 去掉图标路径末尾的 ",索引"（用于展示；保存时会重新拼上 ",0"）
fn strip_icon_index(p: &str) -> String {
    match p.rfind(',') {
        Some(i) => p[..i].to_string(),
        None => p.to_string(),
    }
}

/// 在 HKCU / HKLM 的默认视图与 WOW6432Node（32 位）视图中查找 CLSID 定义
fn find_clsid(clsid: &str) -> Option<(String, String, String, String, String, String)> {
    for root in ["HKEY_CURRENT_USER", "HKEY_LOCAL_MACHINE"] {
        let rk = if root == "HKEY_LOCAL_MACHINE" {
            RegKey::predef(HKEY_LOCAL_MACHINE)
        } else {
            RegKey::predef(HKEY_CURRENT_USER)
        };
        for classes in [
            "SOFTWARE\\Classes\\CLSID",
            "SOFTWARE\\Classes\\WOW6432Node\\CLSID",
        ] {
            let ck = match rk.open_subkey(format!("{}\\{}", classes, clsid)) {
                Ok(k) => k,
                Err(_) => continue,
            };
            let name: String = ck.get_value("").unwrap_or_default();
            if name.is_empty() {
                continue;
            }
            let desc: String = ck.get_value("System.ItemAuthors").unwrap_or_default();
            let tip: String = ck.get_value("InfoTip").unwrap_or_default();
            let icon_path: String = ck
                .open_subkey("DefaultIcon")
                .ok()
                .and_then(|k| k.get_value("").ok())
                .unwrap_or_default();
            let exe_path: String = ck
                .open_subkey("Shell\\Open\\Command")
                .ok()
                .and_then(|k| k.get_value("").ok())
                .unwrap_or_default();
            let clsid_root = if root == "HKEY_LOCAL_MACHINE" {
                "HKLM"
            } else {
                "HKCU"
            }
            .to_string();
            return Some((clsid_root, name, desc, tip, exe_path, icon_path));
        }
    }
    None
}

/// 读取单个命名空间条目
fn build_item(
    ns_key: &RegKey,
    clsid: &str,
    root: &str,
    disabled: bool,
    item_type: &str,
) -> Option<NamespaceItem> {
    let ns_name: String = ns_key.get_value(clsid).unwrap_or_default();
    let (clsid_root, name, desc, tip, exe_path, icon_path) = find_clsid(clsid)?;
    let name = if name.is_empty() { ns_name } else { name };
    if name.is_empty() {
        return None;
    }
    Some(NamespaceItem {
        name,
        desc,
        tip,
        exe_path,
        icon_path: strip_icon_index(&icon_path),
        root: root.to_string(),
        clsid_root,
        enabled: !disabled,
        clsid: clsid.to_string(),
        item_type: item_type.to_string(),
    })
}

/// 读取某一根键 / 启用状态 / 类型下的所有条目
fn get_items_internal(root: &str, disabled: bool, item_type: &str) -> Vec<NamespaceItem> {
    let ns_suffix = if disabled {
        "NameSpaceDisabled"
    } else {
        "NameSpace"
    };
    let ns_path = format!("{}\\{}\\{}", EXPLORER_NS, item_type, ns_suffix);
    let ns_key = match root_predef(root).open_subkey(&ns_path) {
        Ok(k) => k,
        Err(_) => return Vec::new(),
    };
    let mut out = Vec::new();
    for sub in ns_key.enum_keys().filter_map(|r| r.ok()) {
        if let Some(item) = build_item(&ns_key, &sub, root, disabled, item_type) {
            out.push(item);
        }
    }
    out
}

/// 读取全部条目（忠实于原版：此电脑包含 HKCU+HKLM；桌面仅 HKCU）
pub fn get_items() -> Vec<NamespaceItem> {
    let mut items = Vec::new();
    for root in ["HKCU", "HKLM"] {
        for disabled in [false, true] {
            items.extend(get_items_internal(root, disabled, "MyComputer"));
        }
    }
    for disabled in [false, true] {
        items.extend(get_items_internal("HKCU", disabled, "Desktop"));
    }
    items
}

/// 新增或更新一个条目（对应原版 UpdateItem）
pub fn update_item(item: &NamespaceItem) -> CommonResult {
    let root = &item.root;
    let clsid_root = &item.clsid_root;
    let item_type = &item.item_type;
    let enabled = item.enabled;

    // 命名空间链接
    let ns_path = format!(
        "{}\\{}\\{}",
        EXPLORER_NS,
        item_type,
        if enabled { "NameSpace" } else { "NameSpaceDisabled" }
    );
    let (ns_key, _) = match root_predef(root).create_subkey(&ns_path) {
        Ok(v) => v,
        Err(e) => return CommonResult::err(&format!("找不到 Namespace key: {}", e)),
    };
    let (ns_sub, _) = match ns_key.create_subkey(&item.clsid) {
        Ok(v) => v,
        Err(e) => return CommonResult::err(&format!("找不到 Namespace 下的 {}: {}", item.clsid, e)),
    };
    if let Err(e) = ns_sub.set_value("", &item.name) {
        return CommonResult::err(&e.to_string());
    }

    // CLSID 定义
    let (clsid_key, _) = match root_predef(clsid_root).create_subkey("SOFTWARE\\Classes\\CLSID") {
        Ok(v) => v,
        Err(e) => return CommonResult::err(&format!("找不到 CLSID key: {}", e)),
    };
    let (sub, _) = match clsid_key.create_subkey(&item.clsid) {
        Ok(v) => v,
        Err(e) => return CommonResult::err(&format!("找不到 Classes 下的 {}: {}", item.clsid, e)),
    };

    if item.name.is_empty() {
        return CommonResult::err("名称不能为空");
    }
    if let Err(e) = sub.set_value("", &item.name) {
        return CommonResult::err(&e.to_string());
    }
    if let Err(e) = sub.set_value("LocalizedString", &item.name) {
        return CommonResult::err(&e.to_string());
    }

    if item.desc.is_empty() {
        let _ = sub.delete_value("System.ItemAuthors");
    } else if let Err(e) = sub.set_value("System.ItemAuthors", &item.desc) {
        return CommonResult::err(&e.to_string());
    }
    if let Err(e) = sub.set_value("TileInfo", &"prop:System.ItemAuthors".to_string()) {
        return CommonResult::err(&e.to_string());
    }

    if item.tip.is_empty() {
        let _ = sub.delete_value("InfoTip");
    } else if let Err(e) = sub.set_value("InfoTip", &item.tip) {
        return CommonResult::err(&e.to_string());
    }

    if !item.icon_path.is_empty() {
        let (icon_key, _) = match sub.create_subkey("DefaultIcon") {
            Ok(v) => v,
            Err(e) => return CommonResult::err(&format!("创建 Key：DefaultIcon 失败: {}", e)),
        };
        let s = format!("{},0", item.icon_path);
        let wide: Vec<u8> = s.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
        let val = RegValue {
            vtype: REG_EXPAND_SZ,
            bytes: wide,
        };
        if let Err(e) = icon_key.set_raw_value("", &val) {
            return CommonResult::err(&e.to_string());
        }
    }

    if item.exe_path.is_empty() {
        let _ = sub.delete_subkey_all("Shell\\Open");
    } else {
        let (exe_key, _) = match sub.create_subkey("Shell\\Open\\Command") {
            Ok(v) => v,
            Err(e) => return CommonResult::err(&format!("创建 Key：Shell\\Open\\Command 失败: {}", e)),
        };
        if let Err(e) = exe_key.set_value("", &item.exe_path) {
            return CommonResult::err(&e.to_string());
        }
    }

    CommonResult::ok("成功")
}

/// 启用 / 禁用条目（在 NameSpace 与 NameSpaceDisabled 之间移动）
pub fn set_enabled(item: &NamespaceItem, enabled: bool) -> CommonResult {
    let root = &item.root;
    let item_type = &item.item_type;
    let clsid = &item.clsid;
    let name = &item.name;

    let base = format!("{}\\{}", EXPLORER_NS, item_type);
    let (src_key, _) = match root_predef(root).create_subkey(format!("{}\\{}", base, if enabled { "NameSpaceDisabled" } else { "NameSpace" })) {
        Ok(v) => v,
        Err(e) => return CommonResult::err(&e.to_string()),
    };
    let (dst_key, _) = match root_predef(root).create_subkey(format!("{}\\{}", base, if enabled { "NameSpace" } else { "NameSpaceDisabled" })) {
        Ok(v) => v,
        Err(e) => return CommonResult::err(&e.to_string()),
    };

    let (newkey, _) = match dst_key.create_subkey(clsid) {
        Ok(v) => v,
        Err(e) => return CommonResult::err(&e.to_string()),
    };
    if let Err(e) = newkey.set_value("", name) {
        return CommonResult::err(&e.to_string());
    }
    let _ = src_key.delete_subkey_all(clsid);

    CommonResult::ok("成功")
}

/// 删除条目（命名空间链接 + CLSID 定义）
pub fn delete_item(item: &NamespaceItem) -> CommonResult {
    let ns_suffix = if item.enabled {
        "NameSpace"
    } else {
        "NameSpaceDisabled"
    };
    let ns_path = format!("{}\\{}\\{}", EXPLORER_NS, item.item_type, ns_suffix);
    if let Some(ns_key) = open_writable(&item.root, &ns_path) {
        let _ = ns_key.delete_subkey_all(&item.clsid);
    }
    if let Some(clsid_key) = open_writable(&item.clsid_root, "SOFTWARE\\Classes\\CLSID") {
        let _ = clsid_key.delete_subkey_all(&item.clsid);
    }
    CommonResult::ok("成功")
}

/// 在注册表编辑器中跳转到该条目的 CLSID 定义
pub fn open_in_regedit(clsid: &str, clsid_root: &str) -> CommonResult {
    let hkey_name = if clsid_root.eq_ignore_ascii_case("HKLM") {
        "HKEY_LOCAL_MACHINE"
    } else {
        "HKEY_CURRENT_USER"
    };
    let clsid_path = format!("SOFTWARE\\Classes\\CLSID\\{}", clsid);
    let full = format!("Computer\\{}\\{}", hkey_name, clsid_path);

    // 关闭已运行的 regedit（regedit 仅在启动时读取 Lastkey）
    let _ = std::process::Command::new("taskkill")
        .args(["/im", "regedit.exe", "/f"])
        .output();

    // 写入 Lastkey
    let lastkey_path = "Software\\Microsoft\\Windows\\CurrentVersion\\Applets\\Regedit";
    if let Some(key) = open_writable("HKCU", lastkey_path) {
        let _ = key.set_value("Lastkey", &full);
    }

    match std::process::Command::new("regedit.exe").spawn() {
        Ok(_) => CommonResult::ok(&format!("已在注册表编辑器中打开：{}", full)),
        Err(e) => CommonResult::err(&e.to_string()),
    }
}

/// 生成 .reg 导出文本（CLSID 定义 + 命名空间链接）
pub fn build_reg_content(item: &NamespaceItem) -> String {
    let clsid_hive = if item.clsid_root.eq_ignore_ascii_case("HKLM") {
        "HKEY_LOCAL_MACHINE"
    } else {
        "HKEY_CURRENT_USER"
    };
    let ns_hive = if item.root.eq_ignore_ascii_case("HKLM") {
        "HKEY_LOCAL_MACHINE"
    } else {
        "HKEY_CURRENT_USER"
    };
    let ns_suffix = if item.enabled {
        "NameSpace"
    } else {
        "NameSpaceDisabled"
    };

    let mut s = String::new();
    s.push_str("Windows Registry Editor Version 5.00\r\n\r\n");

    s.push_str(&format!(
        "[{}\\SOFTWARE\\Classes\\CLSID\\{}]\r\n",
        clsid_hive, item.clsid
    ));
    s.push_str(&format!("@=\"{}\"\r\n", esc(&item.name)));
    s.push_str(&format!("\"LocalizedString\"=\"{}\"\r\n", esc(&item.name)));
    if !item.desc.is_empty() {
        s.push_str(&format!(
            "\"System.ItemAuthors\"=\"{}\"\r\n",
            esc(&item.desc)
        ));
    }
    s.push_str("\"TileInfo\"=\"prop:System.ItemAuthors\"\r\n");
    if !item.tip.is_empty() {
        s.push_str(&format!("\"InfoTip\"=\"{}\"\r\n", esc(&item.tip)));
    }
    if !item.icon_path.is_empty() {
        s.push_str(&format!(
            "[{}\\SOFTWARE\\Classes\\CLSID\\{}\\DefaultIcon]\r\n",
            clsid_hive, item.clsid
        ));
        s.push_str(&format!("@=\"{},0\"\r\n", esc(&item.icon_path)));
    }
    if !item.exe_path.is_empty() {
        s.push_str(&format!(
            "[{}\\SOFTWARE\\Classes\\CLSID\\{}\\Shell\\Open\\Command]\r\n",
            clsid_hive, item.clsid
        ));
        s.push_str(&format!("@=\"{}\"\r\n", esc(&item.exe_path)));
    }

    s.push_str(&format!(
        "[{}\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer\\{}\\{}\\{}]\r\n",
        ns_hive, item.item_type, ns_suffix, item.clsid
    ));
    s.push_str(&format!("@=\"{}\"\r\n", esc(&item.name)));

    s
}

/// 将字符串写入文件（用于导出 .reg）
pub fn save_text_file(path: &str, content: &str) -> CommonResult {
    match std::fs::write(path, content) {
        Ok(_) => CommonResult::ok(&format!("已导出到 {}", path)),
        Err(e) => CommonResult::err(&e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_test_item(clsid: &str) -> NamespaceItem {
        NamespaceItem {
            name: "MCM_SmokeTest".to_string(),
            desc: "smoke-desc".to_string(),
            tip: "smoke-tip".to_string(),
            exe_path: "notepad.exe".to_string(),
            icon_path: String::new(),
            root: "HKCU".to_string(),
            clsid_root: "HKCU".to_string(),
            enabled: true,
            clsid: clsid.to_string(),
            item_type: "MyComputer".to_string(),
        }
    }

    fn find(items: &[NamespaceItem], clsid: &str) -> Option<NamespaceItem> {
        items.iter().find(|i| i.clsid == clsid).cloned()
    }

    /// 验证注册表读写链路：新增 -> 列出 -> 禁用 -> 重新启用 -> 删除（仅 HKCU，自清理）
    #[test]
    fn smoke_add_enable_disable_delete_hkcu() {
        let clsid = generate_clsid();
        let item = make_test_item(&clsid);

        let r = update_item(&item);
        assert!(r.success, "update_item 失败: {}", r.message);

        let found = find(&get_items(), &clsid).expect("新增后应在列表中");
        assert_eq!(found.enabled, true, "新增后应为启用状态");

        let r = set_enabled(&item, false);
        assert!(r.success, "set_enabled(false) 失败: {}", r.message);
        let found = find(&get_items(), &clsid).expect("禁用后仍应在列表中");
        assert_eq!(found.enabled, false, "禁用后应为未启用状态");

        let r = set_enabled(&item, true);
        assert!(r.success, "set_enabled(true) 失败: {}", r.message);
        let found = find(&get_items(), &clsid).expect("重新启用后仍应在列表中");
        assert_eq!(found.enabled, true, "重新启用后应为启用状态");

        let r = delete_item(&item);
        assert!(r.success, "delete_item 失败: {}", r.message);

        assert!(
            find(&get_items(), &clsid).is_none(),
            "删除后不应再出现在列表中"
        );
    }
}

/// 生成一个新 CLSID（带花括号，大写）
pub fn generate_clsid() -> String {
    format!("{{{}}}", uuid::Uuid::new_v4().to_string().to_uppercase())
}

/// .reg 文本中转义反斜杠与引号
fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}
