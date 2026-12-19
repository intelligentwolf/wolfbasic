#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EventSig {
    pub name: &'static str,
    pub params: &'static str,
}

const KEY_DOWN_PARAMS: &str = "KeyCode As Integer, Shift As Integer";
const KEY_PRESS_PARAMS: &str = "KeyAscii As Integer";
const MOUSE_PARAMS: &str = "Button As Integer, Shift As Integer, X As Single, Y As Single";
const VALIDATE_PARAMS: &str = "Cancel As Boolean";

const FORM_EVENTS: &[EventSig] = &[
    EventSig { name: "Initialize", params: "" },
    EventSig { name: "Load", params: "" },
    EventSig { name: "Resize", params: "" },
    EventSig { name: "Activate", params: "" },
    EventSig { name: "Deactivate", params: "" },
    EventSig { name: "Paint", params: "" },
    EventSig { name: "QueryUnload", params: "Cancel As Integer, UnloadMode As Integer" },
    EventSig { name: "Unload", params: "Cancel As Integer" },
    EventSig { name: "Terminate", params: "" },
    EventSig { name: "Click", params: "" },
    EventSig { name: "DblClick", params: "" },
    EventSig { name: "GotFocus", params: "" },
    EventSig { name: "LostFocus", params: "" },
    EventSig { name: "KeyDown", params: KEY_DOWN_PARAMS },
    EventSig { name: "KeyPress", params: KEY_PRESS_PARAMS },
    EventSig { name: "KeyUp", params: KEY_DOWN_PARAMS },
    EventSig { name: "MouseDown", params: MOUSE_PARAMS },
    EventSig { name: "MouseMove", params: MOUSE_PARAMS },
    EventSig { name: "MouseUp", params: MOUSE_PARAMS },
];

const COMMAND_BUTTON_EVENTS: &[EventSig] = &[
    EventSig { name: "Click", params: "" },
    EventSig { name: "GotFocus", params: "" },
    EventSig { name: "LostFocus", params: "" },
    EventSig { name: "Validate", params: VALIDATE_PARAMS },
    EventSig { name: "KeyDown", params: KEY_DOWN_PARAMS },
    EventSig { name: "KeyPress", params: KEY_PRESS_PARAMS },
    EventSig { name: "KeyUp", params: KEY_DOWN_PARAMS },
    EventSig { name: "MouseDown", params: MOUSE_PARAMS },
    EventSig { name: "MouseMove", params: MOUSE_PARAMS },
    EventSig { name: "MouseUp", params: MOUSE_PARAMS },
];

const TEXTBOX_EVENTS: &[EventSig] = &[
    EventSig { name: "Change", params: "" },
    EventSig { name: "Click", params: "" },
    EventSig { name: "DblClick", params: "" },
    EventSig { name: "GotFocus", params: "" },
    EventSig { name: "LostFocus", params: "" },
    EventSig { name: "Validate", params: VALIDATE_PARAMS },
    EventSig { name: "KeyDown", params: KEY_DOWN_PARAMS },
    EventSig { name: "KeyPress", params: KEY_PRESS_PARAMS },
    EventSig { name: "KeyUp", params: KEY_DOWN_PARAMS },
    EventSig { name: "MouseDown", params: MOUSE_PARAMS },
    EventSig { name: "MouseMove", params: MOUSE_PARAMS },
    EventSig { name: "MouseUp", params: MOUSE_PARAMS },
];

const LABEL_EVENTS: &[EventSig] = &[
    EventSig { name: "Change", params: "" },
    EventSig { name: "Click", params: "" },
    EventSig { name: "DblClick", params: "" },
    EventSig { name: "MouseDown", params: MOUSE_PARAMS },
    EventSig { name: "MouseMove", params: MOUSE_PARAMS },
    EventSig { name: "MouseUp", params: MOUSE_PARAMS },
];

const CHECKBOX_EVENTS: &[EventSig] = &[
    EventSig { name: "Click", params: "" },
    EventSig { name: "GotFocus", params: "" },
    EventSig { name: "LostFocus", params: "" },
    EventSig { name: "Validate", params: VALIDATE_PARAMS },
    EventSig { name: "KeyDown", params: KEY_DOWN_PARAMS },
    EventSig { name: "KeyPress", params: KEY_PRESS_PARAMS },
    EventSig { name: "KeyUp", params: KEY_DOWN_PARAMS },
    EventSig { name: "MouseDown", params: MOUSE_PARAMS },
    EventSig { name: "MouseMove", params: MOUSE_PARAMS },
    EventSig { name: "MouseUp", params: MOUSE_PARAMS },
];

