import "./styles.css";
import { invoke } from "@tauri-apps/api/core";
import { open, save, ask, message } from "@tauri-apps/plugin-dialog";

let items = [];
const itemMap = new Map();

const app = document.querySelector("#app");

function uid(it) {
  return `${it.root}|${it.clsidRoot}|${it.itemType}|${it.clsid}`;
}

function escHtml(s) {
  return String(s ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function colorFor(s) {
  let h = 0;
  for (const c of String(s)) h = (h * 31 + c.charCodeAt(0)) % 360;
  return `hsl(${h}, 55%, 50%)`;
}

function initial(name) {
  const n = (name || "?").trim();
  return n ? n[0].toUpperCase() : "?";
}

function sectionLabel(it) {
  const t = it.itemType === "MyComputer" ? "此电脑" : "桌面侧边栏";
  const r = it.root === "HKLM" ? "全部用户" : "当前用户";
  return `${t} · ${r}`;
}

function refresh() {
  return load().then(renderList);
}

async function load() {
  try {
    items = await invoke("get_items");
  } catch (e) {
    items = [];
    await message("读取注册表失败：\n" + e, { title: "错误", kind: "error" });
  }
  itemMap.clear();
  for (const it of items) itemMap.set(uid(it), it);
}

function renderShell() {
  app.innerHTML = `
    <header class="toolbar">
      <div class="title">我的电脑管理器</div>
      <input id="search" class="search" type="text" placeholder="搜索名称 / 描述 / CLSID" />
      <div class="spacer"></div>
      <button id="btn-refresh" class="btn">刷新</button>
      <button id="btn-add" class="btn primary">新增</button>
    </header>
    <div id="list" class="list"></div>
    <div id="modal-root"></div>
  `;
  document.querySelector("#search").addEventListener("input", renderList);
  document.querySelector("#btn-refresh").addEventListener("click", refresh);
  document.querySelector("#btn-add").addEventListener("click", () => openEditor(null));
}

function renderList() {
  const q = (document.querySelector("#search")?.value || "").toLowerCase();
  const filtered = items.filter(
    (it) =>
      !q ||
      it.name.toLowerCase().includes(q) ||
      (it.desc || "").toLowerCase().includes(q) ||
      it.clsid.toLowerCase().includes(q)
  );

  const groups = {};
  for (const it of filtered) {
    const k = it.itemType + "|" + it.root;
    (groups[k] = groups[k] || []).push(it);
  }

  const list = document.querySelector("#list");
  if (filtered.length === 0) {
    list.innerHTML = `<div class="empty">没有找到条目。点击右上角“新增”添加自己的快捷方式，或“刷新”。</div>`;
    return;
  }

  let html = "";
  for (const k of Object.keys(groups)) {
    const sample = groups[k][0];
    html += `<section class="group"><h2>${escHtml(sectionLabel(sample))}<span class="count">${groups[k].length}</span></h2>`;
    for (const it of groups[k]) html += rowHtml(it);
    html += `</section>`;
  }
  list.innerHTML = html;
}

function rowHtml(it) {
  const badge = it.enabled ? "" : `<span class="badge off">已禁用</span>`;
  return `
    <div class="row" data-uid="${escHtml(uid(it))}">
      <div class="icon" style="background:${colorFor(it.name)}">${escHtml(initial(it.name))}</div>
      <div class="meta">
        <div class="name">${escHtml(it.name)} ${badge}</div>
        <div class="desc">${escHtml(it.desc || "（无描述）")}</div>
        <div class="sub">CLSID: ${escHtml(it.clsid)}</div>
      </div>
      <div class="actions">
        <label class="switch" title="启用 / 禁用">
          <input type="checkbox" class="toggle" ${it.enabled ? "checked" : ""}/>
          <span class="slider"></span>
        </label>
        <button class="btn edit">编辑</button>
        <button class="btn reg">注册表</button>
        <button class="btn danger del">删除</button>
      </div>
    </div>`;
}

app.addEventListener("click", (e) => {
  const row = e.target.closest(".row");
  if (!row) return;
  const it = itemMap.get(row.dataset.uid);
  if (!it) return;
  if (e.target.classList.contains("edit")) openEditor(it);
  else if (e.target.classList.contains("reg")) openRegedit(it);
  else if (e.target.classList.contains("del")) removeItem(it);
});

app.addEventListener("change", (e) => {
  if (!e.target.classList.contains("toggle")) return;
  const row = e.target.closest(".row");
  const it = itemMap.get(row.dataset.uid);
  if (!it) return;
  const enabled = e.target.checked;
  invoke("set_enabled", { item: it, enabled })
    .then((r) => {
      if (r.success) {
        it.enabled = enabled;
        renderList();
      } else {
        e.target.checked = !enabled;
        message("操作失败：" + r.message, { title: "错误", kind: "error" });
      }
    })
    .catch((err) => {
      e.target.checked = !enabled;
      message("操作失败：" + err, { title: "错误", kind: "error" });
    });
});

async function openRegedit(it) {
  const r = await invoke("open_in_regedit", {
    clsid: it.clsid,
    clsidRoot: it.clsidRoot,
  });
  await message(r.message, { title: r.success ? "提示" : "错误", kind: r.success ? "info" : "error" });
}

async function removeItem(it) {
  const ok = await ask(`确认删除“${it.name}”吗？此操作不可恢复。`, {
    title: "警告",
    kind: "warning",
  });
  if (!ok) return;
  const r = await invoke("delete_item", { item: it });
  if (r.success) {
    await refresh();
  } else {
    await message("删除失败：" + r.message, { title: "错误", kind: "error" });
  }
}

function openEditor(it) {
  const editing = !!it;
  const data = it
    ? JSON.parse(JSON.stringify(it))
    : {
        name: "",
        desc: "",
        tip: "",
        exePath: "",
        iconPath: "",
        root: "HKCU",
        clsidRoot: "HKCU",
        enabled: true,
        clsid: "",
        itemType: "MyComputer",
      };

  const root = document.querySelector("#modal-root");
  root.innerHTML = `
    <div class="modal-overlay">
      <div class="modal">
        <div class="modal-head">${editing ? "编辑条目" : "新增条目"}</div>
        <div class="modal-body">
          <label>名称 *<input id="f-name" type="text" value="${escHtml(data.name)}" /></label>
          <label>描述<input id="f-desc" type="text" value="${escHtml(data.desc)}" /></label>
          <label>悬停提示 (InfoTip)<input id="f-tip" type="text" value="${escHtml(data.tip)}" /></label>
          <label>图标路径 (.exe/.ico/.dll)
            <span class="pathrow"><input id="f-icon" type="text" value="${escHtml(data.iconPath)}" /><button id="b-icon" class="btn">浏览</button></span>
          </label>
          <label>打开命令 (exe 路径，可空)
            <span class="pathrow"><input id="f-exe" type="text" value="${escHtml(data.exePath)}" /><button id="b-exe" class="btn">浏览</button></span>
          </label>
          <div class="grid2">
            <label>位置
              <select id="f-type">
                <option value="MyComputer" ${data.itemType === "MyComputer" ? "selected" : ""}>此电脑</option>
                <option value="Desktop" ${data.itemType === "Desktop" ? "selected" : ""}>桌面侧边栏</option>
              </select>
            </label>
            <label>命名空间根
              <select id="f-root">
                <option value="HKCU" ${data.root === "HKCU" ? "selected" : ""}>当前用户 (HKCU)</option>
                <option value="HKLM" ${data.root === "HKLM" ? "selected" : ""}>全部用户 (HKLM, 需管理员)</option>
              </select>
            </label>
            <label>CLSID 根
              <select id="f-croot">
                <option value="HKCU" ${data.clsidRoot === "HKCU" ? "selected" : ""}>当前用户 (HKCU)</option>
                <option value="HKLM" ${data.clsidRoot === "HKLM" ? "selected" : ""}>全部用户 (HKLM, 需管理员)</option>
              </select>
            </label>
            <label class="chk">启用
              <input id="f-enabled" type="checkbox" ${data.enabled ? "checked" : ""} />
            </label>
          </div>
          <div class="clsid">CLSID: <code id="f-clsid">${escHtml(data.clsid || "（保存时生成）")}</code></div>
        </div>
        <div class="modal-foot">
          ${editing ? '<button id="b-export" class="btn">导出 .reg</button>' : ""}
          ${editing ? '<button id="b-del" class="btn danger">删除</button>' : ""}
          <div class="spacer"></div>
          <button id="b-cancel" class="btn">取消</button>
          <button id="b-save" class="btn primary">保存</button>
        </div>
      </div>
    </div>`;

  const close = () => (root.innerHTML = "");
  document.querySelector("#b-cancel").addEventListener("click", close);
  root.querySelector(".modal-overlay").addEventListener("click", (ev) => {
    if (ev.target.classList.contains("modal-overlay")) close();
  });

  document.querySelector("#b-icon").addEventListener("click", async () => {
    const p = await open({ multiple: false, filters: [{ name: "图标/程序", extensions: ["exe", "ico", "dll"] }] });
    if (p) document.querySelector("#f-icon").value = p;
  });
  document.querySelector("#b-exe").addEventListener("click", async () => {
    const p = await open({ multiple: false, filters: [{ name: "可执行文件", extensions: ["exe", "bat", "cmd", "lnk"] }] });
    if (p) document.querySelector("#f-exe").value = p;
  });

  document.querySelector("#b-save").addEventListener("click", async () => {
    const name = document.querySelector("#f-name").value.trim();
    if (!name) {
      await message("名称不能为空", { title: "提示", kind: "info" });
      return;
    }
    const item = {
      name,
      desc: document.querySelector("#f-desc").value.trim(),
      tip: document.querySelector("#f-tip").value.trim(),
      exePath: document.querySelector("#f-exe").value.trim(),
      iconPath: document.querySelector("#f-icon").value.trim(),
      root: document.querySelector("#f-root").value,
      clsidRoot: document.querySelector("#f-croot").value,
      enabled: document.querySelector("#f-enabled").checked,
      clsid: data.clsid || (await invoke("generate_clsid")),
      itemType: document.querySelector("#f-type").value,
    };
    const r = await invoke("update_item", { item });
    if (r.success) {
      close();
      await refresh();
    } else {
      await message("保存失败：" + r.message, { title: "错误", kind: "error" });
    }
  });

  if (editing) {
    document.querySelector("#b-del").addEventListener("click", async () => {
      const ok = await ask(`确认删除“${data.name}”吗？此操作不可恢复。`, { title: "警告", kind: "warning" });
      if (!ok) return;
      const r = await invoke("delete_item", { item: data });
      if (r.success) {
        close();
        await refresh();
      } else {
        await message("删除失败：" + r.message, { title: "错误", kind: "error" });
      }
    });
    document.querySelector("#b-export").addEventListener("click", async () => {
      const content = await invoke("build_reg_content", { item: data });
      const p = await save({ filters: [{ name: "注册表文件", extensions: ["reg"] }], defaultPath: "export.reg" });
      if (!p) return;
      const r = await invoke("save_text_file", { path: p, content });
      await message(r.message, { title: r.success ? "提示" : "错误", kind: r.success ? "info" : "error" });
    });
  }
}

renderShell();
load().then(renderList);
