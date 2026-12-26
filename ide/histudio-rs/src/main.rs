//! HiStudio v0.1.6 —— Hi 语言桌面 IDE（Rust / egui 原生）。
//! IDE 版本独立编号，见根目录 VERSION.md。
//! VS Code 风格：活动栏 + 文件树 + 多标签编辑 + 语法高亮 + 输出/问题面板。
//! 白灰简洁主题，微软雅黑优先字体。F5 运行，F6 语法检查，Ctrl+S 保存。

mod highlight;
mod symbols;

use symbols::{SymbolIndex, SymbolKind};

use eframe::egui;
use egui::{Color32, FontFamily, Stroke, Vec2};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone)]
struct Tab {
    title: String,
    path: Option<PathBuf>,
    content: String,
    dirty: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum BottomPanel {
    Output,
    Problems,
    Terminal,
}

struct HiStudio {
    tabs: Vec<Tab>,
    active: usize,
    // 文件树
    root: Option<PathBuf>,
    tree_open_dirs: HashMap<PathBuf, bool>,
    explorer_input: String,
    save_path_input: String,
    // 底部面板
    bottom: BottomPanel,
    bottom_open: bool,
    output: String,
    problems: String,
    // 编译器路径
    hi_path: String,
    hic_path: String,
    use_hic: bool,
    // 状态
    status: String,
    status_is_error: bool,
    show_about: bool,
    // 轻量 LSP：符号索引 / 补全 / 跳转定义（含 use 模块跨文件）
    symbol_index: SymbolIndex,
    completion_open: bool,
    completion_query: String,
    goto_line: Option<usize>,
    editor_scroll: f32,
    /// 标准库目录（解析 use "name" -> name.hi）
    stdlib_dir: Option<PathBuf>,
}

impl HiStudio {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configure_fonts(cc);
        configure_theme(cc);

        let exe = std::env::current_exe().unwrap_or_default();
        let exe_dir = exe.parent().unwrap_or(Path::new("."));
        // 常用布局：IDE 在 <root>/ide/histudio-rs/target/release，编译器在 <root>/bin
        let mut cand = exe_dir.to_path_buf();
        for _ in 0..4 {
            cand = cand.parent().map(|p| p.to_path_buf()).unwrap_or(cand);
        }
        // 双平台混合包中无后缀文件是 Linux ELF：Windows 上必须优先取 .exe 版本
        let ext = if cfg!(windows) { ".exe" } else { "" };
        let hi_default = find_first_existing(&[
            exe_dir.join(format!("hi_v0.1.18{ext}")),
            exe_dir.join(format!("../bin/hi_v0.1.18{ext}")),
            cand.join(format!("bin/hi_v0.1.18{ext}")),
            PathBuf::from(format!("bin/hi_v0.1.18{ext}")),
            exe_dir.join(format!("hi{ext}")),
            exe_dir.join(format!("../bin/hi{ext}")),
            cand.join(format!("bin/hi{ext}")),
            PathBuf::from(format!("bin/hi{ext}")),
            PathBuf::from("hi"),
        ]);
        let hic_default = find_first_existing(&[
            exe_dir.join(format!("hic_v0.1.18{ext}")),
            exe_dir.join(format!("../bin/hic_v0.1.18{ext}")),
            cand.join(format!("bin/hic_v0.1.18{ext}")),
            PathBuf::from(format!("bin/hic_v0.1.18{ext}")),
            exe_dir.join(format!("hic{ext}")),
            exe_dir.join(format!("../bin/hic{ext}")),
            cand.join(format!("bin/hic{ext}")),
            PathBuf::from(format!("bin/hic{ext}")),
            PathBuf::from("hic"),
        ]);

        // stdlib 目录候选：与编译器布局一致（<root>/stdlib）
        let stdlib_dir = [exe_dir.join("../stdlib"), exe_dir.join("stdlib"), cand.join("stdlib"), PathBuf::from("stdlib")]
            .into_iter().find(|p| p.is_dir());