const OPTION_BUTTON_EVENTS: &[EventSig] = &[
    EventSig { name: "Click", params: "" },
    EventSig { name: "DblClick", params: "" },
    EventSig { name: "GotFocus", params: "" },
    EventSig { name: "LostFocus", params: "" },
    EventSig { name: "Validate", params: VALIDATE_PARAMS },
    EventSig { name: "KeyDown", params: KEY_DOWN_PARAMS },
    EventSig { name: "KeyPress", params: KEY_PRESS_PARAMS },
    EventSig { name: "KeyUp", params: KEY_DOWN_PARAMS },
    EventSig { name: "MouseDown", params: MOUSE_PARAMS },
    EventSig { name: "MouseMove", params: MOUSE_PARAMS },
    EventSig { name: "MouseUp", params: MOUSE_PARAMS },
];

const FRAME_EVENTS: &[EventSig] = &[
    EventSig { name: "Click", params: "" },
    EventSig { name: "DblClick", params: "" },
    EventSig { name: "MouseDown", params: MOUSE_PARAMS },
    EventSig { name: "MouseMove", params: MOUSE_PARAMS },
    EventSig { name: "MouseUp", params: MOUSE_PARAMS },
];

const LISTBOX_EVENTS: &[EventSig] = &[
    EventSig { name: "Click", params: "" },
    EventSig { name: "DblClick", params: "" },
    EventSig { name: "Scroll", params: "" },
    EventSig { name: "GotFocus", params: "" },
    EventSig { name: "LostFocus", params: "" },
    EventSig { name: "Validate", params: VALIDATE_PARAMS },
    EventSig { name: "KeyDown", params: KEY_DOWN_PARAMS },
    EventSig { name: "KeyPress", params: KEY_PRESS_PARAMS },
    EventSig { name: "KeyUp", params: KEY_DOWN_PARAMS },
    EventSig { name: "MouseDown", params: MOUSE_PARAMS },
    EventSig { name: "MouseMove", params: MOUSE_PARAMS },
    EventSig { name: "MouseUp", params: MOUSE_PARAMS },
];

const COMBOBOX_EVENTS: &[EventSig] = &[
    EventSig { name: "Change", params: "" },
    EventSig { name: "Click", params: "" },
    EventSig { name: "DblClick", params: "" },
    EventSig { name: "DropDown", params: "" },
    EventSig { name: "Scroll", params: "" },
    EventSig { name: "GotFocus", params: "" },
    EventSig { name: "LostFocus", params: "" },
    EventSig { name: "Validate", params: VALIDATE_PARAMS },
    EventSig { name: "KeyDown", params: KEY_DOWN_PARAMS },
    EventSig { name: "KeyPress", params: KEY_PRESS_PARAMS },
    EventSig { name: "KeyUp", params: KEY_DOWN_PARAMS },
];

const TIMER_EVENTS: &[EventSig] = &[EventSig { name: "Timer", params: "" }];

const PICTUREBOX_EVENTS: &[EventSig] = &[
    EventSig { name: "Click", params: "" },
    EventSig { name: "DblClick", params: "" },
    EventSig { name: "Paint", params: "" },
    EventSig { name: "Resize", params: "" },
    EventSig { name: "GotFocus", params: "" },
    EventSig { name: "LostFocus", params: "" },
    EventSig { name: "Validate", params: VALIDATE_PARAMS },
    EventSig { name: "KeyDown", params: KEY_DOWN_PARAMS },
    EventSig { name: "KeyPress", params: KEY_PRESS_PARAMS },
    EventSig { name: "KeyUp", params: KEY_DOWN_PARAMS },
    EventSig { name: "MouseDown", params: MOUSE_PARAMS },
    EventSig { name: "MouseMove", params: MOUSE_PARAMS },
    EventSig { name: "MouseUp", params: MOUSE_PARAMS },
];

const SCROLLBAR_EVENTS: &[EventSig] = &[
    EventSig { name: "Change", params: "" },
    EventSig { name: "Scroll", params: "" },
    EventSig { name: "GotFocus", params: "" },
    EventSig { name: "LostFocus", params: "" },
    EventSig { name: "Validate", params: VALIDATE_PARAMS },
    EventSig { name: "KeyDown", params: KEY_DOWN_PARAMS },
    EventSig { name: "KeyPress", params: KEY_PRESS_PARAMS },
    EventSig { name: "KeyUp", params: KEY_DOWN_PARAMS },
];

