use crate::error::RuntimeError;
use crate::value::Variant;
use std::collections::HashMap;
use wb_syntax::{ControlDef, FormDef, PropValue};

#[derive(Debug, Clone)]
pub enum DrawCommand {
    PSet {
        x: f32,
        y: f32,
        color: u32,
    },
    Line {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        color: u32,
        filled_box: bool,
        box_only: bool,
    },
    Circle {
        cx: f32,
        cy: f32,
        radius: f32,
        color: u32,
    },
    PrintText {
        x: f32,
        y: f32,
        text: String,
        color: u32,
    },
}

#[derive(Debug, Clone)]
pub struct GridData {
    pub rows: usize,
    pub cols: usize,
    pub fixed_rows: usize,
    pub fixed_cols: usize,
    pub cur_row: usize,
    pub cur_col: usize,
    pub cells: Vec<Vec<String>>,
    pub col_widths: Vec<f32>,
    pub col_captions: Vec<String>,
    pub allow_update: bool,
    pub allow_add_new: bool,
    pub allow_delete: bool,
}

impl Default for GridData {
    fn default() -> Self {
        Self::new(4, 4)
    }
}

impl GridData {
    pub fn new(rows: usize, cols: usize) -> Self {
        let rows = rows.max(1);
        let cols = cols.max(1);
        let mut cells = vec![vec![String::new(); cols]; rows];
        let mut col_captions = Vec::with_capacity(cols);
        for (c, cell) in cells[0].iter_mut().enumerate().take(cols) {
            let cap = format!("Col {}", c + 1);
            *cell = cap.clone();
            col_captions.push(cap);
        }
        Self {
            rows,
            cols,
            fixed_rows: 1,
            fixed_cols: 0,
            cur_row: 1.min(rows - 1),
            cur_col: 0,
            cells,
            col_widths: vec![96.0; cols],
            col_captions,
            allow_update: true,
            allow_add_new: false,
            allow_delete: false,
        }
    }

    pub fn resize(&mut self, new_rows: usize, new_cols: usize) {
        let nr = new_rows.max(1);
        let nc = new_cols.max(1);
        self.cells.resize_with(nr, || vec![String::new(); nc]);
        for row in &mut self.cells {
            row.resize(nc, String::new());
        }
        self.col_widths.resize(nc, 96.0);
        while self.col_captions.len() < nc {
            self.col_captions.push(format!("Col {}", self.col_captions.len() + 1));
        }
        self.col_captions.truncate(nc);
        self.rows = nr;
        self.cols = nc;
        self.cur_row = self.cur_row.min(nr - 1);
        self.cur_col = self.cur_col.min(nc - 1);
    }

    pub fn get_cell(&self, r: usize, c: usize) -> String {
        self.cells
            .get(r)
            .and_then(|row| row.get(c))
            .cloned()
            .unwrap_or_default()
    }

    pub fn set_cell(&mut self, r: usize, c: usize, val: String) {
        if r >= self.rows || c >= self.cols {
            self.resize((r + 1).max(self.rows), (c + 1).max(self.cols));
        }
        self.cells[r][c] = val;
    }

    pub fn add_item(&mut self, tab_row: &str, index: Option<usize>) {
        let mut vals: Vec<String> = tab_row.split('\t').map(|s| s.to_string()).collect();
        if vals.len() > self.cols {
            self.resize(self.rows, vals.len());
        }
        vals.resize(self.cols, String::new());
        let pos = index.unwrap_or(self.cells.len()).min(self.cells.len());
        self.cells.insert(pos, vals);
        self.rows = self.cells.len();
    }

    pub fn remove_item(&mut self, index: usize) -> bool {
        if index < self.cells.len() && self.cells.len() > 1 {
            self.cells.remove(index);
            self.rows = self.cells.len();
            self.cur_row = self.cur_row.min(self.rows - 1);
            true
        } else {
            false
        }
    }