        let mut app = Self {
            tabs: Vec::new(),
            active: 0,
            root: None,
            tree_open_dirs: HashMap::new(),
            explorer_input: String::new(),
            save_path_input: String::new(),
            bottom: BottomPanel::Output,
            bottom_open: true,
            output: String::new(),
            problems: String::new(),
            hi_path: hi_default,
            hic_path: hic_default,
            use_hic: false,
            status: "就绪".into(),
            status_is_error: false,
            show_about: false,
            symbol_index: SymbolIndex::default(),
            completion_open: false,
            completion_query: String::new(),
            goto_line: None,
            editor_scroll: 0.0,
            stdlib_dir,
        };
        // 命令行参数打开文件：histudio file1.hi [file2.hi ...]
        let cli_files: Vec<PathBuf> = std::env::args_os().skip(1)
            .map(PathBuf::from).filter(|p| p.is_file()).collect();
        if cli_files.is_empty() {
            app.new_tab();
        } else {
            // 移除初始空标签，逐个打开命令行文件
            app.tabs.clear();
            for f in &cli_files {
                app.open_file(f);
            }
            if let Some(first) = cli_files.first() {
                if let Some(parent) = first.parent() {
                    app.explorer_input = parent.to_string_lossy().to_string();
                    app.root = Some(parent.to_path_buf());
                }
                app.active = 0;
            }
        }
        app
    }

    fn compiler(&self) -> &str {
        if self.use_hic { &self.hic_path } else { &self.hi_path }
    }

    fn new_tab(&mut self) {
        self.tabs.push(Tab {
            title: "未命名.hi".into(),
            path: None,
            content: String::new(),
            dirty: false,
        });
        self.active = self.tabs.len() - 1;
    }

    fn open_file(&mut self, path: &Path) {
        // 已打开则激活
        if let Some(i) = self.tabs.iter().position(|t| t.path.as_deref() == Some(path)) {
            self.active = i;
            return;
        }
        match std::fs::read_to_string(path) {
            Ok(content) => {
                let title = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                self.tabs.push(Tab {
                    title,
                    path: Some(path.to_path_buf()),
                    content,
                    dirty: false,
                });
                self.active = self.tabs.len() - 1;
                self.save_path_input = path.to_string_lossy().to_string();
                self.set_status(&format!("打开 {}", path.display()), false);
            }
            Err(e) => self.set_status(&format!("打开失败: {}", e), true),
        }
    }

    fn format_active(&mut self) {
        if self.tabs.is_empty() || self.active >= self.tabs.len() {
            return;
        }
        let src = self.tabs[self.active].content.clone();
        let fmt = format_code(&src);
        if fmt != src {
            self.tabs[self.active].content = fmt;
            self.tabs[self.active].dirty = true;
            self.set_status("已格式化：行首 Tab 转 4 空格、去行尾空白（可用 Ctrl+Z 撤销）", false);
        } else {
            self.set_status("代码格式已规范，无需调整", false);
        }
    }

    fn save_current(&mut self) {
        let (path, content) = match self.tabs.get(self.active) {
            Some(t) => (t.path.clone(), t.content.clone()),
            None => return,
        };
        if let Some(p) = path {
            match std::fs::write(&p, &content) {
                Ok(_) => {
                    if let Some(t) = self.tabs.get_mut(self.active) { t.dirty = false; }
                    self.set_status(&format!("已保存 {}", p.display()), false);
                }
                Err(e) => self.set_status(&format!("保存失败: {}", e), true),
            }
        } else {
            self.set_status("请先用「文件 → 另存为」指定路径", true);
        }
    }

    fn save_as(&mut self, path: &Path) {
        let content = self.tabs[self.active].content.clone();
        match std::fs::write(path, &content) {
            Ok(_) => {
                let title = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                let tab = &mut self.tabs[self.active];
                tab.path = Some(path.to_path_buf());
                tab.title = title;
                tab.dirty = false;
                self.save_path_input = path.to_string_lossy().to_string();
                self.set_status(&format!("已另存为 {}", path.display()), false);
            }
            Err(e) => self.set_status(&format!("另存为失败: {}", e), true),
        }
    }

    fn set_status(&mut self, s: &str, err: bool) {
        self.status = s.to_string();
        self.status_is_error = err;
    }

    /// 重建符号索引（含 use 模块的跨文件符号）。
    fn rebuild_index(&mut self) {
        self.symbol_index = SymbolIndex::rebuild_with(&self.tabs, self.stdlib_dir.as_ref());
    }