const INET_EVENTS: &[EventSig] = &[
    EventSig { name: "StateChanged", params: "ByVal State As Integer" },
];

const WINSOCK_EVENTS: &[EventSig] = &[
    EventSig { name: "DataArrival", params: "ByVal bytesTotal As Long" },
    EventSig { name: "ConnectionRequest", params: "ByVal requestID As Long" },
    EventSig { name: "Connect", params: "" },
    EventSig { name: "SendProgress", params: "ByVal bytesSent As Long, ByVal bytesRemaining As Long" },
    EventSig { name: "SendComplete", params: "" },
    EventSig { name: "Close", params: "" },
    EventSig {
        name: "Error",
        params: "ByVal Number As Integer, Description As String, ByVal Scode As Long, ByVal Source As String, ByVal HelpFile As String, ByVal HelpContext As Long, CancelDisplay As Boolean",
    },
];

const WEBBROWSER_EVENTS: &[EventSig] = &[
    EventSig {
        name: "DocumentComplete",
        params: "ByVal pDisp As Object, URL As Variant",
    },
    EventSig {
        name: "BeforeNavigate2",
        params: "ByVal pDisp As Object, URL As Variant, Flags As Variant, TargetFrameName As Variant, PostData As Variant, Headers As Variant, Cancel As Boolean",
    },
    EventSig {
        name: "NavigateComplete2",
        params: "ByVal pDisp As Object, URL As Variant",
    },
    EventSig { name: "DownloadBegin", params: "" },
    EventSig { name: "DownloadComplete", params: "" },
    EventSig {
        name: "ProgressChange",
        params: "ByVal Progress As Long, ByVal ProgressMax As Long",
    },
    EventSig {
        name: "StatusTextChange",
        params: "ByVal Text As String",
    },
    EventSig {
        name: "TitleChange",
        params: "ByVal Text As String",
    },
    EventSig {
        name: "CommandStateChange",
        params: "ByVal Command As Long, ByVal Enable As Boolean",
    },
    EventSig {
        name: "NewWindow2",
        params: "ppDisp As Object, Cancel As Boolean",
    },
    EventSig {
        name: "NavigateError",
        params: "ByVal pDisp As Object, URL As Variant, Frame As Variant, StatusCode As Variant, Cancel As Boolean",
    },
    EventSig { name: "GotFocus", params: "" },
    EventSig { name: "LostFocus", params: "" },
];

const FLEXGRID_EVENTS: &[EventSig] = &[
    EventSig { name: "Click", params: "" },
    EventSig { name: "DblClick", params: "" },
    EventSig { name: "RowColChange", params: "" },
    EventSig { name: "EnterCell", params: "" },
    EventSig { name: "LeaveCell", params: "" },
    EventSig { name: "Scroll", params: "" },
    EventSig { name: "GotFocus", params: "" },
    EventSig { name: "LostFocus", params: "" },
    EventSig { name: "Validate", params: VALIDATE_PARAMS },
    EventSig { name: "KeyDown", params: KEY_DOWN_PARAMS },
    EventSig { name: "KeyPress", params: KEY_PRESS_PARAMS },
    EventSig { name: "KeyUp", params: KEY_DOWN_PARAMS },
    EventSig { name: "MouseDown", params: MOUSE_PARAMS },
    EventSig { name: "MouseMove", params: MOUSE_PARAMS },
    EventSig { name: "MouseUp", params: MOUSE_PARAMS },
];

const DATAGRID_EVENTS: &[EventSig] = &[
    EventSig { name: "Click", params: "" },
    EventSig { name: "DblClick", params: "" },
    EventSig { name: "HeadClick", params: "ByVal ColIndex As Integer" },
    EventSig { name: "RowColChange", params: "LastRow As Variant, ByVal LastCol As Integer" },
    EventSig { name: "BeforeColUpdate", params: "ByVal ColIndex As Integer, Cancel As Integer" },
    EventSig { name: "AfterColUpdate", params: "ByVal ColIndex As Integer" },
    EventSig { name: "KeyDown", params: KEY_DOWN_PARAMS },
    EventSig { name: "KeyPress", params: KEY_PRESS_PARAMS },
    EventSig { name: "KeyUp", params: KEY_DOWN_PARAMS },
];