    pub fn clear(&mut self) {
        for r in self.fixed_rows..self.cells.len() {
            for c in 0..self.cols {
                self.cells[r][c].clear();
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct LvColumn {
    pub key: String,
    pub text: String,
    pub width: f32,
}

#[derive(Debug, Clone)]
pub struct LvItem {
    pub key: String,
    pub text: String,
    pub sub_items: Vec<String>,
    pub selected: bool,
    pub checked: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ListViewData {
    pub columns: Vec<LvColumn>,
    pub items: Vec<LvItem>,
    pub selected_idx: Option<usize>,
}

pub fn is_tab_control(control_type: &str) -> bool {
    matches!(
        control_type.to_ascii_lowercase().as_str(),
        "mscomctllib.tabstrip" | "tabstrip" | "tabdlg.sstab" | "sstab"
    )
}

#[derive(Debug, Clone)]
pub struct TvNode {
    pub id: usize,
    pub parent_id: Option<usize>,
    pub key: String,
    pub text: String,
    pub expanded: bool,
    pub checked: bool,
}

#[derive(Debug, Clone, Default)]
pub struct TreeViewData {
    pub nodes: Vec<TvNode>,
    pub selected_id: Option<usize>,
    pub next_id: usize,
}

#[derive(Debug, Clone)]
pub struct TabItem {
    pub key: String,
    pub caption: String,
}

#[derive(Debug, Clone)]
pub struct StatusPanelItem {
    pub key: String,
    pub text: String,
    pub width: f32,
}

#[derive(Debug, Clone)]
pub struct RuntimeControl {
    pub id: usize,
    pub control_type: String,
    pub name: String,
    pub index: Option<i64>,
    pub parent_name: Option<String>,
    pub props: HashMap<String, Variant>,
    pub list_items: Vec<String>,
    pub list_selected: Vec<bool>,
    pub draw_commands: Vec<DrawCommand>,
    pub cursor_x: f32,
    pub cursor_y: f32,
    pub loaded_dynamically: bool,
    pub grid: GridData,
    pub list_view: ListViewData,
    pub tree_view: TreeViewData,
    pub tabs: Vec<TabItem>,
    pub selected_tab: usize,
    pub status_panels: Vec<StatusPanelItem>,
    pub data_record_pos: i64,
    pub data_record_count: usize,
    pub wolf_component: Option<crate::value::Shared<crate::wolfkit::WolfComponentInstance>>,
}

impl RuntimeControl {
    pub fn from_def(id: usize, def: &ControlDef, parent_name: Option<String>) -> Self {
        let mut props = HashMap::new();
        // Standard defaults
        props.insert("enabled".to_string(), Variant::Bool(true));
        props.insert("visible".to_string(), Variant::Bool(true));
        props.insert("causesvalidation".to_string(), Variant::Bool(true));
        props.insert("datasource".to_string(), Variant::String(String::new()));
        props.insert("datafield".to_string(), Variant::String(String::new()));
        props.insert("left".to_string(), Variant::Long(0));
        props.insert("top".to_string(), Variant::Long(0));
        props.insert("width".to_string(), Variant::Long(1215));
        props.insert("height".to_string(), Variant::Long(375));
        props.insert("tag".to_string(), Variant::String(String::new()));
        props.insert("caption".to_string(), Variant::String(String::new()));
        props.insert("text".to_string(), Variant::String(String::new()));
        props.insert("value".to_string(), Variant::Long(0));
        props.insert("alignment".to_string(), Variant::Long(0));
        props.insert("borderstyle".to_string(), Variant::Long(1));
        props.insert("multiline".to_string(), Variant::Bool(false));
        props.insert("passwordchar".to_string(), Variant::String(String::new()));
        props.insert("interval".to_string(), Variant::Long(0));
        props.insert("min".to_string(), Variant::Long(0));
        props.insert("max".to_string(), Variant::Long(100));
        props.insert("listindex".to_string(), Variant::Long(-1));
        props.insert("shape".to_string(), Variant::Long(0));
        props.insert("backstyle".to_string(), Variant::Long(1));
        props.insert("backcolor".to_string(), Variant::Long(-2147483633)); // &H8000000F
        props.insert("forecolor".to_string(), Variant::Long(-2147483630)); // &H80000012
        props.insert("fontsize".to_string(), Variant::Double(9.0));
        props.insert("fontname".to_string(), Variant::String("Sans".to_string()));
        props.insert("fontbold".to_string(), Variant::Bool(false));
        props.insert("fontitalic".to_string(), Variant::Bool(false));
        props.insert("fontunderline".to_string(), Variant::Bool(false));
        props.insert("fontstrikethru".to_string(), Variant::Bool(false));
        props.insert("tooltiptext".to_string(), Variant::String(String::new()));
        props.insert("helpcontextid".to_string(), Variant::Long(0));
        props.insert("usemnemonic".to_string(), Variant::Bool(true));
        props.insert("tabindex".to_string(), Variant::Long(0));
        props.insert("tabstop".to_string(), Variant::Bool(true));
        props.insert("locked".to_string(), Variant::Bool(false));
        props.insert("maxlength".to_string(), Variant::Long(0));
        props.insert("scrollbars".to_string(), Variant::Long(0));
        props.insert("hideselection".to_string(), Variant::Bool(true));
        props.insert("appearance".to_string(), Variant::Long(1));
        props.insert("autosize".to_string(), Variant::Bool(false));
        props.insert("wordwrap".to_string(), Variant::Bool(false));
        props.insert("sorted".to_string(), Variant::Bool(false));
        props.insert("multiselect".to_string(), Variant::Long(0));
        props.insert("columns".to_string(), Variant::Long(0));
        props.insert("integralheight".to_string(), Variant::Bool(true));
        props.insert("default".to_string(), Variant::Bool(false));
        props.insert("cancel".to_string(), Variant::Bool(false));
        props.insert("style".to_string(), Variant::Long(0));
        props.insert("smallchange".to_string(), Variant::Long(1));
        props.insert("largechange".to_string(), Variant::Long(1));
        props.insert("mousepointer".to_string(), Variant::Long(0));
        props.insert("align".to_string(), Variant::Long(0));
        props.insert("bordercolor".to_string(), Variant::Long(-2147483640));
        props.insert("borderwidth".to_string(), Variant::Long(1));
        props.insert("fillcolor".to_string(), Variant::Long(0));
        props.insert("fillstyle".to_string(), Variant::Long(1));
        props.insert("autoredraw".to_string(), Variant::Bool(false));
        props.insert("drawwidth".to_string(), Variant::Long(1));
        props.insert("scalemode".to_string(), Variant::Long(1));
        props.insert("checked".to_string(), Variant::Bool(false));
        props.insert("x1".to_string(), Variant::Long(0));
        props.insert("y1".to_string(), Variant::Long(0));
        props.insert("x2".to_string(), Variant::Long(1000));
        props.insert("y2".to_string(), Variant::Long(1000));

        if def.control_type.eq_ignore_ascii_case("VB.OptionButton") {
            props.insert("value".to_string(), Variant::Bool(false));
        }

        let mut grid = GridData::default();
        let mut list_view = ListViewData::default();
        let mut tree_view = TreeViewData::default();
        let mut tabs = Vec::new();
        let mut status_panels = Vec::new();

        match def.control_type.to_ascii_lowercase().as_str() {
            "vb.label" => {
                props.insert("borderstyle".to_string(), Variant::Long(0));
            }
            "vb.shape" => {
                props.insert("backstyle".to_string(), Variant::Long(0));
            }
            "vb.textbox" | "vb.listbox" | "vb.combobox" => {
                props.insert("backcolor".to_string(), Variant::Long(0x8000_0005u32 as i32));
            }
            "vb.hscrollbar" | "vb.vscrollbar" => {
                props.insert("largechange".to_string(), Variant::Long(10));
            }
            "msflexgridlib.msflexgrid" | "msflexgrid" | "msdatagridlib.datagrid" | "datagrid" => {
                props.insert("backcolor".to_string(), Variant::Long(0x8000_0005u32 as i32));
                props.insert("gridlines".to_string(), Variant::Bool(true));
                props.insert("rows".to_string(), Variant::Long(4));
                props.insert("cols".to_string(), Variant::Long(4));
                props.insert("fixedrows".to_string(), Variant::Long(1));
                props.insert("fixedcols".to_string(), Variant::Long(0));
                props.insert("allowaddnew".to_string(), Variant::Bool(false));
                props.insert("allowdelete".to_string(), Variant::Bool(false));
                props.insert("allowupdate".to_string(), Variant::Bool(true));
                props.insert("allowuserresizing".to_string(), Variant::Long(0));
                props.insert("selectionmode".to_string(), Variant::Long(0));
                props.insert("backcolorfixed".to_string(), Variant::Long(-2147483633));
                props.insert("columnheaders".to_string(), Variant::Bool(true));
                props.insert("recordselectors".to_string(), Variant::Bool(true));
            }
            "mscomctllib.listview" | "listview" => {
                props.insert("backcolor".to_string(), Variant::Long(0x8000_0005u32 as i32));
                props.insert("view".to_string(), Variant::Long(3));
                props.insert("gridlines".to_string(), Variant::Bool(true));
                props.insert("fullrowselect".to_string(), Variant::Bool(true));
                props.insert("checkboxes".to_string(), Variant::Bool(false));
                props.insert("labeledit".to_string(), Variant::Long(0));
                props.insert("hidecolumnheaders".to_string(), Variant::Bool(false));
                props.insert("sorted".to_string(), Variant::Bool(false));
                list_view.columns.push(LvColumn {
                    key: "col1".to_string(),
                    text: "Column 1".to_string(),
                    width: 120.0,
                });
            }
            "mscomctllib.treeview" | "treeview" => {
                props.insert("backcolor".to_string(), Variant::Long(0x8000_0005u32 as i32));
                props.insert("linestyle".to_string(), Variant::Long(1));
                props.insert("indentation".to_string(), Variant::Long(28));
                props.insert("pathseparator".to_string(), Variant::String("\\".to_string()));
                props.insert("checkboxes".to_string(), Variant::Bool(false));
                props.insert("labeledit".to_string(), Variant::Long(0));
                props.insert("hideselection".to_string(), Variant::Bool(true));
                props.insert("sorted".to_string(), Variant::Bool(false));
            }
            "mscomctllib.progressbar" | "progressbar" => {
                props.insert("min".to_string(), Variant::Long(0));
                props.insert("max".to_string(), Variant::Long(100));
                props.insert("value".to_string(), Variant::Long(0));
                props.insert("orientation".to_string(), Variant::Long(0));
                props.insert("scrolling".to_string(), Variant::Long(1));
            }
            "mscomctllib.slider" | "slider" => {
                props.insert("min".to_string(), Variant::Long(0));
                props.insert("max".to_string(), Variant::Long(10));
                props.insert("value".to_string(), Variant::Long(0));
                props.insert("smallchange".to_string(), Variant::Long(1));
                props.insert("largechange".to_string(), Variant::Long(2));
                props.insert("tickfrequency".to_string(), Variant::Long(1));
                props.insert("tickstyle".to_string(), Variant::Long(0));
                props.insert("orientation".to_string(), Variant::Long(0));
            }
            "mscomctllib.tabstrip" | "tabstrip" | "tabdlg.sstab" | "sstab" => {
                props.insert("multirow".to_string(), Variant::Bool(false));
                props.insert("placement".to_string(), Variant::Long(0));
                props.insert("style".to_string(), Variant::Long(0));
                props.insert("tabfixedwidth".to_string(), Variant::Long(0));
                props.insert("tabfixedheight".to_string(), Variant::Long(0));
                props.insert("tab".to_string(), Variant::Long(0));
                props.insert("tabcount".to_string(), Variant::Long(2));
                props.insert("tabcaptions".to_string(), Variant::String("Tab 1|Tab 2".to_string()));
                tabs.push(TabItem {
                    key: "tab1".to_string(),
                    caption: "Tab 1".to_string(),
                });
                tabs.push(TabItem {
                    key: "tab2".to_string(),
                    caption: "Tab 2".to_string(),
                });
            }
            "mscomctllib.statusbar" | "statusbar" => {
                props.insert("style".to_string(), Variant::Long(0));
                props.insert("simpletext".to_string(), Variant::String("Ready".to_string()));
                props.insert("paneltexts".to_string(), Variant::String("Ready".to_string()));
                status_panels.push(StatusPanelItem {
                    key: "p1".to_string(),
                    text: "Ready".to_string(),
                    width: 180.0,
                });
            }
            "inetctlsobjects.inet" | "inet" => {
                props.insert("protocol".to_string(), Variant::Long(4));
                props.insert("accesstype".to_string(), Variant::Long(0));
                props.insert("requesttimeout".to_string(), Variant::Long(30));
                props.insert("url".to_string(), Variant::String(String::new()));
                props.insert("remotehost".to_string(), Variant::String(String::new()));
                props.insert("remoteport".to_string(), Variant::Long(80));
                props.insert("username".to_string(), Variant::String(String::new()));
                props.insert("password".to_string(), Variant::String(String::new()));
                props.insert("proxy".to_string(), Variant::String(String::new()));
            }
            "mswinsocklib.winsock" | "winsock" => {
                props.insert("protocol".to_string(), Variant::Long(0));
                props.insert("remoteport".to_string(), Variant::Long(0));
                props.insert("localport".to_string(), Variant::Long(0));
                props.insert("remotehost".to_string(), Variant::String(String::new()));
            }
            "mscomdlg.commondialog" | "commondialog" => {
                props.insert("filter".to_string(), Variant::String("All Files (*.*)|*.*".to_string()));
                props.insert("dialogtitle".to_string(), Variant::String(String::new()));
                props.insert("filename".to_string(), Variant::String(String::new()));
                props.insert("defaultext".to_string(), Variant::String(String::new()));
                props.insert("initdir".to_string(), Variant::String(String::new()));
                props.insert("filterindex".to_string(), Variant::Long(1));
                props.insert("flags".to_string(), Variant::Long(0));
                props.insert("maxfilesize".to_string(), Variant::Long(256));
                props.insert("cancelerror".to_string(), Variant::Bool(false));
            }
            "shdocvwctl.webbrowser" | "shdocvw.webbrowser" | "vb.webbrowser" | "webbrowser" => {
                props.insert("url".to_string(), Variant::String(String::new()));
                props.insert("locationurl".to_string(), Variant::String("about:blank".to_string()));
                props.insert("locationname".to_string(), Variant::String("Blank Page".to_string()));
                props.insert("homeurl".to_string(), Variant::String("https://wolfbasic.com/".to_string()));
                props.insert("addressbar".to_string(), Variant::Bool(true));
                props.insert("toolbar".to_string(), Variant::Bool(true));
                props.insert("statusbar".to_string(), Variant::Bool(true));
                props.insert("silent".to_string(), Variant::Bool(false));
                props.insert("offline".to_string(), Variant::Bool(false));
                props.insert("busy".to_string(), Variant::Bool(false));
                props.insert("readystate".to_string(), Variant::Long(4));
                props.insert("statustext".to_string(), Variant::String("Ready".to_string()));
            }
            "vb.data" | "data" | "msadodclib.adodc" | "adodc" => {
                props.insert("caption".to_string(), Variant::String(def.name.clone()));
                props.insert("connect".to_string(), Variant::String(String::new()));
                props.insert("connectionstring".to_string(), Variant::String(String::new()));
                props.insert("databasename".to_string(), Variant::String(String::new()));
                props.insert("recordsource".to_string(), Variant::String(String::new()));
                props.insert("headers".to_string(), Variant::String(String::new()));
                props.insert("method".to_string(), Variant::String("GET".to_string()));
                props.insert("username".to_string(), Variant::String(String::new()));
                props.insert("password".to_string(), Variant::String(String::new()));
                props.insert("readonly".to_string(), Variant::Bool(false));
                props.insert("bofaction".to_string(), Variant::Long(0));
                props.insert("eofaction".to_string(), Variant::Long(0));
            }
            _ => {}
        }

        let wolf_component = crate::wolfkit::try_create_wolf_component(&def.control_type);
        if let Some(norm) = crate::wolfkit::normalize_wolf_type_name(&def.control_type) {
            seed_wolf_control_defaults(norm, &mut props);
        }

        let mut index = None;
        for (k, v) in &def.properties {
            let low = k.to_ascii_lowercase();
            if low == "index" {
                index = v.as_i64();
            }
            if let PropValue::SubProps(sub) = v {
                if low == "font" {
                    apply_font_subprops(&mut props, sub);
                }
            } else if is_bool_control_prop(&low)
                && let Some(b) = v.as_bool()
            {
                props.insert(low, Variant::Bool(b));
            } else {
                props.insert(low, prop_to_variant(v));
            }
        }

        if let Some(ref wc) = wolf_component {
            let mut inst = wc.borrow_mut();
            for k in def.properties.keys() {
                let low = k.to_ascii_lowercase();
                if matches!(
                    low.as_str(),
                    "left"
                        | "top"
                        | "width"
                        | "height"
                        | "index"
                        | "tag"
                        | "tabindex"
                        | "tabstop"
                        | "visible"
                        | "enabled"
                        | "causesvalidation"
                        | "datasource"
                        | "datafield"
                        | "tooltiptext"
                        | "helpcontextid"
                ) {
                    continue;
                }
                if let Some(val) = props.get(&low).cloned() {
                    let _ = inst.set_prop(k, val);
                }
            }
        }

        let mut list_items = Vec::new();
        let mut list_selected = Vec::new();
        let mut selected_tab = 0usize;

        let ty_low = def.control_type.to_ascii_lowercase();
        if is_tab_control(&ty_low) {
            let (parsed_tabs, sel) = parse_tabs_from_def(def, &mut props);
            tabs = parsed_tabs;
            selected_tab = sel;
            sync_tab_props(&tabs, selected_tab, &mut props);
        } else if matches!(ty_low.as_str(), "vb.listbox" | "vb.combobox") {
            let raw_list = props
                .get("list")
                .map(Variant::to_vb_string)
                .unwrap_or_default();
            if !raw_list.is_empty() {
                list_items = parse_item_list(&raw_list);
                if props.get("sorted").and_then(|v| v.to_bool().ok()).unwrap_or(false) {
                    list_items.sort_by_key(|a| a.to_ascii_lowercase());
                }
            }
            list_selected = vec![false; list_items.len()];
            let li = props
                .get("listindex")
                .and_then(|v| v.to_i64().ok())
                .unwrap_or(-1);
            if li >= 0 && (li as usize) < list_items.len() {
                let ui = li as usize;
                list_selected[ui] = true;
                let cur_text = props.get("text").map(Variant::to_vb_string).unwrap_or_default();
                if cur_text.is_empty() {
                    props.insert("text".to_string(), Variant::String(list_items[ui].clone()));
                }
            }
        } else if matches!(ty_low.as_str(), "mscomctllib.statusbar" | "statusbar") {
            if let Some(parsed_panels) = parse_panels_from_def(def) {
                status_panels = parsed_panels;
            } else if let Some(st) = def.get_prop("SimpleText").and_then(PropValue::as_str)
                && !st.is_empty()
                && let Some(p0) = status_panels.first_mut()
            {
                p0.text = st.to_string();
            }
            let joined = status_panels
                .iter()
                .map(|p| p.text.as_str())
                .collect::<Vec<_>>()
                .join("|");
            props.insert("paneltexts".to_string(), Variant::String(joined));
        } else if matches!(ty_low.as_str(), "mscomctllib.listview" | "listview") {
            let col_raw = props
                .get("columnlist")
                .map(Variant::to_vb_string)
                .unwrap_or_default();
            if !col_raw.trim().is_empty() {
                apply_listview_column_list(&mut list_view, &col_raw);
            }
            let item_raw = props
                .get("itemlist")
                .map(Variant::to_vb_string)
                .unwrap_or_default();
            if !item_raw.trim().is_empty() {
                apply_listview_item_list(&mut list_view, &item_raw);
            }
            if props.get("sorted").and_then(|v| v.to_bool().ok()).unwrap_or(false) {
                list_view
                    .items
                    .sort_by_key(|it| it.text.to_ascii_lowercase());
            }
        } else if matches!(ty_low.as_str(), "mscomctllib.treeview" | "treeview") {
            let node_raw = props
                .get("nodelist")
                .map(Variant::to_vb_string)
                .unwrap_or_default();
            if !node_raw.trim().is_empty() {
                apply_treeview_node_list(&mut tree_view, &node_raw);
            }
            if props.get("sorted").and_then(|v| v.to_bool().ok()).unwrap_or(false) {
                sort_tree_nodes(&mut tree_view.nodes);
            }
        }

        let rows = props.get("rows").and_then(|v| v.to_i64().ok()).unwrap_or(4).max(1) as usize;
        let cols = props.get("cols").and_then(|v| v.to_i64().ok()).unwrap_or(4).max(1) as usize;
        let fixed_rows = props.get("fixedrows").and_then(|v| v.to_i64().ok()).unwrap_or(1).max(0) as usize;
        let fixed_cols = props.get("fixedcols").and_then(|v| v.to_i64().ok()).unwrap_or(0).max(0) as usize;
        if rows != 4 || cols != 4 {
            grid.resize(rows, cols);
        }
        grid.fixed_rows = fixed_rows;
        grid.fixed_cols = fixed_cols;
        grid.allow_add_new = props.get("allowaddnew").and_then(|v| v.to_bool().ok()).unwrap_or(false);
        grid.allow_delete = props.get("allowdelete").and_then(|v| v.to_bool().ok()).unwrap_or(false);
        grid.allow_update = props.get("allowupdate").and_then(|v| v.to_bool().ok()).unwrap_or(true);

        Self {
            id,
            control_type: def.control_type.clone(),
            name: def.name.clone(),
            index,
            parent_name,
            props,
            list_items,
            list_selected,
            draw_commands: Vec::new(),
            cursor_x: 0.0,
            cursor_y: 0.0,
            loaded_dynamically: false,
            grid,
            list_view,
            tree_view,
            tabs,
            selected_tab,
            status_panels,
            data_record_pos: 0,
            data_record_count: 0,
            wolf_component,
        }
    }

    pub fn default_prop_name(&self) -> &'static str {
        if crate::wolfkit::normalize_wolf_type_name(&self.control_type) == Some("stringbuilder") {
            return "__default__";
        }
        match self.control_type.to_ascii_lowercase().as_str() {
            "vb.textbox" | "msflexgridlib.msflexgrid" | "msflexgrid"
            | "msdatagridlib.datagrid" | "datagrid" => "text",
            "vb.label" | "vb.frame" | "vb.menu" => "caption",
            "vb.checkbox" | "vb.optionbutton" | "vb.hscrollbar" | "vb.vscrollbar"
            | "mscomctllib.progressbar" | "progressbar" | "mscomctllib.slider" | "slider" => "value",
            "vb.combobox" | "vb.listbox" => "text",
            "vb.timer" => "enabled",
            "shdocvwctl.webbrowser" | "shdocvw.webbrowser" | "vb.webbrowser" | "webbrowser" => "locationurl",
            _ => "caption",
        }
    }

    pub fn get_prop(&self, member: &str) -> Variant {
        let key = resolve_prop_key(self.default_prop_name(), member).to_ascii_lowercase();
        if let Some(ref wc) = self.wolf_component
            && !matches!(
                key.as_str(),
                "name" | "index" | "tag" | "left" | "top" | "width" | "height"
            )
            && let Ok(v) = wc.borrow_mut().call_or_get(member, &[])
        {
            return v;
        }
        match key.as_str() {
            "name" => Variant::String(self.name.clone()),
            "index" => match self.index {
                Some(i) => Variant::Integer(i as i16),
                None => Variant::Empty,
            },
            "listcount" => Variant::Long(self.list_items.len() as i32),
            "selcount" => {
                let n = self.list_selected.iter().filter(|&&b| b).count();
                Variant::Long(n as i32)
            }
            "tab" if is_tab_control(&self.control_type) => Variant::Long(self.selected_tab as i32),
            "tabcount" if is_tab_control(&self.control_type) => {
                Variant::Long(self.tabs.len() as i32)
            }
            "tabcaptions" if is_tab_control(&self.control_type) => Variant::String(
                self.tabs
                    .iter()
                    .map(|t| t.caption.as_str())
                    .collect::<Vec<_>>()
                    .join("|"),
            ),
            "caption" if is_tab_control(&self.control_type) => Variant::String(
                self.tabs
                    .get(self.selected_tab)
                    .map(|t| t.caption.clone())
                    .unwrap_or_default(),
            ),
            "rows" => Variant::Long(self.grid.rows as i32),
            "cols" => Variant::Long(self.grid.cols as i32),
            "fixedrows" => Variant::Long(self.grid.fixed_rows as i32),
            "fixedcols" => Variant::Long(self.grid.fixed_cols as i32),
            "row" => Variant::Long(self.grid.cur_row as i32),
            "col" => Variant::Long(self.grid.cur_col as i32),
            "text"
                if self.control_type.eq_ignore_ascii_case("MSFlexGridLib.MSFlexGrid")
                    || self.control_type.eq_ignore_ascii_case("MSFlexGrid")
                    || self.control_type.eq_ignore_ascii_case("MSDataGridLib.DataGrid")
                    || self.control_type.eq_ignore_ascii_case("DataGrid") =>
            {
                Variant::String(self.grid.get_cell(self.grid.cur_row, self.grid.cur_col))
            }
            _ => self.props.get(&key).cloned().unwrap_or(Variant::Empty),
        }
    }

    pub fn set_prop(&mut self, member: &str, val: Variant) -> Result<(), RuntimeError> {
        let key = resolve_prop_key(self.default_prop_name(), member).to_ascii_lowercase();
        match key.as_str() {
            "left" | "top" | "width" | "height" | "interval" | "min" | "max"
            | "alignment" | "borderstyle" | "shape" | "backstyle" | "x1" | "y1" | "x2" | "y2"
            | "bofaction" | "eofaction" | "protocol" | "remoteport" | "localport"
            | "requesttimeout" | "style" | "tabindex" | "maxlength" | "scrollbars"
            | "appearance" | "multiselect" | "columns" | "smallchange" | "largechange"
            | "mousepointer" | "align" | "borderwidth" | "fillstyle" | "drawwidth"
            | "scalemode" | "helpcontextid" | "allowuserresizing" | "selectionmode"
            | "labeledit" | "linestyle" | "indentation" | "placement" | "tabfixedwidth"
            | "tabfixedheight" | "scrolling" | "tickstyle" | "tickfrequency" | "accesstype"
            | "filterindex" | "flags" | "maxfilesize" | "view" | "orientation" => {
                self.props.insert(key, Variant::Long(val.to_long()?));
            }
            "listindex" => {
                let idx = val.to_long()?;
                self.props.insert(key, Variant::Long(idx));
                if self.list_selected.len() != self.list_items.len() {
                    self.list_selected.resize(self.list_items.len(), false);
                }
                if self.get_i64("multiselect", 0) == 0 {
                    self.list_selected.fill(false);
                }
                if idx >= 0 && (idx as usize) < self.list_items.len() {
                    let ui = idx as usize;
                    self.list_selected[ui] = true;
                    let t = self.list_items[ui].clone();
                    self.props.insert("text".to_string(), Variant::String(t));
                }
            }
            "tab" if is_tab_control(&self.control_type) => {
                let max_idx = self.tabs.len().saturating_sub(1);
                let idx = (val.to_long()?.max(0) as usize).min(max_idx);
                self.selected_tab = idx;
                sync_tab_props(&self.tabs, self.selected_tab, &mut self.props);
            }
            "tabcount" | "tabs" if is_tab_control(&self.control_type) => {
                let count = val.to_long()?.clamp(1, 64) as usize;
                resize_tabs(&mut self.tabs, count);
                if self.selected_tab >= self.tabs.len() {
                    self.selected_tab = self.tabs.len().saturating_sub(1);
                }
                sync_tab_props(&self.tabs, self.selected_tab, &mut self.props);
            }
            "tabcaptions" if is_tab_control(&self.control_type) => {
                let raw = val.to_vb_string();
                let caps = parse_pipe_list(&raw);
                let count = caps.len().clamp(1, 64);
                let old_tabs = std::mem::take(&mut self.tabs);
                self.tabs = (0..count)
                    .map(|i| {
                        let key = old_tabs
                            .get(i)
                            .map(|t| t.key.clone())
                            .filter(|k| !k.is_empty())
                            .unwrap_or_else(|| format!("tab{}", i + 1));
                        let caption = caps
                            .get(i)
                            .cloned()
                            .unwrap_or_else(|| format!("Tab {}", i + 1));
                        TabItem { key, caption }
                    })
                    .collect();
                if self.selected_tab >= self.tabs.len() {
                    self.selected_tab = self.tabs.len().saturating_sub(1);
                }
                sync_tab_props(&self.tabs, self.selected_tab, &mut self.props);
            }
            "tabkeys" if is_tab_control(&self.control_type) => {
                let raw = val.to_vb_string();
                let keys = parse_pipe_list(&raw);
                for (i, t) in self.tabs.iter_mut().enumerate() {
                    if let Some(k) = keys.get(i)
                        && !k.is_empty()
                    {
                        t.key = k.clone();
                    }
                }
                self.props.insert(key, Variant::String(raw));
            }
            "caption" if is_tab_control(&self.control_type) => {
                let s = val.to_vb_string();
                if let Some(t) = self.tabs.get_mut(self.selected_tab) {
                    t.caption = s;
                }
                sync_tab_props(&self.tabs, self.selected_tab, &mut self.props);
            }
            "backcolor" | "forecolor" | "bordercolor" | "fillcolor" | "backcolorfixed" => {
                self.props.insert(key, Variant::Long(val.to_long()?));
            }
            "enabled" | "visible" | "multiline" | "checked" | "fontbold" | "fontitalic"
            | "fontunderline" | "fontstrikethru" | "causesvalidation" | "gridlines"
            | "fullrowselect" | "cancelerror" | "allowaddnew" | "allowdelete" | "allowupdate"
            | "readonly" | "tabstop" | "locked" | "hideselection" | "autosize" | "wordwrap"
            | "sorted" | "integralheight" | "default" | "cancel" | "usemnemonic" | "autoredraw"
            | "columnheaders" | "recordselectors" | "checkboxes" | "hidecolumnheaders"
            | "multirow" => {
                let b = val.to_bool()?;
                self.props.insert(key.clone(), Variant::Bool(b));
                if key == "allowaddnew" {
                    self.grid.allow_add_new = b;
                } else if key == "allowdelete" {
                    self.grid.allow_delete = b;
                } else if key == "allowupdate" {
                    self.grid.allow_update = b;
                } else if key == "sorted" && b {
                    let ty = self.control_type.to_ascii_lowercase();
                    if matches!(ty.as_str(), "vb.listbox" | "vb.combobox") {
                        self.sort_list_items();
                    } else if matches!(ty.as_str(), "mscomctllib.listview" | "listview") {
                        self.list_view
                            .items
                            .sort_by_key(|it| it.text.to_ascii_lowercase());
                        self.list_view.selected_idx = self
                            .list_view
                            .items
                            .iter()
                            .position(|it| it.selected);
                    } else if matches!(ty.as_str(), "mscomctllib.treeview" | "treeview") {
                        sort_tree_nodes(&mut self.tree_view.nodes);
                    }
                }
            }
            "rows" => {
                let n = val.to_long()?.max(1) as usize;
                self.props.insert(key, Variant::Long(n as i32));
                self.grid.resize(n, self.grid.cols);
            }
            "cols" => {
                let n = val.to_long()?.max(1) as usize;
                self.props.insert(key, Variant::Long(n as i32));
                self.grid.resize(self.grid.rows, n);
            }
            "fixedrows" => {
                let n = val.to_long()?.max(0) as usize;
                self.props.insert(key, Variant::Long(n as i32));
                self.grid.fixed_rows = n;
            }
            "fixedcols" => {
                let n = val.to_long()?.max(0) as usize;
                self.props.insert(key, Variant::Long(n as i32));
                self.grid.fixed_cols = n;
            }
            "row" => {
                let n = val.to_long()?.max(0) as usize;
                self.props.insert(key, Variant::Long(n as i32));
                self.grid.cur_row = n.min(self.grid.rows.saturating_sub(1));
            }
            "col" => {
                let n = val.to_long()?.max(0) as usize;
                self.props.insert(key, Variant::Long(n as i32));
                self.grid.cur_col = n.min(self.grid.cols.saturating_sub(1));
            }
            "value" => {
                if self.control_type.eq_ignore_ascii_case("VB.OptionButton") {
                    self.props.insert(key, Variant::Bool(val.to_bool()?));
                } else {
                    self.props.insert(key, Variant::Long(val.to_long()?));
                }
            }
            "caption" | "text" | "tag" | "passwordchar" | "fontname" | "simpletext"
            | "url" | "remotehost" | "username" | "password" | "proxy" | "filter"
            | "dialogtitle" | "filename" | "defaultext" | "initdir" | "datasource"
            | "datafield" | "connect" | "connectionstring" | "databasename" | "recordsource"
            | "headers" | "method" | "tooltiptext" | "pathseparator" => {
                let s = val.to_vb_string();
                if key == "text"
                    && (self.control_type.eq_ignore_ascii_case("MSFlexGridLib.MSFlexGrid")
                        || self.control_type.eq_ignore_ascii_case("MSFlexGrid")
                        || self.control_type.eq_ignore_ascii_case("MSDataGridLib.DataGrid")
                        || self.control_type.eq_ignore_ascii_case("DataGrid"))
                {
                    let r = self.grid.cur_row;
                    let c = self.grid.cur_col;
                    self.grid.set_cell(r, c, s.clone());
                }
                self.props.insert(key, Variant::String(s));
            }
            "list" => {
                let s = val.to_vb_string();
                self.list_items = if s.is_empty() {
                    Vec::new()
                } else {
                    parse_item_list(&s)
                };
                self.list_selected = vec![false; self.list_items.len()];
                if self.get_bool("sorted", false) {
                    self.sort_list_items();
                }
                self.props.insert(key, Variant::String(s));
            }
            "paneltexts" => {
                let s = val.to_vb_string();
                let parts = parse_pipe_list(&s);
                self.status_panels = parts
                    .into_iter()
                    .enumerate()
                    .map(|(i, text)| StatusPanelItem {
                        key: format!("p{}", i + 1),
                        text,
                        width: 160.0,
                    })
                    .collect();
                self.props.insert(key, Variant::String(s));
            }
            "columnlist" => {
                let s = val.to_vb_string();
                apply_listview_column_list(&mut self.list_view, &s);
                self.props.insert(key, Variant::String(s));
            }
            "itemlist" => {
                let s = val.to_vb_string();
                apply_listview_item_list(&mut self.list_view, &s);
                if self.get_bool("sorted", false) {
                    self.list_view
                        .items
                        .sort_by_key(|it| it.text.to_ascii_lowercase());
                }
                self.props.insert(key, Variant::String(s));
            }
            "nodelist" => {
                let s = val.to_vb_string();
                apply_treeview_node_list(&mut self.tree_view, &s);
                if self.get_bool("sorted", false) {
                    sort_tree_nodes(&mut self.tree_view.nodes);
                }
                self.props.insert(key, Variant::String(s));
            }
            "fontsize" => {
                self.props.insert(key, Variant::Double(val.to_double()?));
            }
            _ => {
                self.props.insert(key, val);
            }
        }
        Ok(())
    }

    pub fn sort_list_items(&mut self) {
        if self.list_selected.len() != self.list_items.len() {
            self.list_selected.resize(self.list_items.len(), false);
        }
        let cur_li = self.get_i64("listindex", -1);
        let mut paired: Vec<(String, bool, bool)> = self
            .list_items
            .iter()
            .enumerate()
            .map(|(i, s)| (s.clone(), self.list_selected[i], cur_li == i as i64))
            .collect();
        paired.sort_by_key(|(s, _, _)| s.to_ascii_lowercase());
        self.list_items.clear();
        self.list_selected.clear();
        let mut new_li: i64 = -1;
        for (i, (s, sel, was_cur)) in paired.into_iter().enumerate() {
            self.list_items.push(s);
            self.list_selected.push(sel);
            if was_cur {
                new_li = i as i64;
            }
        }
        if cur_li >= 0 {
            self.props
                .insert("listindex".to_string(), Variant::Long(new_li as i32));
        }
    }

    pub fn get_i64(&self, key: &str, default: i64) -> i64 {
        self.props
            .get(&key.to_ascii_lowercase())
            .and_then(|v| v.to_i64().ok())
            .unwrap_or(default)
    }

    pub fn get_bool(&self, key: &str, default: bool) -> bool {
        self.props
            .get(&key.to_ascii_lowercase())
            .and_then(|v| v.to_bool().ok())
            .unwrap_or(default)
    }

    pub fn get_str(&self, key: &str) -> String {
        self.props
            .get(&key.to_ascii_lowercase())
            .map(Variant::to_vb_string)
            .unwrap_or_default()
    }
}

fn resolve_prop_key<'a>(default_key: &'a str, member: &'a str) -> &'a str {
    if member == "__default__" {
        default_key
    } else {
        match member.to_ascii_lowercase().as_str() {
            "name" => "name",
            "index" => "index",
            "caption" => "caption",
            "text" => "text",
            "value" => "value",
            "enabled" => "enabled",
            "visible" => "visible",
            "causesvalidation" => "causesvalidation",
            "left" => "left",
            "top" => "top",
            "width" => "width",
            "height" => "height",
            "backcolor" => "backcolor",
            "forecolor" => "forecolor",
            "interval" => "interval",
            "listcount" => "listcount",
            "listindex" => "listindex",
            "min" => "min",
            "max" => "max",
            "tag" => "tag",
            "checked" => "checked",
            "multiline" => "multiline",
            "passwordchar" => "passwordchar",
            "alignment" => "alignment",
            "borderstyle" => "borderstyle",
            "shape" => "shape",
            "backstyle" => "backstyle",
            "fontsize" => "fontsize",
            "fontname" => "fontname",
            "fontbold" => "fontbold",
            "fontitalic" => "fontitalic",
            "fontunderline" => "fontunderline",
            "fontstrikethru" => "fontstrikethru",
            "tooltiptext" => "tooltiptext",
            "helpcontextid" => "helpcontextid",
            "usemnemonic" => "usemnemonic",
            "tabindex" => "tabindex",
            "tabstop" => "tabstop",
            "locked" => "locked",
            "maxlength" => "maxlength",
            "scrollbars" => "scrollbars",
            "bordercolor" => "bordercolor",
            "borderwidth" => "borderwidth",
            "fillcolor" => "fillcolor",
            "fillstyle" => "fillstyle",
            "x1" => "x1",
            "y1" => "y1",
            "x2" => "x2",
            "y2" => "y2",
            _ => member,
        }
    }
}

pub fn apply_font_subprops(
    props: &mut HashMap<String, Variant>,
    sub: &std::collections::BTreeMap<String, PropValue>,
) {
    for (fk, fv) in sub {
        match fk.to_ascii_lowercase().as_str() {
            "name" => {
                props.insert("fontname".to_string(), prop_to_variant(fv));
            }
            "size" => {
                props.insert("fontsize".to_string(), prop_to_variant(fv));
            }
            "weight" => {
                let w = fv.as_i64().unwrap_or(400);
                props.insert("fontbold".to_string(), Variant::Bool(w >= 700));
            }
            "italic" => {
                props.insert(
                    "fontitalic".to_string(),
                    Variant::Bool(fv.as_bool().unwrap_or(false)),
                );
            }
            "underline" => {
                props.insert(
                    "fontunderline".to_string(),
                    Variant::Bool(fv.as_bool().unwrap_or(false)),
                );
            }
            "strikethrough" => {
                props.insert(
                    "fontstrikethru".to_string(),
                    Variant::Bool(fv.as_bool().unwrap_or(false)),
                );
            }
            _ => {}
        }
    }
}

pub fn prop_to_variant(v: &PropValue) -> Variant {
    match v {
        PropValue::String(s) => Variant::String(s.clone()),
        PropValue::Int(n) => Variant::Long(*n as i32),
        PropValue::Float(f) => Variant::Double(*f),
        PropValue::HexColor(c) => Variant::Long(*c as i32),
        PropValue::Bool(b) => Variant::Bool(*b),
        PropValue::SubProps(_) => Variant::Empty,
    }
}

fn is_bool_control_prop(low: &str) -> bool {
    matches!(
        low,
        "enabled"
            | "visible"
            | "multiline"
            | "checked"
            | "fontbold"
            | "fontitalic"
            | "fontunderline"
            | "fontstrikethru"
            | "causesvalidation"
            | "gridlines"
            | "fullrowselect"
            | "cancelerror"
            | "allowaddnew"
            | "allowdelete"
            | "allowupdate"
            | "readonly"
            | "tabstop"
            | "locked"
            | "hideselection"
            | "autosize"
            | "wordwrap"
            | "sorted"
            | "integralheight"
            | "default"
            | "cancel"
            | "usemnemonic"
            | "autoredraw"
            | "columnheaders"
            | "recordselectors"
            | "checkboxes"
            | "hidecolumnheaders"
            | "multirow"
            | "addressbar"
            | "toolbar"
            | "statusbar"
            | "silent"
            | "offline"
            | "clipcontrols"
            | "defaultutf8"
            | "verboselogging"
            | "emitcompact"
            | "autocompact"
            | "basicauth"
            | "followredirects"
            | "hascolumnnames"
            | "ssl"
            | "authtls"
            | "passive"
            | "smtpssl"
            | "starttls"
    )
}

fn is_bool_form_prop(low: &str) -> bool {
    matches!(
        low,
        "enabled"
            | "visible"
            | "keypreview"
            | "fontbold"
            | "fontitalic"
            | "fontunderline"
            | "fontstrikethru"
            | "controlbox"
            | "minbutton"
            | "maxbutton"
            | "showintaskbar"
            | "moveable"
            | "clipcontrols"
            | "autoredraw"
    )
}

fn seed_wolf_control_defaults(norm: &str, props: &mut HashMap<String, Variant>) {
    match norm {
        "global" => {
            props.insert("defaultutf8".to_string(), Variant::Bool(true));
            props.insert("verboselogging".to_string(), Variant::Bool(false));
        }
        "stringbuilder" => {
            props.insert("text".to_string(), Variant::String(String::new()));
        }
        "jsonobject" | "jsonarray" => {
            props.insert("emitcompact".to_string(), Variant::Bool(true));
        }
        "crypt" => {
            props.insert("cryptalgorithm".to_string(), Variant::String("aes".to_string()));
            props.insert("ciphermode".to_string(), Variant::String("cbc".to_string()));
            props.insert("keylength".to_string(), Variant::Long(256));
            props.insert("paddingscheme".to_string(), Variant::Long(0));
            props.insert("encodingmode".to_string(), Variant::String("hex".to_string()));
            props.insert("hashalgorithm".to_string(), Variant::String("sha256".to_string()));
            props.insert("charset".to_string(), Variant::String("utf-8".to_string()));
            props.insert("secretkeyhex".to_string(), Variant::String(String::new()));
            props.insert("ivhex".to_string(), Variant::String(String::new()));
        }
        "jwt" => {
            props.insert("autocompact".to_string(), Variant::Bool(true));
        }
        "http" => {
            props.insert(
                "useragent".to_string(),
                Variant::String("WolfBasic-WolfHttp/1.0 (+https://wolfbasic.com)".to_string()),
            );
            props.insert("accept".to_string(), Variant::String("*/*".to_string()));
            props.insert("authtoken".to_string(), Variant::String(String::new()));
            props.insert("login".to_string(), Variant::String(String::new()));
            props.insert("password".to_string(), Variant::String(String::new()));
            props.insert("basicauth".to_string(), Variant::Bool(false));
            props.insert("connecttimeout".to_string(), Variant::Long(30));
            props.insert("readtimeout".to_string(), Variant::Long(30));
            props.insert("followredirects".to_string(), Variant::Bool(true));
        }
        "httprequest" => {
            props.insert("httpverb".to_string(), Variant::String("GET".to_string()));
            props.insert("path".to_string(), Variant::String("/".to_string()));
            props.insert(
                "contenttype".to_string(),
                Variant::String("application/x-www-form-urlencoded".to_string()),
            );
        }
        "zip" | "gzip" => {
            props.insert("filename".to_string(), Variant::String(String::new()));
        }
        "csv" => {
            props.insert("hascolumnnames".to_string(), Variant::Bool(false));
            props.insert("delimiter".to_string(), Variant::String(",".to_string()));
        }
        "xml" => {
            props.insert("tag".to_string(), Variant::String("root".to_string()));
            props.insert("content".to_string(), Variant::String(String::new()));
        }
        "ftp" => {
            props.insert("hostname".to_string(), Variant::String(String::new()));
            props.insert("port".to_string(), Variant::Long(21));
            props.insert("username".to_string(), Variant::String("anonymous".to_string()));
            props.insert("password".to_string(), Variant::String("guest".to_string()));
            props.insert("ssl".to_string(), Variant::Bool(false));
            props.insert("authtls".to_string(), Variant::Bool(false));
            props.insert("passive".to_string(), Variant::Bool(true));
            props.insert("remotedir".to_string(), Variant::String("/".to_string()));
        }
        "mailman" => {
            props.insert("smtphost".to_string(), Variant::String(String::new()));
            props.insert("smtpport".to_string(), Variant::Long(587));
            props.insert("smtpusername".to_string(), Variant::String(String::new()));
            props.insert("smtppassword".to_string(), Variant::String(String::new()));
            props.insert("smtpssl".to_string(), Variant::Bool(false));
            props.insert("starttls".to_string(), Variant::Bool(true));
        }
        "email" => {
            props.insert("from".to_string(), Variant::String(String::new()));
            props.insert("to".to_string(), Variant::String(String::new()));
            props.insert("replyto".to_string(), Variant::String(String::new()));
            props.insert("subject".to_string(), Variant::String(String::new()));
            props.insert("body".to_string(), Variant::String(String::new()));
            props.insert("htmlbody".to_string(), Variant::String(String::new()));
        }
        _ => {}
    }
}

fn parse_pipe_list(raw: &str) -> Vec<String> {
    if raw.is_empty() {
        return Vec::new();
    }
    raw.split('|').map(|s| s.to_string()).collect()
}

fn parse_item_list(raw: &str) -> Vec<String> {
    if raw.contains('|') {
        raw.split('|').map(|s| s.to_string()).collect()
    } else {
        raw.lines().map(|s| s.trim_end_matches('\r').to_string()).collect()
    }
}

fn resize_tabs(tabs: &mut Vec<TabItem>, count: usize) {
    let target = count.clamp(1, 64);
    while tabs.len() < target {
        let i = tabs.len() + 1;
        tabs.push(TabItem {
            key: format!("tab{i}"),
            caption: format!("Tab {i}"),
        });
    }
    tabs.truncate(target);
}

fn sync_tab_props(tabs: &[TabItem], selected_tab: usize, props: &mut HashMap<String, Variant>) {
    props.insert("tab".to_string(), Variant::Long(selected_tab as i32));
    props.insert("tabcount".to_string(), Variant::Long(tabs.len() as i32));
    let caps = tabs
        .iter()
        .map(|t| t.caption.as_str())
        .collect::<Vec<_>>()
        .join("|");
    props.insert("tabcaptions".to_string(), Variant::String(caps));
    let keys = tabs
        .iter()
        .map(|t| t.key.as_str())
        .collect::<Vec<_>>()
        .join("|");
    props.insert("tabkeys".to_string(), Variant::String(keys));
}

fn parse_tabs_from_def(def: &ControlDef, props: &mut HashMap<String, Variant>) -> (Vec<TabItem>, usize) {
    let mut tabs: Vec<TabItem> = Vec::new();

    // Legacy SSTab properties: TabOrientation -> placement, TabsPerRow -> multirow
    if let Some(orient) = def.get_prop("TabOrientation").and_then(PropValue::as_i64)
        && def.get_prop("Placement").is_none()
    {
        let mapped = match orient {
            1 => 1, // Bottom
            2 => 2, // Left
            3 => 3, // Right
            _ => 0, // Top
        };
        props.insert("placement".to_string(), Variant::Long(mapped));
    }
    if let Some(tpr) = def.get_prop("TabsPerRow").and_then(PropValue::as_i64)
        && def.get_prop("MultiRow").is_none()
    {
        let count_hint = def
            .get_prop("Tabs")
            .and_then(PropValue::as_i64)
            .unwrap_or(2);
        if tpr > 0 && tpr < count_hint {
            props.insert("multirow".to_string(), Variant::Bool(true));
        }
    }

    // 1. Pipe-delimited TabCaptions (+ optional TabKeys)
    if let Some(caps_raw) = def.get_prop("TabCaptions").and_then(PropValue::as_str)
        && !caps_raw.is_empty()
    {
        let caps = parse_pipe_list(caps_raw);
        let keys = def
            .get_prop("TabKeys")
            .and_then(PropValue::as_str)
            .map(parse_pipe_list)
            .unwrap_or_default();
        for (i, caption) in caps.into_iter().enumerate() {
            let key = keys
                .get(i)
                .cloned()
                .filter(|k| !k.is_empty())
                .unwrap_or_else(|| format!("tab{}", i + 1));
            tabs.push(TabItem { key, caption });
        }
    } else {
        // 2. Legacy SSTab TabCaption(0), TabCaption(1), ...
        let mut sstab_caps: Vec<(usize, String)> = Vec::new();
        for (k, v) in &def.properties {
            let kl = k.to_ascii_lowercase();
            if let Some(rest) = kl.strip_prefix("tabcaption(")
                && let Some(idx_str) = rest.strip_suffix(')')
                && let Ok(idx) = idx_str.trim().parse::<usize>()
                && let Some(s) = v.as_str()
            {
                sstab_caps.push((idx, s.to_string()));
            }
        }
        if !sstab_caps.is_empty() {
            sstab_caps.sort_by_key(|(i, _)| *i);
            let max_i = sstab_caps.last().map(|(i, _)| *i).unwrap_or(0);
            tabs = (0..=max_i)
                .map(|i| TabItem {
                    key: format!("tab{}", i + 1),
                    caption: format!("Tab {}", i + 1),
                })
                .collect();
            for (i, cap) in sstab_caps {
                tabs[i].caption = cap;
            }
        } else if let Some(PropValue::SubProps(tab_root)) = def.get_prop("Tabs") {
            // 3. Nested BeginProperty Tabs { BeginProperty Tab1 ... }
            let mut entries: Vec<(usize, String, String)> = Vec::new();
            for (tk, tv) in tab_root {
                if let PropValue::SubProps(sub) = tv {
                    let num: usize = tk
                        .chars()
                        .filter(|c| c.is_ascii_digit())
                        .collect::<String>()
                        .parse()
                        .unwrap_or(entries.len() + 1);
                    let cap = sub
                        .iter()
                        .find(|(sk, _)| sk.eq_ignore_ascii_case("Caption"))
                        .and_then(|(_, sv)| sv.as_str())
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| format!("Tab {num}"));
                    let key = sub
                        .iter()
                        .find(|(sk, _)| sk.eq_ignore_ascii_case("Key"))
                        .and_then(|(_, sv)| sv.as_str())
                        .map(|s| s.to_string())
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| format!("tab{num}"));
                    entries.push((num, key, cap));
                }
            }
            if !entries.is_empty() {
                entries.sort_by_key(|(n, _, _)| *n);
                tabs = entries
                    .into_iter()
                    .map(|(_, key, caption)| TabItem { key, caption })
                    .collect();
            }
        }
    }

    if tabs.is_empty() {
        tabs.push(TabItem {
            key: "tab1".to_string(),
            caption: "Tab 1".to_string(),
        });
        tabs.push(TabItem {
            key: "tab2".to_string(),
            caption: "Tab 2".to_string(),
        });
    }

    if let Some(count) = def
        .get_prop("TabCount")
        .and_then(PropValue::as_i64)
        .or_else(|| def.get_prop("Tabs").and_then(PropValue::as_i64))
    {
        resize_tabs(&mut tabs, count as usize);
    }

    let sel = def
        .get_prop("Tab")
        .and_then(PropValue::as_i64)
        .unwrap_or(0)
        .max(0) as usize;
    let selected_tab = sel.min(tabs.len().saturating_sub(1));
    (tabs, selected_tab)
}

fn parse_panels_from_def(def: &ControlDef) -> Option<Vec<StatusPanelItem>> {
    if let Some(raw) = def
        .get_prop("PanelTexts")
        .and_then(PropValue::as_str)
        .or_else(|| def.get_prop("Panels").and_then(PropValue::as_str))
        && !raw.is_empty()
    {
        let panels = parse_pipe_list(raw)
            .into_iter()
            .enumerate()
            .map(|(i, text)| StatusPanelItem {
                key: format!("p{}", i + 1),
                text,
                width: 160.0,
            })
            .collect();
        return Some(panels);
    }
    if let Some(PropValue::SubProps(root)) = def.get_prop("Panels") {
        let mut entries: Vec<(usize, StatusPanelItem)> = Vec::new();
        for (pk, pv) in root {
            if let PropValue::SubProps(sub) = pv {
                let num: usize = pk
                    .chars()
                    .filter(|c| c.is_ascii_digit())
                    .collect::<String>()
                    .parse()
                    .unwrap_or(entries.len() + 1);
                let text = sub
                    .iter()
                    .find(|(sk, _)| sk.eq_ignore_ascii_case("Text"))
                    .and_then(|(_, sv)| sv.as_str())
                    .unwrap_or("")
                    .to_string();
                let key = sub
                    .iter()
                    .find(|(sk, _)| sk.eq_ignore_ascii_case("Key"))
                    .and_then(|(_, sv)| sv.as_str())
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| format!("p{num}"));
                let width = sub
                    .iter()
                    .find(|(sk, _)| sk.eq_ignore_ascii_case("MinWidth") || sk.eq_ignore_ascii_case("Width"))
                    .and_then(|(_, sv)| sv.as_i64())
                    .map(|tw| (tw as f32 / 15.0).max(40.0))
                    .unwrap_or(160.0);
                entries.push((num, StatusPanelItem { key, text, width }));
            }
        }
        if !entries.is_empty() {
            entries.sort_by_key(|(n, _)| *n);
            return Some(entries.into_iter().map(|(_, p)| p).collect());
        }
    }
    None
}

fn apply_listview_column_list(lv: &mut ListViewData, raw: &str) {
    lv.columns = parse_pipe_list(raw)
        .into_iter()
        .filter(|s| !s.is_empty())
        .enumerate()
        .map(|(i, text)| LvColumn {
            key: format!("col{}", i + 1),
            text,
            width: 120.0,
        })
        .collect();
}

fn apply_listview_item_list(lv: &mut ListViewData, raw: &str) {
    lv.items.clear();
    lv.selected_idx = None;
    for (i, row) in parse_pipe_list(raw).into_iter().enumerate() {
        if row.is_empty() {
            continue;
        }
        let mut cells = row.split(';').map(|s| s.to_string());
        let text = cells.next().unwrap_or_default();
        let sub_items: Vec<String> = cells.collect();
        lv.items.push(LvItem {
            key: format!("k{}", i + 1),
            text,
            sub_items,
            selected: false,
            checked: false,
        });
    }
}

fn apply_treeview_node_list(tv: &mut TreeViewData, raw: &str) {
    tv.nodes.clear();
    tv.selected_id = None;
    tv.next_id = 0;
    let mut path_ids: HashMap<String, usize> = HashMap::new();
    for path in parse_pipe_list(raw) {
        let trimmed = path.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parent_id: Option<usize> = None;
        let mut accum = String::new();
        for seg in trimmed.split('>') {
            let label = seg.trim();
            if label.is_empty() {
                continue;
            }
            if !accum.is_empty() {
                accum.push('>');
            }
            accum.push_str(&label.to_ascii_lowercase());
            if let Some(&existing_id) = path_ids.get(&accum) {
                parent_id = Some(existing_id);
            } else {
                tv.next_id += 1;
                let id = tv.next_id;
                tv.nodes.push(TvNode {
                    id,
                    parent_id,
                    key: format!("n{id}"),
                    text: label.to_string(),
                    expanded: true,
                    checked: false,
                });
                path_ids.insert(accum.clone(), id);
                parent_id = Some(id);
            }
        }
    }
}

pub fn sort_tree_nodes(nodes: &mut Vec<TvNode>) {
    fn walk(src: &[TvNode], parent_id: Option<usize>, out: &mut Vec<TvNode>) {
        let mut kids: Vec<&TvNode> = src
            .iter()
            .filter(|n| n.parent_id == parent_id)
            .collect();
        kids.sort_by_key(|n| n.text.to_ascii_lowercase());
        for k in kids {
            out.push(k.clone());
            walk(src, Some(k.id), out);
        }
    }
    let mut ordered = Vec::with_capacity(nodes.len());
    walk(nodes, None, &mut ordered);
    if ordered.len() == nodes.len() {
        *nodes = ordered;
    }
}

#[derive(Debug, Clone)]
pub struct RuntimeForm {
    pub name: String,
    pub loaded: bool,
    pub visible: bool,
    pub props: HashMap<String, Variant>,
    pub controls: Vec<RuntimeControl>,
    pub fields: HashMap<String, Variant>,
    pub draw_commands: Vec<DrawCommand>,
    pub cursor_x: f32,
    pub cursor_y: f32,
    pub timer_accum_ms: HashMap<usize, f64>,
    pub focused_control: Option<usize>,
}

impl RuntimeForm {
    pub fn from_def(def: &FormDef) -> Self {
        let mut props = HashMap::new();
        props.insert("caption".to_string(), Variant::String(def.name.clone()));
        props.insert("clientwidth".to_string(), Variant::Long(7200));
        props.insert("clientheight".to_string(), Variant::Long(4800));
        props.insert("width".to_string(), Variant::Long(7320));
        props.insert("height".to_string(), Variant::Long(5250));
        props.insert("left".to_string(), Variant::Long(120));
        props.insert("top".to_string(), Variant::Long(450));
        props.insert("backcolor".to_string(), Variant::Long(-2147483633));
        props.insert("forecolor".to_string(), Variant::Long(-2147483630));
        props.insert("enabled".to_string(), Variant::Bool(true));
        props.insert("visible".to_string(), Variant::Bool(true));
        props.insert("keypreview".to_string(), Variant::Bool(false));
        props.insert("fontname".to_string(), Variant::String("Sans".to_string()));
        props.insert("fontsize".to_string(), Variant::Double(9.0));
        props.insert("fontbold".to_string(), Variant::Bool(false));
        props.insert("fontitalic".to_string(), Variant::Bool(false));
        props.insert("fontunderline".to_string(), Variant::Bool(false));
        props.insert("fontstrikethru".to_string(), Variant::Bool(false));
        props.insert("borderstyle".to_string(), Variant::Long(2));
        props.insert("controlbox".to_string(), Variant::Bool(true));
        props.insert("minbutton".to_string(), Variant::Bool(true));
        props.insert("maxbutton".to_string(), Variant::Bool(true));
        props.insert("showintaskbar".to_string(), Variant::Bool(true));
        props.insert("moveable".to_string(), Variant::Bool(true));
        props.insert("clipcontrols".to_string(), Variant::Bool(true));
        props.insert("startupposition".to_string(), Variant::Long(3));
        props.insert("windowstate".to_string(), Variant::Long(0));
        props.insert("autoredraw".to_string(), Variant::Bool(false));
        props.insert("drawwidth".to_string(), Variant::Long(1));
        props.insert("scalemode".to_string(), Variant::Long(1));
        props.insert("appearance".to_string(), Variant::Long(1));
        props.insert("mousepointer".to_string(), Variant::Long(0));
        props.insert("helpcontextid".to_string(), Variant::Long(0));
        props.insert("icon".to_string(), Variant::String(String::new()));
        props.insert("tag".to_string(), Variant::String(String::new()));

        for (k, v) in &def.properties {
            let low = k.to_ascii_lowercase();
            if let PropValue::SubProps(sub) = v {
                if low == "font" {
                    apply_font_subprops(&mut props, sub);
                }
            } else if is_bool_form_prop(&low)
                && let Some(b) = v.as_bool()
            {
                props.insert(low, Variant::Bool(b));
            } else {
                props.insert(low, prop_to_variant(v));
            }
        }
        if !props.contains_key("width") {
            let cw = props
                .get("clientwidth")
                .and_then(|v| v.to_i64().ok())
                .unwrap_or(7200);
            props.insert("width".to_string(), Variant::Long(cw as i32));
        }
        if !props.contains_key("height") {
            let ch = props
                .get("clientheight")
                .and_then(|v| v.to_i64().ok())
                .unwrap_or(4800);
            props.insert("height".to_string(), Variant::Long(ch as i32));
        }

        let mut controls = Vec::new();
        let mut next_id = 1usize;
        flatten_controls(&def.controls, None, &mut next_id, &mut controls);

        Self {
            name: def.name.clone(),
            loaded: false,
            visible: false,
            props,
            controls,
            fields: HashMap::new(),
            draw_commands: Vec::new(),
            cursor_x: 0.0,
            cursor_y: 0.0,
            timer_accum_ms: HashMap::new(),
            focused_control: None,
        }
    }