    /// 跳转到符号定义。若符号来自 use 模块（tab == usize::MAX），
    /// 则打开对应文件成为新标签后定位行号。
    fn goto_symbol(&mut self, sym: &symbols::Symbol) {
        if sym.tab == usize::MAX {
            if let Some(p) = sym.file.as_ref() {
                self.open_file(p);
            }
            self.goto_line = Some(sym.line);
            self.status = format!("跳转定义(use模块): {} :{}", sym.name, sym.line);
        } else {
            self.active = sym.tab;
            self.goto_line = Some(sym.line);
            self.status = format!("跳转定义: {} :{}", sym.name, sym.line);
        }
        self.status_is_error = false;
    }

    fn run_compiler(&mut self, check_only: bool) {
        // 若有路径则先保存
        if self.tabs.get(self.active).and_then(|t| t.path.clone()).is_some() {
            self.save_current();
        }
        let path = match self.tabs.get(self.active).and_then(|t| t.path.clone()) {
            Some(p) => p,
            None => {
                self.set_status("请先保存文件（Ctrl+S）再运行", true);
                return;
            }
        };
        let compiler = self.compiler().to_string();
        let mode = if check_only { "check" } else { "run" };
        let out = Command::new(&compiler).arg(mode).arg(&path).output();
        match out {
            Ok(o) => {
                let mut text = String::from_utf8_lossy(&o.stdout).to_string();
                let err = String::from_utf8_lossy(&o.stderr).to_string();
                if !err.is_empty() {
                    text.push_str("\n[stderr]\n");
                    text.push_str(&err);
                }
                if check_only {
                    self.problems = text;
                    self.bottom = BottomPanel::Problems;
                    self.bottom_open = true;
                    let ok = o.status.success();
                    self.set_status(if ok { "语法检查通过" } else { "语法检查发现问题" }, !ok);
                } else {
                    self.output = text;
                    self.bottom = BottomPanel::Output;
                    self.bottom_open = true;
                    let ok = o.status.success();
                    self.set_status(if ok { "运行完成" } else { "运行出错" }, !ok);
                }
            }
            Err(e) => {
                self.set_status(&format!("无法启动编译器 '{}': {}", compiler, e), true);
                self.output = format!("无法启动编译器 '{}': {}\n请在设置里指定 hi/hic 路径。", compiler, e);
                self.bottom = BottomPanel::Output;
                self.bottom_open = true;
            }
        }
    }

    // ---------- UI ----------
    fn ui_activity_bar(&mut self, ui: &mut egui::Ui) {
        ui.vertical(|ui| {
            ui.add_space(6.0);
            if ui.button("📁").clicked() { /* 资源管理器始终显示 */ }
            ui.separator();
            if ui.button("🔍").clicked() { self.set_status("搜索：请在文件树中浏览", false); }
            if ui.button("▶").clicked() { self.run_compiler(false); }
            if ui.button("✓").clicked() { self.run_compiler(true); }
        });
    }