const LISTVIEW_EVENTS: &[EventSig] = &[
    EventSig { name: "ItemClick", params: "ByVal Item As Object" },
    EventSig { name: "ColumnClick", params: "ByVal ColumnHeader As Object" },
    EventSig { name: "Click", params: "" },
    EventSig { name: "DblClick", params: "" },
    EventSig { name: "GotFocus", params: "" },
    EventSig { name: "LostFocus", params: "" },
    EventSig { name: "KeyDown", params: KEY_DOWN_PARAMS },
    EventSig { name: "KeyPress", params: KEY_PRESS_PARAMS },
    EventSig { name: "KeyUp", params: KEY_DOWN_PARAMS },
];

const TREEVIEW_EVENTS: &[EventSig] = &[
    EventSig { name: "NodeClick", params: "ByVal Node As Object" },
    EventSig { name: "Expand", params: "ByVal Node As Object" },
    EventSig { name: "Collapse", params: "ByVal Node As Object" },
    EventSig { name: "Click", params: "" },
    EventSig { name: "DblClick", params: "" },
    EventSig { name: "GotFocus", params: "" },
    EventSig { name: "LostFocus", params: "" },
];

const TABSTRIP_EVENTS: &[EventSig] = &[
    EventSig { name: "Click", params: "" },
    EventSig { name: "BeforeClick", params: "Cancel As Integer" },
    EventSig { name: "DblClick", params: "" },
    EventSig { name: "GotFocus", params: "" },
    EventSig { name: "LostFocus", params: "" },
    EventSig { name: "Validate", params: VALIDATE_PARAMS },
    EventSig { name: "KeyDown", params: KEY_DOWN_PARAMS },
    EventSig { name: "KeyPress", params: KEY_PRESS_PARAMS },
    EventSig { name: "KeyUp", params: KEY_DOWN_PARAMS },
    EventSig { name: "MouseDown", params: MOUSE_PARAMS },
    EventSig { name: "MouseMove", params: MOUSE_PARAMS },
    EventSig { name: "MouseUp", params: MOUSE_PARAMS },
];

const STATUSBAR_EVENTS: &[EventSig] = &[
    EventSig { name: "PanelClick", params: "ByVal Panel As Object" },
    EventSig { name: "PanelDblClick", params: "ByVal Panel As Object" },
    EventSig { name: "Click", params: "" },
];

const SLIDER_EVENTS: &[EventSig] = &[
    EventSig { name: "Scroll", params: "" },
    EventSig { name: "Change", params: "" },
    EventSig { name: "Click", params: "" },
    EventSig { name: "GotFocus", params: "" },
    EventSig { name: "LostFocus", params: "" },
];

const PROGRESSBAR_EVENTS: &[EventSig] = &[
    EventSig { name: "Click", params: "" },
    EventSig { name: "MouseDown", params: MOUSE_PARAMS },
    EventSig { name: "MouseMove", params: MOUSE_PARAMS },
    EventSig { name: "MouseUp", params: MOUSE_PARAMS },
];

const COMMONDIALOG_EVENTS: &[EventSig] = &[];

const DATA_EVENTS: &[EventSig] = &[
    EventSig { name: "Reposition", params: "" },
    EventSig { name: "Validate", params: "Action As Integer, Save As Integer" },
    EventSig { name: "Error", params: "DataErr As Integer, Response As Integer" },
    EventSig {
        name: "WillMove",
        params: "ByVal adReason As Long, adStatus As Long, ByVal pRecordset As Object",
    },
    EventSig {
        name: "MoveComplete",
        params: "ByVal adReason As Long, ByVal pError As Object, adStatus As Long, ByVal pRecordset As Object",
    },
    EventSig { name: "Click", params: "" },
];

const MENU_EVENTS: &[EventSig] = &[EventSig { name: "Click", params: "" }];

const CLASS_EVENTS: &[EventSig] = &[
    EventSig { name: "Initialize", params: "" },
    EventSig { name: "Terminate", params: "" },
];

const DEFAULT_EVENTS: &[EventSig] = &[
    EventSig { name: "Click", params: "" },
    EventSig { name: "DblClick", params: "" },
];