    pub fn is_control_array(&self, name: &str) -> bool {
        let mut count = 0usize;
        let mut has_index = false;
        for c in &self.controls {
            if c.name.eq_ignore_ascii_case(name) {
                count += 1;
                if c.index.is_some() {
                    has_index = true;
                }
            }
        }
        count > 1 || has_index
    }

    pub fn find_control_idx(&self, name: &str, index: Option<i64>) -> Option<usize> {
        self.controls.iter().position(|c| {
            c.name.eq_ignore_ascii_case(name) && (index.is_none() || c.index == index)
        })
    }

    pub fn get_prop(&self, member: &str) -> Option<Variant> {
        let low = member.to_ascii_lowercase();
        match low.as_str() {
            "name" => Some(Variant::String(self.name.clone())),
            "visible" => Some(Variant::Bool(self.visible)),
            "scalewidth" => self
                .props
                .get("scalewidth")
                .or_else(|| self.props.get("clientwidth"))
                .cloned(),
            "scaleheight" => self
                .props
                .get("scaleheight")
                .or_else(|| self.props.get("clientheight"))
                .cloned(),
            _ => self.props.get(&low).cloned(),
        }
    }

    pub fn set_prop(&mut self, member: &str, val: Variant) -> Result<(), RuntimeError> {
        let low = member.to_ascii_lowercase();
        match low.as_str() {
            "visible" => self.visible = val.to_bool()?,
            "caption" | "tag" | "fontname" | "icon" => {
                self.props.insert(low, Variant::String(val.to_vb_string()));
            }
            "width" | "height" | "clientwidth" | "clientheight" | "left" | "top" | "backcolor"
            | "forecolor" | "scalewidth" | "scaleheight" | "borderstyle" | "startupposition"
            | "windowstate" | "drawwidth" | "scalemode" | "appearance" | "mousepointer"
            | "helpcontextid" => {
                let n = val.to_long()?;
                self.props.insert(low.clone(), Variant::Long(n));
                if low == "width" {
                    self.props.insert("clientwidth".to_string(), Variant::Long(n));
                } else if low == "height" {
                    self.props.insert("clientheight".to_string(), Variant::Long(n));
                }
            }
            "fontsize" => {
                self.props.insert(low, Variant::Double(val.to_double()?));
            }
            "enabled" | "keypreview" | "fontbold" | "fontitalic" | "fontunderline"
            | "fontstrikethru" | "controlbox" | "minbutton" | "maxbutton"
            | "showintaskbar" | "moveable" | "clipcontrols" | "autoredraw" => {
                self.props.insert(low, Variant::Bool(val.to_bool()?));
            }
            _ => {
                self.props.insert(low, val);
            }
        }
        Ok(())
    }

    pub fn get_i64(&self, key: &str, default: i64) -> i64 {
        self.props
            .get(&key.to_ascii_lowercase())
            .and_then(|v| v.to_i64().ok())
            .unwrap_or(default)
    }

    pub fn get_bool(&self, key: &str, default: bool) -> bool {
        self.props
            .get(&key.to_ascii_lowercase())
            .and_then(|v| v.to_bool().ok())
            .unwrap_or(default)
    }

    pub fn get_str(&self, key: &str) -> String {
        self.props
            .get(&key.to_ascii_lowercase())
            .map(Variant::to_vb_string)
            .unwrap_or_default()
    }
}

fn flatten_controls(
    defs: &[ControlDef],
    parent: Option<String>,
    next_id: &mut usize,
    out: &mut Vec<RuntimeControl>,
) {
    for d in defs {
        let id = *next_id;
        *next_id += 1;
        out.push(RuntimeControl::from_def(id, d, parent.clone()));
        if !d.children.is_empty() {
            flatten_controls(&d.children, Some(d.name.clone()), next_id, out);
        }
    }
}