    fn ui_explorer(&mut self, ui: &mut egui::Ui) {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.heading("资源管理器");
            });
            ui.separator();
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.explorer_input)
                    .hint_text("项目目录…").desired_width(150.0));
                if ui.button("打开").clicked() {
                    let p = PathBuf::from(&self.explorer_input);
                    if p.is_dir() {
                        self.root = Some(p);
                        self.set_status("已打开项目目录", false);
                    } else {
                        self.set_status("目录不存在", true);
                    }
                }
            });
            ui.separator();
            // 当前文件另存（自包含，跨平台可靠；不依赖系统对话框）
            ui.label("当前文件：");
            ui.add(egui::TextEdit::singleline(&mut self.save_path_input)
                .hint_text("d:/work/demo.hi").desired_width(150.0));
            ui.horizontal(|ui| {
                if ui.button("另存此路径").clicked() {
                    let p = PathBuf::from(&self.save_path_input);
                    if self.save_path_input.is_empty() {
                        self.set_status("请先输入保存路径", true);
                    } else {
                        self.save_as(&p);
                    }
                }
                if ui.button("保存 Ctrl+S").clicked() { self.save_current(); }
            });
            ui.separator();
            if let Some(root) = self.root.clone() {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let label = root.file_name().unwrap_or_default().to_string_lossy().to_string();
                    ui.label(format!("▾ {}", label));
                    self.render_dir(ui, &root, 1);
                });
            } else {
                ui.label("未打开项目目录");
                ui.label("可打开文件编辑；或输入目录后点「打开」");
            }
        });
    }

    fn render_dir(&mut self, ui: &mut egui::Ui, dir: &Path, depth: usize) {
        let entries = match std::fs::read_dir(dir) {
            Ok(e) => e,
            Err(_) => return,
        };
        let mut items: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
        items.sort_by(|a, b| {
            let ad = a.is_dir(); let bd = b.is_dir();
            if ad != bd { bd.cmp(&ad) } else { a.cmp(b) }
        });
        for p in items {
            let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
            if name.starts_with('.') || name == "target" || name == ".git" { continue; }
            let indent = (depth as f32) * 12.0;
            ui.add_space(0.0);
            let x = ui.cursor().left() + indent;
            let rect = ui.available_rect_before_wrap();
            let _ = rect;
            ui.horizontal(|ui| {
                ui.add_space(indent);
                if p.is_dir() {
                    let open = *self.tree_open_dirs.entry(p.clone()).or_insert(false);
                    let icon = if open { "▾" } else { "▸" };
                    if ui.button(format!("{} 📁 {}", icon, name)).clicked() {
                        let e = self.tree_open_dirs.entry(p.clone()).or_insert(false);
                        *e = !*e;
                    }
                } else {
                    let is_hi = name.ends_with(".hi");
                    let color = if is_hi { Color32::from_rgb(0x1A, 0x5A, 0x9C) } else { Color32::GRAY };
                    let btn = egui::Button::new(egui::RichText::new(name.clone()).color(color)).frame(false);
                    if ui.add(btn).clicked() && is_hi {
                        self.open_file(&p);
                    }
                }
                let _ = x;
            });
            if p.is_dir() && *self.tree_open_dirs.get(&p).unwrap_or(&false) {
                self.render_dir(ui, &p, depth + 1);
            }
        }
    }

    fn ui_tabbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            let mut close = None;
            for (i, tab) in self.tabs.iter().enumerate() {
                let selected = i == self.active;
                let label = format!("{}{}", if tab.dirty { "● " } else { "" }, tab.title);
                let btn = egui::Button::new(label)
                    .frame(true)
                    .fill(if selected { Color32::from_gray(0xFF) } else { Color32::from_gray(0xEC) })
                    .stroke(Stroke::new(1.0_f32, Color32::from_gray(0xC8)));
                if ui.add(btn).clicked() { self.active = i; }
                if ui.small_button("×").clicked() { close = Some(i); }
            }
            if ui.small_button("＋").clicked() { self.new_tab(); }
            if let Some(i) = close {
                if !self.tabs.is_empty() {
                    self.tabs.remove(i);
                    if self.active >= self.tabs.len() { self.active = self.tabs.len().saturating_sub(1); }
                    if self.tabs.is_empty() { self.new_tab(); }
                }
            }
        });
    }

    fn ui_editor(&mut self, ui: &mut egui::Ui) {
        if self.tabs.is_empty() { return; }
        let idx = self.active;
        let mut layouter = |ui: &egui::Ui, source: &str, wrap_width: f32| {
            highlight::highlight(ui, source, wrap_width)
        };
        let mut content = self.tabs[idx].content.clone();
        let changed = ui.add(
            egui::TextEdit::multiline(&mut content)
                .font(egui::TextStyle::Monospace)
                .desired_width(f32::INFINITY)
                .desired_rows(20)
                .layouter(&mut layouter)
                .code_editor()
        ).changed();
        if changed {
            self.tabs[idx].content = content;
            self.tabs[idx].dirty = true;
        }
    }

    /// 符号补全 / 跳转定义面板（轻量 LSP，基于本地符号索引）
    fn ui_symbols_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("符号");
                if ui.button(if self.completion_open { "关闭" } else { "补全" }).clicked() {
                    self.completion_open = !self.completion_open;
                    if self.completion_open {
                        self.rebuild_index();
                    }
                }
        });
        if !self.completion_open {
            return;
        }
        ui.add_space(4.0);
        ui.add(egui::TextEdit::singleline(&mut self.completion_query)
            .hint_text("输入符号前缀或 p. 成员 (Ctrl+Space)"));
        ui.add_space(4.0);
        let prefix = self.completion_query.clone();
        // 作用域感知：用当前活动标签推断光标所在函数（取补全前缀前的最后一个 def）。
        let cur_fn = self.tabs.get(self.active).and_then(|t| {
            symbols::function_at_line(&t.content, usize::MAX)
        });
        // 0.1.3 成员补全：查询含 '.' 时按变量类型查 struct 字段（p. -> Point 的字段）
        let mut member_type: Option<String> = None;
        let candidates = if let Some(dot) = prefix.rfind('.') {
            let var = prefix[..dot].trim();
            let fprefix = &prefix[dot + 1..];
            let ty = self.symbol_index.variable_type(var, cur_fn.as_deref())
                .or_else(|| if var.chars().next().map(|c| c.is_uppercase()).unwrap_or(false) { Some(var.to_string()) } else { None });
            match ty {
                Some(t) => {
                    member_type = Some(t.clone());
                    self.symbol_index.complete_member(&t, fprefix, 40)
                }
                None => Vec::new(),
            }
        } else {
            self.symbol_index.complete_in_scope(&prefix, cur_fn.as_deref(), 40)
        };
        if let Some(t) = &member_type {
            ui.colored_label(Color32::from_gray(0x60), format!("成员补全 · 类型 {}", t));
        }
        if candidates.is_empty() {
            ui.colored_label(Color32::from_gray(0x80), "无匹配符号");
        } else {
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                for sym in &candidates {
                    let kind = match sym.kind {
                        SymbolKind::Function => "ƒ",
                        SymbolKind::Struct => "S",
                        SymbolKind::Extern => "E",
                        SymbolKind::Enum => "e",
                        SymbolKind::Variable => "v",
                        SymbolKind::Parameter => "p",
                        SymbolKind::Field => "•",
                    };
                    // 显示类型/签名提示（语义增强）
                    let hint = match (&sym.signature, &sym.type_hint) {
                        (Some(sig), _) => sig.clone(),
                        (None, Some(ty)) => format!(": {}", ty),
                        (None, None) => String::new(),
                    };
                    let label = format!("{} {}{}", kind, sym.name, hint);
                    if ui.button(label).clicked() {
                        let sym = sym.clone();
                        self.goto_symbol(&sym);
                    }
                }
            });
        }
    }

    fn ui_bottom(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.bottom, BottomPanel::Problems, "问题");
            ui.selectable_value(&mut self.bottom, BottomPanel::Output, "输出");
            ui.selectable_value(&mut self.bottom, BottomPanel::Terminal, "终端");
            if ui.small_button(if self.bottom_open { "▼" } else { "▲" }).clicked() {
                self.bottom_open = !self.bottom_open;
            }
        });
        if self.bottom_open {
            ui.separator();
            egui::ScrollArea::vertical().show(ui, |ui| {
                let text = match self.bottom {
                    BottomPanel::Problems => &self.problems,
                    BottomPanel::Output => &self.output,
                    BottomPanel::Terminal => &self.output,
                };
                if text.is_empty() {
                    ui.label("（空）");
                } else {
                    ui.monospace(text);
                }
            });
        }
    }

    fn ui_menu(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        ui.horizontal(|ui| {
            ui.menu_button("文件", |ui| {
                if ui.button("新建 (Ctrl+N)").clicked() { self.new_tab(); ui.close_menu(); }
                if ui.button("保存 (Ctrl+S)").clicked() { self.save_current(); ui.close_menu(); }
                if ui.button("另存为…").clicked() {
                    let path = rfd_save();
                    if let Some(p) = path { self.save_as(&p); }
                    ui.close_menu();
                }
                if ui.button("退出").clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.menu_button("编辑", |ui| {
                if ui.button("格式化代码 (Ctrl+Shift+F)").clicked() { self.format_active(); ui.close_menu(); }
                ui.label("高亮/补全/成员补全与跳转定义随输入实时生效");
            });
            ui.menu_button("运行", |ui| {
                if ui.button("▶ 运行 (F5)").clicked() { self.run_compiler(false); ui.close_menu(); }
                if ui.button("✓ 语法检查 (F6)").clicked() { self.run_compiler(true); ui.close_menu(); }
            });
            ui.menu_button("编译器", |ui| {
                ui.horizontal(|ui| {
                    ui.label("使用:");
                    ui.radio_value(&mut self.use_hic, false, "hi (Rust)");
                    ui.radio_value(&mut self.use_hic, true, "hic (自举)");
                });
                ui.horizontal(|ui| { ui.label("hi :"); ui.add(egui::TextEdit::singleline(&mut self.hi_path).desired_width(220.0)); });
                ui.horizontal(|ui| { ui.label("hic:"); ui.add(egui::TextEdit::singleline(&mut self.hic_path).desired_width(220.0)); });
            });
            ui.menu_button("帮助", |ui| {
                if ui.button("关于 HiStudio").clicked() { self.show_about = true; ui.close_menu(); }
            });
        });
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        ctx.input_mut(|i| {
            use egui::Key;
            if i.consume_key(egui::Modifiers::CTRL, Key::S) {
                self.save_current();
            }
            if i.consume_key(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, Key::F) {
                self.format_active();
            }
            if i.consume_key(egui::Modifiers::CTRL, Key::N) {
                self.new_tab();
            }
            // Ctrl+Space：打开符号补全面板
            if i.consume_key(egui::Modifiers::CTRL, Key::Space) {
                self.rebuild_index();
                self.completion_open = true;
            }
        });
        // F12：跳转定义（用当前补全查询或选中词）
        if ctx.input(|i| i.key_pressed(egui::Key::F12)) {
            self.rebuild_index();
            if !self.completion_query.is_empty() {
                if let Some(sym) = self.symbol_index.find_definition(&self.completion_query).cloned() {
                    self.goto_symbol(&sym);
                }
            }
        }
        // F5 / F6 通过 raw key 检测
        let f5 = ctx.input(|i| i.key_pressed(egui::Key::F5));
        let f6 = ctx.input(|i| i.key_pressed(egui::Key::F6));
        if f5 { self.run_compiler(false); }
        if f6 { self.run_compiler(true); }
    }
}

impl eframe::App for HiStudio {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.handle_shortcuts(ctx);

        // 顶部菜单
        egui::TopBottomPanel::top("menu").show(ctx, |ui| {
            ui.add_space(2.0);
            self.ui_menu(ui, frame);
        });

        // 状态栏
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                let color = if self.status_is_error { Color32::from_rgb(0xB0, 0x30, 0x30) } else { Color32::from_gray(0x40) };
                ui.colored_label(color, &self.status);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(format!("HiStudio 0.1.6 · {}", if self.use_hic { "hic" } else { "hi" }));
                    ui.label("UTF-8");
                });
            });
        });

        // 底部面板（输出/问题）
        if self.bottom_open {
            egui::TopBottomPanel::bottom("bottom_panel")
                .resizable(true)
                .default_height(180.0)
                .min_height(60.0)
                .show(ctx, |ui| self.ui_bottom(ui));
        } else {
            egui::TopBottomPanel::bottom("bottom_bar").show(ctx, |ui| {
                self.ui_bottom(ui);
            });
        }

        // 主体：活动栏 + 资源管理器 + 编辑区
        egui::CentralPanel::default().show(ctx, |ui| {
            let available = ui.available_size();
            ui.horizontal(|ui| {
                // 活动栏
                ui.allocate_ui_with_layout(
                    Vec2::new(36.0, available.y),
                    egui::Layout::top_down(egui::Align::Center),
                    |ui| self.ui_activity_bar(ui),
                );
                ui.separator();
                // 资源管理器 + 符号面板
                ui.allocate_ui_with_layout(
                    Vec2::new(230.0, available.y),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        self.ui_explorer(ui);
                        ui.separator();
                        self.ui_symbols_panel(ui);
                    },
                );
                ui.separator();
                // 编辑区
                ui.vertical(|ui| {
                    self.ui_tabbar(ui);
                    ui.separator();
                    // 跳转定义：把目标行滚入视野（行高约 16px，留 4 行余量）
                    if let Some(line) = self.goto_line.take() {
                        self.editor_scroll = ((line as f32) * 16.0 - 64.0).max(0.0);
                    }
                    egui::ScrollArea::both()
                        .vertical_scroll_offset(self.editor_scroll)
                        .show(ui, |ui| {
                            self.ui_editor(ui);
                        });
                });
            });
        });

        // 关于对话框
        if self.show_about {
            egui::Window::new("关于 HiStudio")
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label("HiStudio v0.1.6");
                    ui.label("Hi 语言桌面 IDE · 纯 Rust 原生实现");
                    ui.label("功能：多标签编辑、语法高亮、项目文件树、作用域/成员补全、F5 运行、F6 语法检查");
                    ui.label("主题：白灰简洁 · 微软雅黑");
                    ui.separator();
                    ui.label("后端可切换 hi(Rust 生产编译器) / hic(Hi 自写编译器)");
                    if ui.button("关闭").clicked() { self.show_about = false; }
                });
        }
    }
}

