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

#[derive(Debug, Clone)]
pub struct TvNode {
    pub id: usize,
    pub parent_id: Option<usize>,
    pub key: String,
    pub text: String,
    pub expanded: bool,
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
        let tree_view = TreeViewData::default();
        let mut tabs = Vec::new();
        let mut status_panels = Vec::new();

        match def.control_type.to_ascii_lowercase().as_str() {
            "msflexgridlib.msflexgrid" | "msflexgrid" | "msdatagridlib.datagrid" | "datagrid" => {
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
                props.insert("tickfrequency".to_string(), Variant::Long(1));
                props.insert("tickstyle".to_string(), Variant::Long(0));
                props.insert("orientation".to_string(), Variant::Long(0));
            }
            "mscomctllib.tabstrip" | "tabstrip" => {
                props.insert("multirow".to_string(), Variant::Bool(false));
                props.insert("placement".to_string(), Variant::Long(0));
                props.insert("style".to_string(), Variant::Long(0));
                props.insert("tabfixedwidth".to_string(), Variant::Long(0));
                props.insert("tabfixedheight".to_string(), Variant::Long(0));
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
                props.insert("addressbar".to_string(), Variant::Bool(false));
                props.insert("toolbar".to_string(), Variant::Bool(false));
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
            } else {
                props.insert(low, prop_to_variant(v));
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
            list_items: Vec::new(),
            draw_commands: Vec::new(),
            cursor_x: 0.0,
            cursor_y: 0.0,
            loaded_dynamically: false,
            grid,
            list_view,
            tree_view,
            tabs,
            selected_tab: 0,
            status_panels,
            data_record_pos: 0,
            data_record_count: 0,
        }
    }

    pub fn default_prop_name(&self) -> &'static str {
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
        match key.as_str() {
            "name" => Variant::String(self.name.clone()),
            "index" => match self.index {
                Some(i) => Variant::Integer(i as i16),
                None => Variant::Empty,
            },
            "listcount" => Variant::Long(self.list_items.len() as i32),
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
            "left" | "top" | "width" | "height" | "interval" | "min" | "max" | "listindex"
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
            "fontsize" => {
                self.props.insert(key, Variant::Double(val.to_double()?));
            }
            _ => {
                self.props.insert(key, val);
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