pub fn events_for_control(control_type: &str) -> &'static [EventSig] {
    match control_type.to_ascii_lowercase().as_str() {
        "vb.form" | "form" => FORM_EVENTS,
        "vb.commandbutton" => COMMAND_BUTTON_EVENTS,
        "vb.textbox" => TEXTBOX_EVENTS,
        "vb.label" => LABEL_EVENTS,
        "vb.checkbox" => CHECKBOX_EVENTS,
        "vb.optionbutton" => OPTION_BUTTON_EVENTS,
        "vb.frame" => FRAME_EVENTS,
        "vb.listbox" => LISTBOX_EVENTS,
        "vb.combobox" => COMBOBOX_EVENTS,
        "vb.timer" => TIMER_EVENTS,
        "vb.picturebox" => PICTUREBOX_EVENTS,
        "vb.hscrollbar" | "vb.vscrollbar" => SCROLLBAR_EVENTS,
        "vb.menu" => MENU_EVENTS,
        "inetctlsobjects.inet" | "inet" => INET_EVENTS,
        "mswinsocklib.winsock" | "winsock" => WINSOCK_EVENTS,
        "shdocvwctl.webbrowser" | "shdocvw.webbrowser" | "vb.webbrowser" | "webbrowser" => WEBBROWSER_EVENTS,
        "msflexgridlib.msflexgrid" | "msflexgrid" => FLEXGRID_EVENTS,
        "msdatagridlib.datagrid" | "datagrid" => DATAGRID_EVENTS,
        "mscomctllib.listview" | "listview" => LISTVIEW_EVENTS,
        "mscomctllib.treeview" | "treeview" => TREEVIEW_EVENTS,
        "mscomctllib.tabstrip" | "tabstrip" | "tabdlg.sstab" | "sstab" => TABSTRIP_EVENTS,
        "mscomctllib.statusbar" | "statusbar" => STATUSBAR_EVENTS,
        "mscomctllib.slider" | "slider" => SLIDER_EVENTS,
        "mscomctllib.progressbar" | "progressbar" => PROGRESSBAR_EVENTS,
        "mscomdlg.commondialog" | "commondialog" => COMMONDIALOG_EVENTS,
        "vb.data" | "data" | "msadodclib.adodc" | "adodc" => DATA_EVENTS,
        "vb.shape" | "vb.line" => &[],
        "class" => CLASS_EVENTS,
        other if is_wolf_component_event_type(other) => &[],
        _ => DEFAULT_EVENTS,
    }
}

fn is_wolf_component_event_type(low: &str) -> bool {
    let short = if let Some(rest) = low.strip_prefix("wolf.") {
        rest
    } else if let Some(rest) = low.strip_prefix("wolfkit.") {
        rest
    } else if let Some(rest) = low.strip_prefix("wolf") {
        rest
    } else {
        return false;
    };
    matches!(
        short,
        "global"
            | "stringbuilder"
            | "sb"
            | "bindata"
            | "bd"
            | "jsonobject"
            | "json"
            | "jsonarray"
            | "crypt"
            | "crypt2"
            | "jwt"
            | "http"
            | "httprequest"
            | "httpresponse"
            | "zip"
            | "zipentry"
            | "gzip"
            | "csv"
            | "xml"
            | "ftp"
            | "ftp2"
            | "mailman"
            | "smtp"
            | "email"
    )
}

pub fn default_event_for_control(control_type: &str) -> &'static str {
    match control_type.to_ascii_lowercase().as_str() {
        "vb.form" | "form" => "Load",
        "vb.textbox" | "vb.hscrollbar" | "vb.vscrollbar" | "mscomctllib.slider" | "slider" => "Change",
        "vb.timer" => "Timer",
        "inetctlsobjects.inet" | "inet" => "StateChanged",
        "mswinsocklib.winsock" | "winsock" => "DataArrival",
        "shdocvwctl.webbrowser" | "shdocvw.webbrowser" | "vb.webbrowser" | "webbrowser" => "DocumentComplete",
        "mscomctllib.listview" | "listview" => "ItemClick",
        "mscomctllib.treeview" | "treeview" => "NodeClick",
        "mscomctllib.statusbar" | "statusbar" => "PanelClick",
        "vb.data" | "data" | "msadodclib.adodc" | "adodc" => "Reposition",
        "class" => "Initialize",
        _ => "Click",
    }
}

pub fn find_event_sig(control_type: &str, event_name: &str) -> Option<EventSig> {
    events_for_control(control_type)
        .iter()
        .copied()
        .find(|e| e.name.eq_ignore_ascii_case(event_name))
}

pub fn format_event_params(base_params: &str, is_control_array: bool) -> String {
    if !is_control_array {
        return base_params.to_string();
    }
    if base_params.is_empty() {
        "Index As Integer".to_string()
    } else {
        format!("Index As Integer, {base_params}")
    }
}