fn configure_fonts(cc: &eframe::CreationContext<'_>) {
    let mut fonts = egui::FontDefinitions::default();
    // 只在字体文件确实存在时注册并设为首选；否则保留 egui 默认字体，
    // 避免引用未注册的字体名导致 epaint panic。
    // Windows: 微软雅黑；Linux: 尝试常见中文字体；都没有则用默认。
    let candidates: &[(&str, &str)] = &[
        ("msyh", "C:/Windows/Fonts/msyh.ttc"),
        ("msyh", "C:/Windows/Fonts/msyh.ttf"),
        ("cjk", "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc"),
        ("cjk", "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc"),
        ("cjk", "/usr/share/fonts/truetype/arphic/uming.ttc"),
        ("dejavu", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
    ];
    let mut registered: Option<String> = None;
    for (key, path) in candidates.iter() {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert((*key).to_owned(), egui::FontData::from_owned(bytes).into());
            registered = Some((*key).to_owned());
            break;
        }
    }
    if let Some(key) = registered {
        fonts.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, key.clone());
        fonts.families.get_mut(&FontFamily::Monospace).unwrap().insert(0, key);
    }
    cc.egui_ctx.set_fonts(fonts);
}

fn configure_theme(cc: &eframe::CreationContext<'_>) {
    let mut visuals = egui::Visuals::light();
    visuals.window_fill = Color32::from_gray(0xFA);
    visuals.panel_fill = Color32::from_gray(0xF5);
    visuals.extreme_bg_color = Color32::from_gray(0xFF);
    visuals.widgets.noninteractive.bg_fill = Color32::from_gray(0xEE);
    visuals.widgets.inactive.bg_fill = Color32::from_gray(0xE4);
    visuals.widgets.active.bg_fill = Color32::from_gray(0xD0);
    visuals.widgets.hovered.bg_fill = Color32::from_gray(0xDC);
    visuals.selection.bg_fill = Color32::from_rgb(0xC0, 0xD8, 0xF0);
    cc.egui_ctx.set_visuals(visuals);
}

fn find_first_existing(cands: &[PathBuf]) -> String {
    for p in cands {
        if p.exists() { return p.to_string_lossy().to_string(); }
    }
    cands.last().map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|| "hi".into())
}

/// 原生“另存为”对话框。
fn rfd_save() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter("Hi 源文件", &["hi"])
        .add_filter("所有文件", &["*"])
        .set_file_name("untitled.hi")
        .save_file()
}

fn main() {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("HiStudio 0.1.6 — Hi 语言 IDE")
            .with_inner_size(Vec2::new(1280.0, 800.0))
            .with_min_inner_size(Vec2::new(800.0, 500.0)),
        ..Default::default()
    };
    let _ = eframe::run_native(
        "HiStudio",
        options,
        Box::new(|cc| Ok(Box::new(HiStudio::new(cc)))),
    );
}


/// 源码格式化（纯 std，独立可测）：行首 Tab 展开为 4 空格、去除行尾空白/CR，
/// 非空代码保证末尾单个换行。返回格式化后的新字符串。
pub fn format_code(src: &str) -> String {
    let mut out = String::with_capacity(src.len() + 16);
    for raw_line in src.split('\n') {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        let trimmed_end = line.trim_end_matches([' ', '\t']);
        let mut lead_end = 0usize;
        for (idx, ch) in trimmed_end.char_indices() {
            if ch == ' ' || ch == '\t' {
                lead_end = idx + ch.len_utf8();
            } else {
                break;
            }
        }
        let (lead, rest) = trimmed_end.split_at(lead_end);
        for ch in lead.chars() {
            if ch == '\t' {
                out.push_str("    ");
            } else {
                out.push(ch);
            }
        }
        out.push_str(rest);
        out.push('\n');
    }
    while out.ends_with("\n\n") && !src.ends_with("\n\n") {
        out.pop();
    }
    if src.is_empty() {
        return String::new();
    }
    out
}

#[cfg(test)]
mod fmt_tests {
    #[test]
    fn fmt_expands_tabs_and_strips_trailing() {
        let input = "def main():\r\n\tx = 1   \t\n\t\treturn x\n";
        let want = "def main():\n    x = 1\n        return x\n";
        assert_eq!(super::format_code(input), want);
    }

    #[test]
    fn fmt_empty_unchanged() {
        assert_eq!(super::format_code(""), "");
    }
}
