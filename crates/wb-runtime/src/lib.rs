pub mod browser;
pub mod bundle_io;
pub mod data;
pub mod error;
pub mod forms;
pub mod net;
pub mod stdlib;
pub mod value;
pub mod vm;
pub mod wolfkit;

pub use error::RuntimeError;
pub use forms::{DrawCommand, RuntimeControl, RuntimeForm, is_tab_control};
pub use value::{ObjectRef, Variant, VbArray, VbClassInstance, VbCollection, VbUdt};
pub use vm::{ConsoleHost, HeadlessHost, RuntimeHost, Vm};

#[cfg(test)]
mod tests {
    use super::*;
    use wb_compiler::{ProjectSources, compile_immediate_expr, compile_project};
    use wb_syntax::{FormDef, VbProject, parse_code_file, parse_frm};

    fn compile_test_bas(code: &str) -> wb_compiler::ProgramBundle {
        let proj = VbProject {
            name: "TestProj".to_string(),
            startup: "Sub Main".to_string(),
            ..Default::default()
        };
        let cm = parse_code_file(code.as_bytes(), "Module1.bas", false).unwrap();
        compile_project(&ProjectSources {
            project: proj,
            forms: Vec::new(),
            modules: vec![("Module1.bas".to_string(), cm)],
            classes: Vec::new(),
        })
        .unwrap()
    }

    #[test]
    fn vb6_core_semantics_suite() {
        let code = r#"
Option Explicit
Option Base 1

Public Enum ColorChoice
    ccRed = 10
    ccBlue
End Enum

Private Type Vec2
    X As Double
    Y As Double
End Type

Public gTotal As Long

Private Sub SwapVals(ByRef a As Long, ByRef b As Long)
    Dim t As Long
    t = a
    a = b
    b = t
End Sub

Public Sub Main()
    Dim x As Long, y As Long
    x = ccRed
    y = ccBlue
    SwapVals x, y
    Debug.Print CStr(x) & "," & CStr(y)

    Dim arr() As Long
    ReDim arr(3)
    arr(1) = 100
    arr(2) = 200
    ReDim Preserve arr(4)
    arr(4) = 400
    Debug.Print CStr(arr(1)) & ":" & CStr(arr(4))

    Dim p As New Vec2
    p.X = 3
    p.Y = 4
    Debug.Print CStr(p.X + p.Y)

    Dim col As New Collection
    col.Add "Alpha", "k1"
    col.Add "Beta", "k2"
    Dim item As Variant
    Dim joined As String
    For Each item In col
        joined = joined & item
    Next item
    Debug.Print joined

    ' Error handling + GoSub
    On Error GoTo ErrTrap
    Dim z As Long
    z = 10 / 0
    gTotal = 999
    GoSub AddBonus
    Debug.Print CStr(gTotal)
    Exit Sub

ErrTrap:
    Debug.Print "ERR:" & CStr(Err.Number)
    Resume Next

AddBonus:
    gTotal = gTotal + 1
    Return
End Sub
"#;
        let bundle = compile_test_bas(code);
        let mut vm = Vm::new(bundle);
        let mut host = HeadlessHost::new();
        vm.start(&mut host).unwrap();
        assert_eq!(
            host.debug_output,
            vec!["11,10", "100:400", "7", "AlphaBeta", "ERR:11", "1000"]
        );
    }

    #[test]
    fn classes_and_properties_and_like_and_file_io() {
        let cls_src = r#"
VERSION 1.0 CLASS
Attribute VB_Name = "Counter"
Option Explicit
Private mVal As Long

Private Sub Class_Initialize()
    mVal = 10
End Sub

Public Property Get Value() As Long
    Value = mVal
End Property

Public Property Let Value(ByVal v As Long)
    mVal = v
End Property

Public Sub Add(ByVal delta As Long)
    mVal = mVal + delta
End Sub
"#;
        let tmp_file = std::env::temp_dir().join("wb_test_io.txt");
        let tmp_path_str = tmp_file.display().to_string();
        let bas_src = format!(
            r#"
Option Explicit
Public Sub Main()
    Dim c As New Counter
    c.Add 5
    c.Value = c.Value * 2
    Debug.Print CStr(c.Value)
    Debug.Print CStr("Wolf2026" Like "Wolf####")

    Dim f As Integer
    f = FreeFile
    Open "{tmp_path_str}" For Output As #f
    Print #f, "LineOne"
    Close #f

    Dim lineText As String
    f = FreeFile
    Open "{tmp_path_str}" For Input As #f
    Line Input #f, lineText
    Close #f
    Debug.Print lineText
End Sub
"#
        );

        let proj = VbProject {
            startup: "Sub Main".to_string(),
            ..Default::default()
        };
        let cls = parse_code_file(cls_src.as_bytes(), "Counter.cls", true).unwrap();
        let bas = parse_code_file(bas_src.as_bytes(), "Main.bas", false).unwrap();
        let bundle = compile_project(&ProjectSources {
            project: proj,
            forms: Vec::new(),
            modules: vec![("Main.bas".to_string(), bas)],
            classes: vec![("Counter.cls".to_string(), cls)],
        })
        .unwrap();

        let mut vm = Vm::new(bundle);
        let mut host = HeadlessHost::new();
        vm.start(&mut host).unwrap();
        let _ = std::fs::remove_file(&tmp_file);
        assert_eq!(host.debug_output, vec!["30", "True", "LineOne"]);
    }

    #[test]
    fn control_array_and_default_properties_and_immediate() {
        let frm_src = r#"
VERSION 5.00
Begin VB.Form Form1
   Caption         =   "Test"
   Begin VB.TextBox txtOut
      Text            =   "Init"
   End
   Begin VB.CommandButton cmdNum
      Caption         =   "0"
      Index           =   0
   End
   Begin VB.CommandButton cmdNum
      Caption         =   "7"
      Index           =   7
   End
End
Attribute VB_Name = "Form1"
Option Explicit
Private Sub cmdNum_Click(Index As Integer)
    txtOut = txtOut & CStr(Index)
End Sub
"#;
        let form: FormDef = parse_frm(frm_src.as_bytes(), "Form1.frm").unwrap();
        let proj = VbProject {
            startup: "Form1".to_string(),
            ..Default::default()
        };
        let bundle = compile_project(&ProjectSources {
            project: proj,
            forms: vec![("Form1.frm".to_string(), form)],
            modules: Vec::new(),
            classes: Vec::new(),
        })
        .unwrap();

        let mut vm = Vm::new(bundle);
        let mut host = HeadlessHost::new();
        vm.start(&mut host).unwrap();
        vm.fire_control_event("Form1", "cmdNum", Some(7), "Click", Vec::new(), &mut host)
            .unwrap();
        let form_rt = vm.form("Form1").unwrap();
        let idx = form_rt.find_control_idx("txtOut", None).unwrap();
        assert_eq!(form_rt.controls[idx].get_str("text"), "Init7");

        let imm = compile_immediate_expr("Left$(\"WolfBasic\", 4) & CStr(6 * 7)").unwrap();
        let res = vm.eval_immediate(&imm, &mut host).unwrap();
        assert_eq!(res.to_vb_string(), "Wolf42");
    }

    #[test]
    fn calculator_example_end_to_end() {
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let calc_vbp = manifest_dir.join("../../examples/calculator/Calculator.vbp");
        let bundle = wb_compiler::compile_vbp_file(&calc_vbp).unwrap();

        let mut vm = Vm::new(bundle);
        let mut host = HeadlessHost::new();
        vm.start(&mut host).unwrap();

        // 7 + 5 = 12
        vm.fire_control_event("frmCalc", "cmdDigit", Some(7), "Click", Vec::new(), &mut host)
            .unwrap();
        vm.fire_control_event("frmCalc", "cmdOp", Some(0), "Click", Vec::new(), &mut host)
            .unwrap();
        vm.fire_control_event("frmCalc", "cmdDigit", Some(5), "Click", Vec::new(), &mut host)
            .unwrap();
        vm.fire_control_event("frmCalc", "cmdEquals", None, "Click", Vec::new(), &mut host)
            .unwrap();

        let disp_idx = vm.form("frmCalc").unwrap().find_control_idx("txtDisplay", None).unwrap();
        assert_eq!(vm.form("frmCalc").unwrap().controls[disp_idx].get_str("text"), "12");

        // 8 / 0 = -> handled cleanly by On Error GoTo CalcErr -> "Error"
        vm.fire_control_event("frmCalc", "cmdClear", None, "Click", Vec::new(), &mut host)
            .unwrap();
        vm.fire_control_event("frmCalc", "cmdDigit", Some(8), "Click", Vec::new(), &mut host)
            .unwrap();
        vm.fire_control_event("frmCalc", "cmdOp", Some(3), "Click", Vec::new(), &mut host)
            .unwrap();
        vm.fire_control_event("frmCalc", "cmdDigit", Some(0), "Click", Vec::new(), &mut host)
            .unwrap();
        vm.fire_control_event("frmCalc", "cmdEquals", None, "Click", Vec::new(), &mut host)
            .unwrap();
        assert_eq!(vm.form("frmCalc").unwrap().controls[disp_idx].get_str("text"), "Error");

        // Hello World example also compiles & runs headlessly
        let hello_vbp = manifest_dir.join("../../examples/hello_world/Hello.vbp");
        let hello_bundle = wb_compiler::compile_vbp_file(&hello_vbp).unwrap();
        let mut hvm = Vm::new(hello_bundle);
        let mut hhost = HeadlessHost::new();
        hvm.start(&mut hhost).unwrap();
        hvm.fire_control_event("Form1", "cmdGreet", None, "Click", Vec::new(), &mut hhost)
            .unwrap();
        assert_eq!(hhost.debug_output, vec!["Welcome to Wolf Basic, Developer!"]);
    }

    #[test]
    fn withevents_multicast_and_byref_cancel() {
        let src_cls = parse_code_file(
            br#"Attribute VB_Name = "clsSource"
Option Explicit
Public Event Ping(ByVal StepNum As Long, ByRef Cancel As Boolean)
Public LastCancelled As Boolean

Public Sub Fire(ByVal n As Long)
    Dim bCancel As Boolean
    bCancel = False
    RaiseEvent Ping(n, bCancel)
    LastCancelled = bCancel
End Sub
"#,
            "clsSource.cls",
            true,
        )
        .unwrap();

        let listener_cls = parse_code_file(
            br#"Attribute VB_Name = "clsListener"
Option Explicit
Public Tag As String
Private WithEvents mSrc As clsSource

Public Sub Hook(ByVal s As clsSource)
    Set mSrc = s
End Sub

Public Sub Unhook()
    Set mSrc = Nothing
End Sub

Private Sub mSrc_Ping(ByVal StepNum As Long, ByRef Cancel As Boolean)
    Debug.Print Tag & ":" & CStr(StepNum)
    If Tag = "L2" And StepNum = 2 Then
        Cancel = True
    End If
End Sub
"#,
            "clsListener.cls",
            true,
        )
        .unwrap();

        let main_bas = parse_code_file(
            br#"Attribute VB_Name = "modMain"
Option Explicit
Public Sub Main()
    Dim s As New clsSource
    Dim l1 As New clsListener
    Dim l2 As New clsListener
    l1.Tag = "L1"
    l2.Tag = "L2"
    l1.Hook s
    l2.Hook s
    s.Fire 1
    Debug.Print "C1=" & CStr(s.LastCancelled)
    s.Fire 2
    Debug.Print "C2=" & CStr(s.LastCancelled)
    l2.Unhook
    s.Fire 2
    Debug.Print "C3=" & CStr(s.LastCancelled)
End Sub
"#,
            "modMain.bas",
            false,
        )
        .unwrap();

        let bundle = compile_project(&ProjectSources {
            project: VbProject {
                startup: "Sub Main".to_string(),
                ..Default::default()
            },
            forms: Vec::new(),
            modules: vec![("modMain.bas".to_string(), main_bas)],
            classes: vec![
                ("clsSource.cls".to_string(), src_cls),
                ("clsListener.cls".to_string(), listener_cls),
            ],
        })
        .unwrap();

        let mut vm = Vm::new(bundle);
        let mut host = HeadlessHost::new();
        vm.start(&mut host).unwrap();
        assert_eq!(
            host.debug_output,
            vec![
                "L1:1",
                "L2:1",
                "C1=False",
                "L1:2",
                "L2:2",
                "C2=True",
                "L1:2",
                "C3=False",
            ]
        );
    }

    #[test]
    fn module_qualified_calls_and_class_terminate() {
        let mod_a = parse_code_file(
            br#"Attribute VB_Name = "modA"
Option Explicit
Public SharedVal As Long

Public Function Tag() As String
    Tag = "modA:" & CStr(SharedVal)
End Function

Private Sub RunLife()
    Dim c As New clsLife
    Debug.Print "in:" & c.NameTag
End Sub

Public Sub Main()
    modA.SharedVal = 42
    Debug.Print modA.Tag()
    Debug.Print modB.Tag()
    RunLife
    Debug.Print "after"
End Sub
"#,
            "modA.bas",
            false,
        )
        .unwrap();

        let mod_b = parse_code_file(
            br#"Attribute VB_Name = "modB"
Option Explicit
Public Function Tag() As String
    Tag = "modB"
End Function
"#,
            "modB.bas",
            false,
        )
        .unwrap();

        let cls_life = parse_code_file(
            br#"Attribute VB_Name = "clsLife"
Option Explicit
Public NameTag As String

Private Sub Class_Initialize()
    NameTag = "alive"
    Debug.Print "init"
End Sub

Private Sub Class_Terminate()
    Debug.Print "term"
End Sub
"#,
            "clsLife.cls",
            true,
        )
        .unwrap();

        let bundle = compile_project(&ProjectSources {
            project: VbProject {
                startup: "Sub Main".to_string(),
                ..Default::default()
            },
            forms: Vec::new(),
            modules: vec![
                ("modA.bas".to_string(), mod_a),
                ("modB.bas".to_string(), mod_b),
            ],
            classes: vec![("clsLife.cls".to_string(), cls_life)],
        })
        .unwrap();

        let mut vm = Vm::new(bundle);
        let mut host = HeadlessHost::new();
        vm.start(&mut host).unwrap();
        assert_eq!(
            host.debug_output,
            vec!["modA:42", "modB", "init", "in:alive", "term", "after"]
        );
    }

    #[test]
    fn form_lifecycle_and_query_unload_cancel() {
        let frm_src = br#"VERSION 5.00
Begin VB.Form frmLife
   Caption = "Life"
End
Attribute VB_Name = "frmLife"
Option Explicit
Public AllowClose As Boolean

Private Sub Form_Initialize()
    Debug.Print "Initialize"
End Sub

Private Sub Form_Load()
    AllowClose = False
    Debug.Print "Load"
End Sub

Private Sub Form_Resize()
    Debug.Print "Resize"
End Sub

Private Sub Form_Activate()
    Debug.Print "Activate"
End Sub

Private Sub Form_Paint()
    Debug.Print "Paint"
End Sub

Private Sub Form_QueryUnload(Cancel As Integer, UnloadMode As Integer)
    Debug.Print "QueryUnload:" & CStr(UnloadMode)
    If Not AllowClose Then
        Cancel = 1
    End If
End Sub

Private Sub Form_Unload(Cancel As Integer)
    Debug.Print "Unload"
End Sub

Private Sub Form_Terminate()
    Debug.Print "Terminate"
End Sub
"#;
        let form = parse_frm(frm_src, "frmLife.frm").unwrap();
        let bundle = compile_project(&ProjectSources {
            project: VbProject {
                startup: "frmLife".to_string(),
                ..Default::default()
            },
            forms: vec![("frmLife.frm".to_string(), form)],
            modules: Vec::new(),
            classes: Vec::new(),
        })
        .unwrap();

        let mut vm = Vm::new(bundle);
        let mut host = HeadlessHost::new();
        vm.start(&mut host).unwrap();
        assert!(!vm.unload_form_with_mode("frmLife", 0, &mut host).unwrap());
        assert!(!vm.ended);
        vm.form_mut("frmLife")
            .unwrap()
            .fields
            .insert("allowclose".to_string(), Variant::Bool(true));
        assert!(vm.unload_form_with_mode("frmLife", 0, &mut host).unwrap());
        assert!(vm.ended);
        assert_eq!(
            host.debug_output,
            vec![
                "Initialize",
                "Load",
                "Resize",
                "Activate",
                "Paint",
                "QueryUnload:0",
                "QueryUnload:0",
                "Unload",
                "Terminate",
            ]
        );
    }

    #[test]
    fn keypress_keypreview_validate_focus_and_mouse() {
        let frm_src = br#"VERSION 5.00
Begin VB.Form frmInput
   KeyPreview = -1 'True
   Begin VB.TextBox txtA
      Text = "invalid"
   End
   Begin VB.TextBox txtB
      Text = "ok"
   End
   Begin VB.CommandButton cmdNoVal
      CausesValidation = 0 'False
      Caption = "Cancel"
   End
End
Attribute VB_Name = "frmInput"
Option Explicit

Private Sub Form_KeyPress(KeyAscii As Integer)
    Debug.Print "FormKey:" & CStr(KeyAscii)
    If KeyAscii = 65 Then
        KeyAscii = 0
    End If
End Sub

Private Sub txtA_KeyPress(KeyAscii As Integer)
    Debug.Print "TxtKey:" & CStr(KeyAscii)
End Sub

Private Sub txtA_Validate(Cancel As Boolean)
    Debug.Print "Validate"
    If txtA.Text = "invalid" Then
        Cancel = True
    End If
End Sub

Private Sub txtA_LostFocus()
    Debug.Print "LostFocus"
End Sub

Private Sub cmdNoVal_GotFocus()
    Debug.Print "GotFocusNoVal"
End Sub

Private Sub txtA_MouseDown(Button As Integer, Shift As Integer, X As Single, Y As Single)
    Debug.Print "Mouse:" & CStr(Button) & "," & CStr(Shift)
End Sub
"#;
        let form = parse_frm(frm_src, "frmInput.frm").unwrap();
        let bundle = compile_project(&ProjectSources {
            project: VbProject {
                startup: "frmInput".to_string(),
                ..Default::default()
            },
            forms: vec![("frmInput.frm".to_string(), form)],
            modules: Vec::new(),
            classes: Vec::new(),
        })
        .unwrap();

        let mut vm = Vm::new(bundle);
        let mut host = HeadlessHost::new();
        vm.start(&mut host).unwrap();

        let id_a = vm.form("frmInput").unwrap().controls[0].id;
        let id_b = vm.form("frmInput").unwrap().controls[1].id;
        let id_cmd = vm.form("frmInput").unwrap().controls[2].id;

        assert!(vm.set_focus("frmInput", Some(id_a), &mut host).unwrap());
        // Cancelled at form KeyPress
        let rem_a = vm
            .dispatch_key_press("frmInput", Some(("txtA", None)), 65, &mut host)
            .unwrap();
        assert_eq!(rem_a, 0);
        // Propagated to control
        let rem_b = vm
            .dispatch_key_press("frmInput", Some(("txtA", None)), 66, &mut host)
            .unwrap();
        assert_eq!(rem_b, 66);

        // Moving focus to txtB blocked by Validate(Cancel=True)
        assert!(!vm.set_focus("frmInput", Some(id_b), &mut host).unwrap());
        assert_eq!(vm.form("frmInput").unwrap().focused_control, Some(id_a));

        // Moving focus to CausesValidation=False skips Validate
        assert!(vm.set_focus("frmInput", Some(id_cmd), &mut host).unwrap());
        assert_eq!(vm.form("frmInput").unwrap().focused_control, Some(id_cmd));

        vm.fire_control_event(
            "frmInput",
            "txtA",
            None,
            "MouseDown",
            vec![
                Variant::Integer(1),
                Variant::Integer(2),
                Variant::Single(15.0),
                Variant::Single(30.0),
            ],
            &mut host,
        )
        .unwrap();

        assert_eq!(
            host.debug_output,
            vec![
                "FormKey:65",
                "FormKey:66",
                "TxtKey:66",
                "Validate",
                "LostFocus",
                "GotFocusNoVal",
                "Mouse:1,2",
            ]
        );
    }

    #[test]
    fn inet_openurl_and_async_execute_loopback() {
        use std::io::{Read, Write};
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let srv = std::thread::spawn(move || {
            for _ in 0..2 {
                if let Ok((mut sock, _)) = listener.accept() {
                    let mut buf = [0u8; 1024];
                    let _ = sock.read(&mut buf);
                    let resp = concat!(
                        "HTTP/1.1 200 OK\r\n",
                        "Content-Type: text/plain\r\n",
                        "X-Wolf: ok\r\n",
                        "Content-Length: 11\r\n",
                        "Connection: close\r\n\r\n",
                        "Hello,Inet!"
                    );
                    let _ = sock.write_all(resp.as_bytes());
                    let _ = sock.flush();
                }
            }
        });

        let frm_src = format!(
            r#"VERSION 5.00
Begin VB.Form frmInet
   Begin InetCtlsObjects.Inet Inet1
   End
End
Attribute VB_Name = "frmInet"
Option Explicit
Public LastState As Integer

Private Sub Inet1_StateChanged(ByVal State As Integer)
    LastState = State
End Sub

Public Sub TestSync()
    Dim body As String
    body = Inet1.OpenURL("http://{addr}/sync")
    Debug.Print body & "|" & CStr(Inet1.ResponseCode) & "|" & Inet1.GetHeader("X-Wolf")
End Sub

Public Sub TestAsync()
    Inet1.Execute "http://{addr}/async", "GET"
End Sub
"#
        );

        let form = parse_frm(frm_src.as_bytes(), "frmInet.frm").unwrap();
        let bundle = compile_project(&ProjectSources {
            project: VbProject {
                startup: "frmInet".to_string(),
                ..Default::default()
            },
            forms: vec![("frmInet.frm".to_string(), form)],
            modules: Vec::new(),
            classes: Vec::new(),
        })
        .unwrap();

        let mut vm = Vm::new(bundle);
        let mut host = HeadlessHost::new();
        vm.start(&mut host).unwrap();

        vm.fire_form_event("frmInet", "Load", Vec::new(), &mut host).ok();
        let pid_sync = vm
            .bundle
            .procs
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case("TestSync"))
            .unwrap()
            .id;
        vm.run_proc(
            pid_sync,
            Vec::new(),
            Some(ObjectRef::Form("frmInet".to_string())),
            &mut host,
        )
        .unwrap();
        assert_eq!(host.debug_output, vec!["Hello,Inet!|200|ok"]);

        let pid_async = vm
            .bundle
            .procs
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case("TestAsync"))
            .unwrap()
            .id;
        vm.run_proc(
            pid_async,
            Vec::new(),
            Some(ObjectRef::Form("frmInet".to_string())),
            &mut host,
        )
        .unwrap();

        for _ in 0..200 {
            vm.poll_async_controls(&mut host).unwrap();
            let executing = vm.net.inets.values().any(|s| s.still_executing);
            if !executing && vm.form("frmInet").unwrap().fields.get("laststate").and_then(|v| v.to_i64().ok()) == Some(12) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        }

        let last_state = vm
            .form("frmInet")
            .unwrap()
            .fields
            .get("laststate")
            .and_then(|v| v.to_i64().ok());
        assert_eq!(last_state, Some(12));
        let imm = compile_immediate_expr("Inet1.GetChunk(64, 0)").unwrap();
        let chunk = vm.eval_immediate(&imm, &mut host).unwrap();
        assert_eq!(chunk.to_vb_string(), "Hello,Inet!");

        let _ = srv.join();
    }

    #[test]
    fn winsock_tcp_server_client_loopback() {
        let frm_src = br#"VERSION 5.00
Begin VB.Form frmSock
   Begin MSWinsockLib.Winsock wsServer
   End
   Begin MSWinsockLib.Winsock wsClient
   End
End
Attribute VB_Name = "frmSock"
Option Explicit
Public Received As String

Private Sub Form_Load()
    wsServer.LocalPort = 0
    wsServer.Listen
    wsClient.Connect "127.0.0.1", wsServer.LocalPort
End Sub

Private Sub wsServer_ConnectionRequest(ByVal requestID As Long)
    wsServer.Accept requestID
    wsClient.SendData "PING-WOLF"
End Sub

Private Sub wsServer_DataArrival(ByVal bytesTotal As Long)
    Dim s As String
    wsServer.GetData s
    Received = s
End Sub
"#;
        let form = parse_frm(frm_src, "frmSock.frm").unwrap();
        let bundle = compile_project(&ProjectSources {
            project: VbProject {
                startup: "frmSock".to_string(),
                ..Default::default()
            },
            forms: vec![("frmSock.frm".to_string(), form)],
            modules: Vec::new(),
            classes: Vec::new(),
        })
        .unwrap();

        let mut vm = Vm::new(bundle);
        let mut host = HeadlessHost::new();
        vm.start(&mut host).unwrap();

        for _ in 0..100 {
            vm.poll_async_controls(&mut host).unwrap();
            let got = vm
                .form("frmSock")
                .unwrap()
                .fields
                .get("received")
                .map(Variant::to_vb_string)
                .unwrap_or_default();
            if got == "PING-WOLF" {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let got = vm
            .form("frmSock")
            .unwrap()
            .fields
            .get("received")
            .map(Variant::to_vb_string)
            .unwrap_or_default();
        assert_eq!(got, "PING-WOLF");
    }

    #[test]
    fn datagrid_flexgrid_listview_treeview_tabstrip_statusbar_suite() {
        let frm_src = br#"VERSION 5.00
Begin VB.Form frmControls
   Begin MSFlexGridLib.MSFlexGrid fg
      Rows = 2
      Cols = 2
   End
   Begin MSDataGridLib.DataGrid dg
      Rows = 2
      Cols = 2
   End
   Begin MSComctlLib.ListView lv
   End
   Begin MSComctlLib.TreeView tv
   End
   Begin MSComctlLib.TabStrip ts
   End
   Begin MSComctlLib.StatusBar sb
   End
   Begin MSComctlLib.ProgressBar pb
   End
   Begin MSComctlLib.Slider sld
   End
   Begin MSComDlg.CommonDialog cdl
      CancelError = -1 'True
   End
End
Attribute VB_Name = "frmControls"
Option Explicit

Private Sub Form_Load()
    Dim itm As Object
    Dim nRoot As Object
    Dim nChild As Object

    fg.TextMatrix(1, 0) = "A1"
    fg.AddItem "R2A" & vbTab & "R2B"
    fg.ColWidth(0) = 150
    Debug.Print "FG:" & fg.TextMatrix(2, 1) & ":" & CStr(fg.ColWidth(0))

    dg.Columns(0).Caption = "Name"
    Debug.Print "DG:" & dg.Columns(0).Caption

    lv.ColumnHeaders.Clear
    lv.ColumnHeaders.Add , "c1", "Col1", 120
    Set itm = lv.ListItems.Add(, "k1", "Item1")
    itm.SubItems(1) = "Sub1"
    Debug.Print "LV:" & lv.ListItems(1).Text & ":" & lv.ListItems(1).SubItems(1)

    Set nRoot = tv.Nodes.Add(, , "r", "Root")
    Set nChild = tv.Nodes.Add("r", 4, "ch", "Leaf")
    Debug.Print "TV:" & nChild.FullPath & ":" & CStr(nRoot.Children)

    ts.Tabs(2).Selected = True
    sb.Panels(1).Text = "OK"
    pb.Value = 55
    sld.Value = 7
    Debug.Print "UI:" & sb.Panels(1).Text & ":" & CStr(pb.Value) & ":" & CStr(sld.Value)

    cdl.ShowOpen
    Debug.Print "CDL:" & cdl.FileName

    On Error Resume Next
    cdl.ShowOpen
    Debug.Print "ERR:" & CStr(Err.Number)
End Sub
"#;
        let form = parse_frm(frm_src, "frmControls.frm").unwrap();
        let bundle = compile_project(&ProjectSources {
            project: VbProject {
                startup: "frmControls".to_string(),
                ..Default::default()
            },
            forms: vec![("frmControls.frm".to_string(), form)],
            modules: Vec::new(),
            classes: Vec::new(),
        })
        .unwrap();

        let mut vm = Vm::new(bundle);
        let mut host = HeadlessHost::new();
        host.common_dialog_reply = Some("/tmp/wolf_picked.txt".to_string());
        // Override after first call via separate run? Wait: Form_Load calls ShowOpen twice with same reply unless tested!
        vm.start(&mut host).unwrap();
        assert_eq!(
            host.debug_output,
            vec![
                "FG:R2B:150",
                "DG:Name",
                "LV:Item1:Sub1",
                "TV:Root\\Leaf:1",
                "UI:OK:55:7",
                "CDL:/tmp/wolf_picked.txt",
                "ERR:0",
            ]
        );
        // Verify CancelError = True raises 32755 when reply is None
        host.common_dialog_reply = None;
        let imm = compile_immediate_expr("cdl.ShowOpen").unwrap();
        let err = vm.eval_immediate(&imm, &mut host).unwrap_err();
        assert_eq!(err.number, 32755);
    }

    #[test]
    fn events_demo_example_end_to_end() {
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let vbp = manifest_dir.join("../../examples/events_demo/EventsDemo.vbp");
        let bundle = wb_compiler::compile_vbp_file(&vbp).unwrap();

        let mut vm = Vm::new(bundle);
        let mut host = HeadlessHost::new();
        vm.start(&mut host).unwrap();

        let lbl_idx = vm.form("frmDemo").unwrap().find_control_idx("lblStatus", None).unwrap();
        assert_eq!(
            vm.form("frmDemo").unwrap().controls[lbl_idx].get_str("caption"),
            "EventsDemo: Count = 0"
        );

        for _ in 0..4 {
            vm.fire_control_event("frmDemo", "cmdStep", None, "Click", Vec::new(), &mut host)
                .unwrap();
        }
        assert_eq!(
            vm.form("frmDemo").unwrap().controls[lbl_idx].get_str("caption"),
            "Blocked at limit! Value=9"
        );

        let key_x = vm
            .dispatch_key_press("frmDemo", Some(("txtInput", None)), 88, &mut host)
            .unwrap();
        assert_eq!(key_x, 0);
        assert_eq!(
            vm.form("frmDemo").unwrap().controls[lbl_idx].get_str("caption"),
            "KeyPreview intercepted X"
        );

        let chk_idx = vm.form("frmDemo").unwrap().find_control_idx("chkLock", None).unwrap();
        vm.form_mut("frmDemo").unwrap().controls[chk_idx]
            .set_prop("value", Variant::Long(1))
            .unwrap();
        assert!(!vm.unload_form_with_mode("frmDemo", 0, &mut host).unwrap());
        vm.form_mut("frmDemo").unwrap().controls[chk_idx]
            .set_prop("value", Variant::Long(0))
            .unwrap();
        assert!(vm.unload_form_with_mode("frmDemo", 0, &mut host).unwrap());
    }

    #[test]
    fn net_grid_demo_example_end_to_end() {
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let vbp = manifest_dir.join("../../examples/net_grid_demo/NetGridDemo.vbp");
        let bundle = wb_compiler::compile_vbp_file(&vbp).unwrap();

        let mut vm = Vm::new(bundle);
        let mut host = HeadlessHost::new();
        host.common_dialog_reply = Some("/tmp/netgrid.log".to_string());
        vm.start(&mut host).unwrap();

        let form = vm.form("frmMain").unwrap();
        let fg_idx = form.find_control_idx("fgData", None).unwrap();
        assert_eq!(form.controls[fg_idx].grid.get_cell(1, 0), "London");
        let dg_idx = form.find_control_idx("dgEdit", None).unwrap();
        assert_eq!(form.controls[dg_idx].grid.get_cell(1, 2), "Relay");
        let lv_idx = form.find_control_idx("lvItems", None).unwrap();
        assert_eq!(form.controls[lv_idx].list_view.items.len(), 2);

        let imm = compile_immediate_expr("tvNodes.Nodes(3).FullPath").unwrap();
        let path = vm.eval_immediate(&imm, &mut host).unwrap();
        assert_eq!(path.to_vb_string(), "Wolf Grid\\Region West\\Node 01");

        vm.fire_control_event("frmMain", "cmdBrowse", None, "Click", Vec::new(), &mut host)
            .unwrap();
        let sb_idx = vm
            .form("frmMain")
            .unwrap()
            .find_control_idx("sbBar", None)
            .unwrap();
        assert_eq!(
            vm.form("frmMain").unwrap().controls[sb_idx].status_panels[0].text,
            "/tmp/netgrid.log"
        );
    }

    #[test]
    fn data_control_sqlite_crud_and_two_way_binding() {
        let db_path = std::env::temp_dir().join(format!("wb_sqlite_test_{}.db", std::process::id()));
        let _ = std::fs::remove_file(&db_path);
        let db_str = db_path.display().to_string();

        let frm_src = format!(
            r#"VERSION 5.00
Begin VB.Form frmSqlite
   Caption = "SQLite Test"
   Begin VB.TextBox txtName
      DataSource = "dat1"
      DataField = "name"
   End
   Begin VB.Label lblEmail
      DataSource = "dat1"
      DataField = "email"
   End
   Begin VB.CheckBox chkActive
      DataSource = "dat1"
      DataField = "active"
   End
   Begin MSDataGridLib.DataGrid dgItems
      DataSource = "dat1"
      AllowUpdate = -1 'True
   End
   Begin VB.Data dat1
      Caption = "Items"
      DatabaseName = "{db_str}"
   End
End
Option Explicit

Private Sub Form_Load()
    dat1.ExecuteSql "CREATE TABLE people (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT, email TEXT, active INTEGER)"
    dat1.ExecuteSql "INSERT INTO people (name, email, active) VALUES ('Alice', 'a@wolf.test', 1)"
    dat1.ExecuteSql "INSERT INTO people (name, email, active) VALUES ('Bob', 'b@wolf.test', 0)"
    dat1.RecordSource = "people"
    dat1.Refresh
    Debug.Print "INIT:" & txtName.Text & ":" & lblEmail.Caption & ":" & CStr(chkActive.Value) & ":" & CStr(dat1.Recordset.RecordCount)
    dat1.Recordset.MoveNext
    Debug.Print "NEXT:" & dat1.Recordset!name & ":" & CStr(chkActive.Value)
    dat1.Recordset!name = "Bobby"
    dat1.Recordset.Update
    dat1.Recordset.AddNew
    txtName.Text = "Carol"
    dat1.Recordset!email = "c@wolf.test"
    chkActive.Value = 1
    dat1.UpdateRecord
    Debug.Print "AFTER_ADD:" & CStr(dat1.Recordset.RecordCount)
    dat1.Recordset.MoveFirst
    dat1.Recordset.Delete
    Debug.Print "AFTER_DEL:" & CStr(dat1.Recordset.RecordCount) & ":" & txtName.Text
End Sub

Private Sub dat1_Reposition()
    If Not dat1.Recordset.EOF And Not dat1.Recordset.BOF Then
        Debug.Print "REPO:" & CStr(dat1.Recordset.AbsolutePosition)
    End If
End Sub
"#
        );

        let form = parse_frm(frm_src.as_bytes(), "frmSqlite.frm").unwrap();
        let bundle = compile_project(&ProjectSources {
            project: VbProject {
                startup: "frmSqlite".to_string(),
                ..Default::default()
            },
            forms: vec![("frmSqlite.frm".to_string(), form)],
            modules: Vec::new(),
            classes: Vec::new(),
        })
        .unwrap();

        let mut vm = Vm::new(bundle);
        let mut host = HeadlessHost::new();
        vm.start(&mut host).unwrap();

        assert!(host.debug_output.contains(&"INIT:Alice:a@wolf.test:1:2".to_string()));
        assert!(host.debug_output.contains(&"NEXT:Bob:0".to_string()));
        assert!(host.debug_output.contains(&"AFTER_ADD:3".to_string()));
        assert!(host.debug_output.contains(&"AFTER_DEL:2:Bobby".to_string()));

        let dg_idx = vm.form("frmSqlite").unwrap().find_control_idx("dgItems", None).unwrap();
        assert_eq!(vm.form("frmSqlite").unwrap().controls[dg_idx].grid.rows, 3);
        assert_eq!(
            vm.form("frmSqlite").unwrap().controls[dg_idx].grid.get_cell(1, 1),
            "Bobby"
        );

        // Verify persistence on disk by reloading SQLite file in a second VM
        let frm_reload = format!(
            r#"VERSION 5.00
Begin VB.Form frmCheck
   Begin VB.TextBox txtName
      DataSource = "dat1"
      DataField = "name"
   End
   Begin VB.Data dat1
      DatabaseName = "{db_str}"
      RecordSource = "people"
   End
End
Option Explicit
Private Sub Form_Load()
    Debug.Print "RELOAD:" & CStr(dat1.Recordset.RecordCount) & ":" & txtName.Text
    dat1.Recordset.FindFirst "name = 'Carol'"
    Debug.Print "FOUND:" & CStr(dat1.Recordset.NoMatch) & ":" & txtName.Text
End Sub
"#
        );
        let form2 = parse_frm(frm_reload.as_bytes(), "frmCheck.frm").unwrap();
        let bundle2 = compile_project(&ProjectSources {
            project: VbProject {
                startup: "frmCheck".to_string(),
                ..Default::default()
            },
            forms: vec![("frmCheck.frm".to_string(), form2)],
            modules: Vec::new(),
            classes: Vec::new(),
        })
        .unwrap();
        let mut vm2 = Vm::new(bundle2);
        let mut host2 = HeadlessHost::new();
        vm2.start(&mut host2).unwrap();
        assert!(host2.debug_output.contains(&"RELOAD:2:Bobby".to_string()));
        assert!(host2.debug_output.contains(&"FOUND:False:Carol".to_string()));

        let _ = std::fs::remove_file(&db_path);
    }

    #[test]
    fn data_control_rest_api_crud_and_binding_loopback() {
        use std::io::{Read, Write};
        use std::sync::{Arc, Mutex};

        let items = Arc::new(Mutex::new(vec![
            serde_json::json!({"id": 1, "name": "Alpha", "qty": 10}),
            serde_json::json!({"id": 2, "name": "Beta", "qty": 20}),
        ]));
        let saw_auth = Arc::new(Mutex::new(false));

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stop_srv = Arc::clone(&stop);
        let items_srv = Arc::clone(&items);
        let auth_srv = Arc::clone(&saw_auth);

        let srv = std::thread::spawn(move || {
            listener.set_nonblocking(true).unwrap();
            while !stop_srv.load(std::sync::atomic::Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let mut buf = [0u8; 8192];
                        let n = stream.read(&mut buf).unwrap_or(0);
                        if n == 0 {
                            continue;
                        }
                        let req = String::from_utf8_lossy(&buf[..n]);
                        let mut parts = req.split("\r\n\r\n");
                        let head = parts.next().unwrap_or("");
                        let body_str = parts.next().unwrap_or("");
                        if head.to_ascii_lowercase().contains("x-wolf-key: secret123") {
                            *auth_srv.lock().unwrap() = true;
                        }
                        let first_line = head.lines().next().unwrap_or("");
                        let mut fl = first_line.split_whitespace();
                        let method = fl.next().unwrap_or("GET");
                        let path = fl.next().unwrap_or("/");

                        let (status, resp_body) = match (method, path) {
                            ("GET", "/items") => {
                                let guard = items_srv.lock().unwrap();
                                let payload = serde_json::json!({"data": {"items": *guard}});
                                ("200 OK", payload.to_string())
                            }
                            ("POST", "/items") => {
                                let mut obj: serde_json::Value =
                                    serde_json::from_str(body_str.trim()).unwrap_or(serde_json::json!({}));
                                let mut guard = items_srv.lock().unwrap();
                                let next_id = guard
                                    .iter()
                                    .filter_map(|v| v.get("id").and_then(|x| x.as_i64()))
                                    .max()
                                    .unwrap_or(0)
                                    + 1;
                                if let Some(map) = obj.as_object_mut() {
                                    map.insert("id".to_string(), serde_json::json!(next_id));
                                }
                                guard.push(obj.clone());
                                ("201 Created", obj.to_string())
                            }
                            ("PUT", p) if p.starts_with("/items/") => {
                                let id: i64 = p.trim_start_matches("/items/").parse().unwrap_or(0);
                                let patch: serde_json::Value =
                                    serde_json::from_str(body_str.trim()).unwrap_or(serde_json::json!({}));
                                let mut guard = items_srv.lock().unwrap();
                                if let Some(slot) = guard
                                    .iter_mut()
                                    .find(|v| v.get("id").and_then(|x| x.as_i64()) == Some(id))
                                    && let (Some(dst), Some(src)) =
                                        (slot.as_object_mut(), patch.as_object())
                                {
                                    for (k, v) in src {
                                        dst.insert(k.clone(), v.clone());
                                    }
                                    ("200 OK", serde_json::Value::Object(dst.clone()).to_string())
                                } else {
                                    ("404 Not Found", "{}".to_string())
                                }
                            }
                            ("DELETE", p) if p.starts_with("/items/") => {
                                let id: i64 = p.trim_start_matches("/items/").parse().unwrap_or(0);
                                let mut guard = items_srv.lock().unwrap();
                                guard.retain(|v| v.get("id").and_then(|x| x.as_i64()) != Some(id));
                                ("200 OK", "{}".to_string())
                            }
                            _ => ("404 Not Found", "{}".to_string()),
                        };

                        let resp = format!(
                            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{resp_body}",
                            resp_body.len()
                        );
                        let _ = stream.write_all(resp.as_bytes());
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(std::time::Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
        });

        let url = format!("http://{addr}/items");
        let frm_src = format!(
            r#"VERSION 5.00
Begin VB.Form frmRest
   Begin VB.TextBox txtName
      DataSource = "datApi"
      DataField = "name"
   End
   Begin VB.Data datApi
      Connect = "{url}"
      RecordSource = "data.items"
      Headers = "X-Wolf-Key: secret123"
   End
End
Option Explicit
Private Sub Form_Load()
    Debug.Print "GET:" & CStr(datApi.Recordset.RecordCount) & ":" & txtName.Text
    txtName.Text = "AlphaUpdated"
    datApi.UpdateRecord
    datApi.Recordset.AddNew
    txtName.Text = "Gamma"
    datApi.Recordset.Update
    datApi.Recordset.MoveFirst
    datApi.Recordset.MoveNext
    datApi.Recordset.Delete
    datApi.Refresh
    Debug.Print "FINAL:" & CStr(datApi.Recordset.RecordCount) & ":" & txtName.Text
End Sub
"#
        );

        let form = parse_frm(frm_src.as_bytes(), "frmRest.frm").unwrap();
        let bundle = compile_project(&ProjectSources {
            project: VbProject {
                startup: "frmRest".to_string(),
                ..Default::default()
            },
            forms: vec![("frmRest.frm".to_string(), form)],
            modules: Vec::new(),
            classes: Vec::new(),
        })
        .unwrap();

        let mut vm = Vm::new(bundle);
        let mut host = HeadlessHost::new();
        vm.start(&mut host).unwrap();
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        let _ = srv.join();

        assert!(*saw_auth.lock().unwrap(), "custom header should be sent");
        assert_eq!(
            host.debug_output,
            vec!["GET:2:Alpha", "FINAL:2:AlphaUpdated"]
        );
    }

    #[test]
    fn data_control_mariadb_opts_and_loopback() {
        let url_opts =
            data::parse_mariadb_opts("mariadb://wolf:pw@127.0.0.1:3307/appdb", "", "");
        assert!(url_opts.is_ok(), "mariadb:// URL should parse");

        let mysql_opts =
            data::parse_mariadb_opts("mysql://wolf:pw@127.0.0.1/appdb", "", "");
        assert!(mysql_opts.is_ok(), "mysql:// URL should parse");

        let semi_opts = data::parse_mariadb_opts(
            "Server=127.0.0.1;Port=3306;Database=appdb;",
            "wolf",
            "pw",
        );
        assert!(semi_opts.is_ok(), "semicolon MariaDB DSN should parse");

        let bad_port =
            data::parse_mariadb_opts("Server=127.0.0.1;Port=notaport;Database=appdb", "u", "p");
        assert!(bad_port.is_err(), "invalid MariaDB port must return Err");

        assert!(matches!(data::mysql_val_to_variant(None), Variant::Null));
        assert!(matches!(
            data::mysql_val_to_variant(Some(mysql::Value::NULL)),
            Variant::Null
        ));
        assert!(matches!(
            data::mysql_val_to_variant(Some(mysql::Value::Int(-42))),
            Variant::Long(-42)
        ));
        assert!(matches!(
            data::mysql_val_to_variant(Some(mysql::Value::UInt(99))),
            Variant::Long(99)
        ));
        assert!(matches!(
            data::mysql_val_to_variant(Some(mysql::Value::Bytes(b"MariaDB".to_vec()))),
            Variant::String(ref s) if s == "MariaDB"
        ));
        assert!(matches!(
            data::mysql_val_to_variant(Some(mysql::Value::Float(1.5))),
            Variant::Single(v) if (v - 1.5).abs() < 1e-6
        ));
        assert!(matches!(
            data::mysql_val_to_variant(Some(mysql::Value::Double(3.25))),
            Variant::Double(v) if (v - 3.25).abs() < 1e-9
        ));
        assert!(matches!(
            data::mysql_val_to_variant(Some(mysql::Value::Date(2026, 12, 11, 9, 5, 3, 0))),
            Variant::String(ref s) if s == "2026-12-11 09:05:03"
        ));
        assert!(matches!(
            data::mysql_val_to_variant(Some(mysql::Value::Time(false, 1, 2, 3, 4, 0))),
            Variant::String(ref s) if s == "26:03:04"
        ));

        // Verify Refresh against a closed loopback port fails cleanly without probing outside hosts
        let ephemeral = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let closed_port = ephemeral.local_addr().unwrap().port();
        drop(ephemeral);

        let frm_src = format!(
            r#"VERSION 5.00
Begin VB.Form frmMaria
   Begin VB.Data datMaria
      Connect = "mariadb://testuser:testpass@127.0.0.1:{closed_port}/testdb"
   End
End
Option Explicit
Private Sub Form_Load()
    On Error Resume Next
    datMaria.RecordSource = "contacts"
    datMaria.Refresh
    Debug.Print "ERR:" & CStr(Err.Number <> 0)
End Sub
"#
        );
        let form = parse_frm(frm_src.as_bytes(), "frmMaria.frm").unwrap();
        let bundle = compile_project(&ProjectSources {
            project: VbProject {
                startup: "frmMaria".to_string(),
                ..Default::default()
            },
            forms: vec![("frmMaria.frm".to_string(), form)],
            modules: Vec::new(),
            classes: Vec::new(),
        })
        .unwrap();
        let mut vm = Vm::new(bundle);
        let mut host = HeadlessHost::new();
        vm.start(&mut host).unwrap();
        assert_eq!(host.debug_output, vec!["ERR:True"]);
    }

    #[test]
    fn data_control_json_and_csv_files() {
        let json_path =
            std::env::temp_dir().join(format!("wb_data_test_{}.json", std::process::id()));
        let csv_path =
            std::env::temp_dir().join(format!("wb_data_test_{}.csv", std::process::id()));
        std::fs::write(
            &json_path,
            r#"[{"id":1,"title":"First"},{"id":2,"title":"Second"}]"#,
        )
        .unwrap();
        std::fs::write(&csv_path, "id,city\n1,Watford\n2,London\n").unwrap();

        let json_str = json_path.display().to_string();
        let csv_str = csv_path.display().to_string();
        let frm_src = format!(
            r#"VERSION 5.00
Begin VB.Form frmFiles
   Begin VB.TextBox txtTitle
      DataSource = "datJson"
      DataField = "title"
   End
   Begin VB.TextBox txtCity
      DataSource = "datCsv"
      DataField = "city"
   End
   Begin VB.Data datJson
      DatabaseName = "{json_str}"
   End
   Begin VB.Data datCsv
      DatabaseName = "{csv_str}"
   End
End
Option Explicit
Private Sub Form_Load()
    Debug.Print "JSON0:" & txtTitle.Text
    txtTitle.Text = "FirstEdited"
    datJson.UpdateRecord
    datJson.Recordset.AddNew
    txtTitle.Text = "Third"
    datJson.Recordset.Update
    datJson.Refresh
    Debug.Print "JSON_CNT:" & CStr(datJson.Recordset.RecordCount)
    Debug.Print "CSV0:" & txtCity.Text
    datCsv.Recordset.MoveNext
    Debug.Print "CSV1:" & txtCity.Text
    txtCity.Text = "Oxford"
    datCsv.UpdateRecord
End Sub
"#
        );

        let form = parse_frm(frm_src.as_bytes(), "frmFiles.frm").unwrap();
        let bundle = compile_project(&ProjectSources {
            project: VbProject {
                startup: "frmFiles".to_string(),
                ..Default::default()
            },
            forms: vec![("frmFiles.frm".to_string(), form)],
            modules: Vec::new(),
            classes: Vec::new(),
        })
        .unwrap();
        let mut vm = Vm::new(bundle);
        let mut host = HeadlessHost::new();
        vm.start(&mut host).unwrap();

        assert_eq!(
            host.debug_output,
            vec![
                "JSON0:First",
                "JSON_CNT:3",
                "CSV0:Watford",
                "CSV1:London",
            ]
        );
        let saved_json = std::fs::read_to_string(&json_path).unwrap();
        assert!(saved_json.contains("FirstEdited"));
        assert!(saved_json.contains("Third"));
        let saved_csv = std::fs::read_to_string(&csv_path).unwrap();
        assert!(saved_csv.contains("Oxford"));

        let _ = std::fs::remove_file(&json_path);
        let _ = std::fs::remove_file(&csv_path);
    }

    #[test]
    fn data_binding_demo_example_end_to_end() {
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let vbp = manifest_dir.join("../../examples/data_binding_demo/DataDemo.vbp");
        let bundle = wb_compiler::compile_vbp_file(&vbp).unwrap();

        let mut vm = Vm::new(bundle);
        let mut host = HeadlessHost::new();
        vm.start(&mut host).unwrap();

        let form = vm.form("frmData").unwrap();
        let name_idx = form.find_control_idx("txtName", None).unwrap();
        let chk_idx = form.find_control_idx("chkActive", None).unwrap();
        let dg_idx = form.find_control_idx("dgContacts", None).unwrap();
        assert_eq!(form.controls[name_idx].get_str("text"), "Alice Wolf");
        assert!(form.controls[chk_idx].get_bool("value", false));
        assert_eq!(form.controls[dg_idx].grid.rows, 3);

        vm.fire_control_event("frmData", "cmdAdd", None, "Click", Vec::new(), &mut host)
            .unwrap();
        let lbl_idx = vm.form("frmData").unwrap().find_control_idx("lblStatus", None).unwrap();
        assert_eq!(
            vm.form("frmData").unwrap().controls[lbl_idx].get_str("caption"),
            "Added record. Count = 3"
        );

        let imm = compile_immediate_expr("datContacts.Recordset.MoveFirst").unwrap();
        let _ = vm.eval_immediate(&imm, &mut host).unwrap();
        let name_id = {
            let f = vm.form_mut("frmData").unwrap();
            f.controls[name_idx]
                .set_prop("text", Variant::String("Alice Updated".to_string()))
                .unwrap();
            f.controls[name_idx].id
        };
        vm.dirty_bound_controls.insert(("frmdata".to_string(), name_id));
        vm.fire_control_event("frmData", "cmdSave", None, "Click", Vec::new(), &mut host)
            .unwrap();
        assert_eq!(
            vm.form("frmData").unwrap().controls[dg_idx].grid.get_cell(1, 1),
            "Alice Updated"
        );

        vm.fire_control_event("frmData", "cmdDelete", None, "Click", Vec::new(), &mut host)
            .unwrap();
        assert_eq!(
            vm.form("frmData").unwrap().controls[lbl_idx].get_str("caption"),
            "Deleted. Count = 2"
        );
    }

    #[test]
    fn console_io_command_args_and_exit_code() {
        let mod_src = r#"
Attribute VB_Name = "modMain"
Option Explicit

Public Sub Main()
    Console.Write "Prompt: "
    Dim name As String
    name = Console.ReadLine()
    Console.WriteLine "Hi " & name
    Console.WriteLine "Args=" & CStr(Console.ArgCount) & "|" & Console.Arg(1) & "|" & Command$
    If Console.Arg(1) = "--fail" Then
        Console.WriteError "fatal problem"
        Console.Quit 42
        Console.WriteLine "unreachable"
    End If
    Console.ExitCode = 7
End Sub
"#;
        let cm = parse_code_file(mod_src.as_bytes(), "modMain.bas", false).unwrap();
        let proj = VbProject {
            project_type: wb_syntax::ProjectType::Console,
            name: "ConsoleTest".to_string(),
            startup: "Sub Main".to_string(),
            ..Default::default()
        };
        let bundle = compile_project(&ProjectSources {
            project: proj,
            forms: Vec::new(),
            modules: vec![("modMain.bas".to_string(), cm)],
            classes: Vec::new(),
        })
        .unwrap();
        assert!(bundle.is_console);
        assert!(bundle.forms.is_empty());

        let mut vm1 = Vm::new(bundle.clone());
        vm1.set_command_args(vec!["alpha".to_string(), "beta".to_string()]);
        let mut h1 = HeadlessHost::new();
        h1.push_input_line("Shadow");
        vm1.start(&mut h1).unwrap();
        assert_eq!(vm1.exit_code, 7);
        assert_eq!(
            h1.console_output,
            vec!["Prompt: Hi Shadow", "Args=2|alpha|alpha beta"]
        );
        assert!(h1.console_errors.is_empty());

        let mut vm2 = Vm::new(bundle);
        vm2.set_command_args(vec!["--fail".to_string()]);
        let mut h2 = HeadlessHost::new();
        h2.push_input_line("User");
        vm2.start(&mut h2).unwrap();
        assert_eq!(vm2.exit_code, 42);
        assert!(vm2.ended);
        assert_eq!(h2.console_errors, vec!["fatal problem"]);
        assert!(!h2.console_output.iter().any(|l| l == "unreachable"));
    }

    #[test]
    fn console_examples_end_to_end() {
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));

        // 1. console_hello with arg & interactive stdin
        let hello_vbp = manifest_dir.join("../../examples/console_hello/ConsoleHello.vbp");
        let hello_bundle = wb_compiler::compile_vbp_file(&hello_vbp).unwrap();
        assert!(hello_bundle.is_console);

        let mut vm_hello = Vm::new(hello_bundle.clone());
        vm_hello.set_command_args(vec!["Paul".to_string()]);
        let mut h_hello = HeadlessHost::new();
        vm_hello.start(&mut h_hello).unwrap();
        assert_eq!(vm_hello.exit_code, 0);
        assert!(
            h_hello
                .console_output
                .iter()
                .any(|l| l.contains("Hello, Paul!"))
        );

        let mut vm_hello_in = Vm::new(hello_bundle);
        let mut h_hello_in = HeadlessHost::new();
        h_hello_in.push_input_line("Watford");
        vm_hello_in.start(&mut h_hello_in).unwrap();
        assert!(
            h_hello_in
                .console_output
                .iter()
                .any(|l| l.contains("Welcome, Watford!"))
        );

        // 2. console_log_analyzer with sample.log and missing file
        let log_vbp = manifest_dir.join("../../examples/console_log_analyzer/LogAnalyzer.vbp");
        let sample_log = manifest_dir.join("../../examples/console_log_analyzer/sample.log");
        let log_bundle = wb_compiler::compile_vbp_file(&log_vbp).unwrap();
        assert!(log_bundle.is_console);

        let mut vm_log = Vm::new(log_bundle.clone());
        vm_log.set_command_args(vec![sample_log.display().to_string()]);
        let mut h_log = HeadlessHost::new();
        vm_log.start(&mut h_log).unwrap();
        assert_eq!(vm_log.exit_code, 0);
        assert!(
            h_log
                .console_output
                .iter()
                .any(|l| l.contains("Lines=8 | INFO=4 | WARN=2 | ERROR=2"))
        );

        let mut vm_log_missing = Vm::new(log_bundle);
        vm_log_missing.set_command_args(vec!["/nonexistent/wolf_missing.log".to_string()]);
        let mut h_log_missing = HeadlessHost::new();
        vm_log_missing.start(&mut h_log_missing).unwrap();
        assert_eq!(vm_log_missing.exit_code, 1);
        assert!(!h_log_missing.console_errors.is_empty());

        // 3. console_task_cli add/list/done with temp store
        let task_vbp = manifest_dir.join("../../examples/console_task_cli/TaskCli.vbp");
        let task_bundle = wb_compiler::compile_vbp_file(&task_vbp).unwrap();
        assert!(task_bundle.is_console);

        let store_path =
            std::env::temp_dir().join(format!("wb_task_cli_{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&store_path);
        let store_str = store_path.display().to_string();

        let mut vm_add = Vm::new(task_bundle.clone());
        vm_add.set_command_args(vec![
            "--store".to_string(),
            store_str.clone(),
            "add".to_string(),
            "Ship console mode".to_string(),
        ]);
        let mut h_add = HeadlessHost::new();
        vm_add.start(&mut h_add).unwrap();
        assert_eq!(vm_add.exit_code, 0);

        let mut vm_done = Vm::new(task_bundle.clone());
        vm_done.set_command_args(vec![
            "--store".to_string(),
            store_str.clone(),
            "done".to_string(),
            "1".to_string(),
        ]);
        let mut h_done = HeadlessHost::new();
        vm_done.start(&mut h_done).unwrap();
        assert_eq!(vm_done.exit_code, 0);

        let mut vm_list = Vm::new(task_bundle);
        vm_list.set_command_args(vec![
            "--store".to_string(),
            store_str,
            "list".to_string(),
        ]);
        let mut h_list = HeadlessHost::new();
        vm_list.start(&mut h_list).unwrap();
        assert_eq!(
            h_list.console_output,
            vec!["1. [x] Ship console mode"]
        );
        let _ = std::fs::remove_file(&store_path);
    }

    #[test]
    fn new_gui_examples_end_to_end() {
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));

        // 1. WolfPad text editor
        let pad_vbp = manifest_dir.join("../../examples/notepad_editor/WolfPad.vbp");
        let pad_bundle = wb_compiler::compile_vbp_file(&pad_vbp).unwrap();
        assert!(!pad_bundle.is_console);

        let mut vm_pad = Vm::new(pad_bundle);
        let mut h_pad = HeadlessHost::new();
        vm_pad.start(&mut h_pad).unwrap();
        vm_pad
            .fire_control_event("frmEditor", "cmdUpper", None, "Click", Vec::new(), &mut h_pad)
            .unwrap();
        let body_idx = vm_pad
            .form("frmEditor")
            .unwrap()
            .find_control_idx("txtBody", None)
            .unwrap();
        assert!(
            vm_pad.form("frmEditor").unwrap().controls[body_idx]
                .get_str("text")
                .contains("WELCOME TO WOLFPAD!")
        );
        // MsgBox vbYesNoCancel with reply 2 (vbCancel) blocks close
        h_pad.msg_box_reply = 2;
        assert!(!vm_pad.unload_form_with_mode("frmEditor", 0, &mut h_pad).unwrap());
        // Pressing New resets IsDirty so close succeeds
        vm_pad
            .fire_control_event("frmEditor", "cmdNew", None, "Click", Vec::new(), &mut h_pad)
            .unwrap();
        assert!(vm_pad.unload_form_with_mode("frmEditor", 0, &mut h_pad).unwrap());

        // 2. Unit Converter
        let conv_vbp = manifest_dir.join("../../examples/unit_converter/UnitConverter.vbp");
        let conv_bundle = wb_compiler::compile_vbp_file(&conv_vbp).unwrap();
        assert!(!conv_bundle.is_console);

        let mut vm_conv = Vm::new(conv_bundle);
        let mut h_conv = HeadlessHost::new();
        vm_conv.start(&mut h_conv).unwrap();
        let res_idx = vm_conv
            .form("frmConverter")
            .unwrap()
            .find_control_idx("lblResult", None)
            .unwrap();
        assert!(
            vm_conv.form("frmConverter").unwrap().controls[res_idx]
                .get_str("caption")
                .contains("100 Kilometers = 62.1371 Miles")
        );
        vm_conv
            .fire_control_event("frmConverter", "cmdSwap", None, "Click", Vec::new(), &mut h_conv)
            .unwrap();
        assert!(
            vm_conv.form("frmConverter").unwrap().controls[res_idx]
                .get_str("caption")
                .contains("100 Miles = 160.9344 Kilometers")
        );
    }

    #[test]
    fn console_hidden_form_timer_and_data_service_end_to_end() {
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let svc_vbp = manifest_dir.join("../../examples/console_timer_service/HeartbeatService.vbp");
        let svc_bundle = wb_compiler::compile_vbp_file(&svc_vbp).unwrap();
        assert!(svc_bundle.is_console);
        assert_eq!(svc_bundle.forms.len(), 1);

        let mut vm = Vm::new(svc_bundle);
        vm.set_command_args(vec![
            "--interval=15".to_string(),
            "--ticks=3".to_string(),
            "--service=WolfMonTest".to_string(),
        ]);
        let mut host = HeadlessHost::new();
        vm.start(&mut host).unwrap();
        // Hidden form stays loaded for Timer & Data, never becomes a visible window
        assert_eq!(vm.visible_forms().count(), 0);
        // Even calling Show on a Console project's form never makes it visible
        vm.show_form("frmConsole", &mut host).unwrap();
        assert_eq!(vm.visible_forms().count(), 0);

        vm.run_console_loop(&mut host).unwrap();
        assert_eq!(vm.exit_code, 0);
        assert_eq!(vm.visible_forms().count(), 0);
        assert!(
            host.console_output
                .iter()
                .any(|l| l.contains("Completed 3 ticks. SQLite heartbeat count=3")),
            "console output was: {:?}",
            host.console_output
        );

        // Verify Console.Env reads process environment cleanly
        let env_mod = r#"
Attribute VB_Name = "modEnvTest"
Option Explicit
Public Sub Main()
    Console.WriteLine "PATH_NONEMPTY=" & CStr(Console.Env("PATH") <> "")
    Console.WriteLine "MISSING=" & CStr(Console.Env("WOLF_DEFINITELY_MISSING_VAR_XYZ") = "")
End Sub
"#;
        let cm = parse_code_file(env_mod.as_bytes(), "modEnvTest.bas", false).unwrap();
        let bundle = compile_project(&ProjectSources {
            project: VbProject {
                project_type: wb_syntax::ProjectType::Console,
                name: "EnvTest".to_string(),
                startup: "Sub Main".to_string(),
                ..Default::default()
            },
            forms: Vec::new(),
            modules: vec![("modEnvTest.bas".to_string(), cm)],
            classes: Vec::new(),
        })
        .unwrap();
        let mut vm_env = Vm::new(bundle);
        let mut h_env = HeadlessHost::new();
        vm_env.start(&mut h_env).unwrap();
        assert_eq!(h_env.console_output, vec!["PATH_NONEMPTY=True", "MISSING=True"]);
    }

    #[test]
    fn webbrowser_dom_events_history_and_example_end_to_end() {
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let browser_vbp = manifest_dir.join("../../examples/web_browser/WolfBrowser.vbp");
        let bundle = wb_compiler::compile_vbp_file(&browser_vbp).unwrap();
        assert!(!bundle.is_console);

        let mut vm = Vm::new(bundle);
        let mut host = HeadlessHost::new();
        vm.start(&mut host).unwrap();

        // Design-time URL = "about:wolfbasic" loaded automatically on Form_Load
        let form = vm.form("frmBrowser").unwrap();
        let wb_cid = form
            .controls
            .iter()
            .find(|c| c.name == "wbMain")
            .unwrap()
            .id;
        let lbl_idx = form.find_control_idx("lblDomInfo", None).unwrap();
        assert!(
            form.controls[lbl_idx]
                .get_str("caption")
                .contains("Wolf Basic WebBrowser"),
            "initial caption was: {}",
            form.controls[lbl_idx].get_str("caption")
        );

        // Clicking DOM Sandbox writes custom HTML via Document.Open / Write / Close
        vm.fire_control_event("frmBrowser", "cmdDomDemo", None, "Click", Vec::new(), &mut host)
            .unwrap();
        let imm_hdr = compile_immediate_expr(
            "frmBrowser.wbMain.Document.GetElementById(\"hdrMain\").InnerText & \"|\" & CStr(frmBrowser.wbMain.Document.Links.Length)",
        )
        .unwrap();
        assert_eq!(
            vm.eval_immediate(&imm_hdr, &mut host).unwrap().to_vb_string(),
            "Live VB6 HTML DOM|2"
        );

        // BeforeNavigate2 Cancel = True blocks *.blocked.test without changing LocationURL
        let prev_url = vm
            .browser_state("frmBrowser", wb_cid)
            .unwrap()
            .location_url
            .clone();
        let allowed = vm
            .browser_navigate(
                "frmBrowser",
                wb_cid,
                crate::browser::NavigationRequest {
                    url: "https://ads.blocked.test/popup".to_string(),
                    flags: 0,
                    target_frame: String::new(),
                    post_data: None,
                    headers: String::new(),
                    record_history: true,
                },
                &mut host,
            )
            .unwrap();
        assert!(!allowed);
        assert_eq!(
            vm.browser_state("frmBrowser", wb_cid).unwrap().location_url,
            prev_url
        );
        assert!(
            vm.form("frmBrowser").unwrap().controls[lbl_idx]
                .get_str("caption")
                .contains("Blocked by BeforeNavigate2")
        );

        // Navigate across data: HTML pages and verify GoBack / GoForward history & For Each Links
        let hist_frm = r#"
VERSION 5.00
Begin VB.Form frmHist
   Caption         =   "Hist"
   Begin SHDocVwCtl.WebBrowser wb1
      Height          =   3000
      Left            =   0
      Top             =   0
      Width           =   4000
   End
End
Attribute VB_Name = "frmHist"
Option Explicit

Public BackEnabled As Boolean
Public ForwardEnabled As Boolean
Public LinkDump As String

Private Sub wb1_CommandStateChange(ByVal Command As Long, ByVal Enable As Boolean)
    If Command = CSC_NAVIGATEBACK Then BackEnabled = Enable
    If Command = CSC_NAVIGATEFORWARD Then ForwardEnabled = Enable
End Sub

Public Sub RunTest()
    wb1.Navigate "data:text/html,<html><head><title>PageOne</title></head><body><a href=""https://wolfbasic.com/one"">One</a></body></html>"
    wb1.Navigate "data:text/html,<html><head><title>PageTwo</title></head><body><a href=""https://wolfbasic.com/a"">A</a><a href=""https://wolfbasic.com/b"">B</a></body></html>"
    Dim lnk As Variant
    LinkDump = ""
    For Each lnk In wb1.Document.Links
        LinkDump = LinkDump & lnk.InnerText & "=" & lnk.Href & ";"
    Next lnk
    Debug.Print wb1.LocationName & "|" & CStr(BackEnabled) & "|" & CStr(ForwardEnabled)
    wb1.GoBack
    Debug.Print wb1.LocationName & "|" & CStr(wb1.CanGoBack) & "|" & CStr(wb1.CanGoForward)
    wb1.GoForward
    Debug.Print wb1.LocationName & "|" & CStr(wb1.ReadyState = READYSTATE_COMPLETE)
    Debug.Print LinkDump
End Sub
"#;
        let fdef: FormDef = parse_frm(hist_frm.as_bytes(), "frmHist.frm").unwrap();
        let hbundle = compile_project(&ProjectSources {
            project: VbProject {
                startup: "frmHist".to_string(),
                ..Default::default()
            },
            forms: vec![("frmHist.frm".to_string(), fdef)],
            modules: Vec::new(),
            classes: Vec::new(),
        })
        .unwrap();
        let mut hvm = Vm::new(hbundle);
        let mut hhost = HeadlessHost::new();
        hvm.start(&mut hhost).unwrap();
        let run_call = compile_immediate_expr("frmHist.RunTest()").unwrap();
        let _ = hvm.eval_immediate(&run_call, &mut hhost);
        assert_eq!(
            hhost.debug_output,
            vec![
                "PageTwo|True|False",
                "PageOne|False|True",
                "PageTwo|True",
                "A=https://wolfbasic.com/a;B=https://wolfbasic.com/b;",
            ]
        );
    }

    #[test]
    fn wolfkit_enterprise_components_and_example_end_to_end() {
        // 1. Run examples/wolfkit_demo/WolfKitDemo.vbp end-to-end
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let demo_vbp = manifest_dir.join("../../examples/wolfkit_demo/WolfKitDemo.vbp");
        let demo_bundle = wb_compiler::compile_vbp_file(&demo_vbp).unwrap();
        assert!(demo_bundle.is_console);
        let mut dvm = Vm::new(demo_bundle);
        let mut dhost = HeadlessHost::new();
        dvm.start(&mut dhost).unwrap();
        assert!(
            dhost
                .console_output
                .iter()
                .any(|l| l == "AES-256 RoundTrip OK: True"),
            "output: {:?}",
            dhost.console_output
        );
        assert!(
            dhost.console_output.iter().any(|l| l
                == "SHA-256('abc'): BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD"),
            "output: {:?}",
            dhost.console_output
        );
        assert!(
            dhost
                .console_output
                .iter()
                .any(|l| l == "JWT Verified: True")
        );
        assert!(
            dhost
                .console_output
                .iter()
                .any(|l| l == "XML Vendor: IntelligentWolf Ltd | CSV Rows: 1")
        );

        // 2. Exercise Zip, Gzip, BinData, StringBuilder (self-append & coercion), Email MIME, Global, TypeOf
        let tmp_dir = std::env::temp_dir().join(format!(
            "wb_wolfkit_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let zip_path = tmp_dir.join("bundle.zip").display().to_string();
        let out_dir = tmp_dir.join("unzipped").display().to_string();

        let suite_code = format!(
            r#"
Option Explicit
Private gSb As New WolfStringBuilder

Public Sub Main()
    Dim glob As Object
    Set glob = CreateObject("Wolf.Global")
    Debug.Print "UNLOCK=" & CStr(glob.UnlockComponent("ANY")) & ":" & CStr(glob.UnlockStatus)

    gSb.Append "Wolf"
    gSb.AppendSb gSb
    Debug.Print "SB=" & gSb & "|LEN=" & CStr(gSb.Length) & "|TYPE=" & TypeName(gSb)
    Debug.Print "TYPEOF=" & CStr(TypeOf gSb Is WolfStringBuilder) & "," & CStr(TypeOf gSb Is Wolf.StringBuilder)

    Dim gz As Object
    Set gz = CreateObject("Wolf.Gzip")
    Dim compressed As String
    compressed = gz.CompressStringENC("Wolf Basic Pure Rust Runtime!", "utf-8", "base64")
    Debug.Print "GZ=" & gz.UncompressStringENC(compressed, "utf-8", "base64")

    Dim z As New Wolf.Zip
    z.NewZip "{zip_path}"
    z.AppendString "docs/readme.txt", "Hello from WolfZip!"
    z.AppendString "../evil/traversal.txt", "Sanitized!"
    Debug.Print "ZIP_WRITE=" & CStr(z.WriteZipAndClose())

    Dim zr As Object
    Set zr = CreateObject("Wolf.Zip")
    Debug.Print "ZIP_OPEN=" & CStr(zr.OpenZip("{zip_path}")) & "|N=" & CStr(zr.NumEntries)
    Dim entry As Object
    Set entry = zr.GetEntryByName("docs/readme.txt")
    Debug.Print "ENTRY=" & entry.UnzipToString(0, "utf-8")
    Debug.Print "UNZIP_CNT=" & CStr(zr.Unzip("{out_dir}"))

    Dim em As New WolfEmail
    em.From = "Wolf Basic <noreply@wolfbasic.com>"
    em.AddTo "Developer", "dev@wolf.uk.com"
    em.Subject = "Migration Complete"
    em.Body = "Your legacy VB6 suite now runs natively."
    em.AddStringAttachment "report.txt", "0 warnings"
    Dim mime As String
    mime = em.GetMime()
    Debug.Print "MIME_OK=" & CStr(InStr(1, mime, "Subject: Migration Complete") > 0 And InStr(1, mime, "report.txt") > 0)
End Sub
"#
        );

        let bundle = compile_test_bas(&suite_code);
        let mut vm = Vm::new(bundle);
        let mut host = HeadlessHost::new();
        vm.start(&mut host).unwrap();

        // Confirm ZipSlip path "../evil/traversal.txt" was sanitized inside `out_dir/evil/traversal.txt`
        assert!(tmp_dir.join("unzipped/docs/readme.txt").is_file());
        assert!(tmp_dir.join("unzipped/evil/traversal.txt").is_file());
        assert!(!tmp_dir.join("evil/traversal.txt").exists());
        let _ = std::fs::remove_dir_all(&tmp_dir);

        assert_eq!(
            host.debug_output,
            vec![
                "UNLOCK=1:2",
                "SB=WolfWolf|LEN=8|TYPE=WolfStringBuilder",
                "TYPEOF=True,True",
                "GZ=Wolf Basic Pure Rust Runtime!",
                "ZIP_WRITE=1",
                "ZIP_OPEN=1|N=2",
                "ENTRY=Hello from WolfZip!",
                "UNZIP_CNT=2",
                "MIME_OK=True",
            ]
        );
    }

    #[test]
    fn tabstrip_sstab_listbox_treeview_statusbar_and_datagrid_properties_work() {
        let frm_src = r#"VERSION 5.00
Begin VB.Form frmProps
   Caption         =   "Props Test"
   Begin MSComctlLib.TabStrip tsModern
      Tab             =   1
      TabCount        =   3
      TabCaptions     =   "General|Network|Security"
      Placement       =   1
      Style           =   2
      MultiRow        =   -1  'True
      TabFixedWidth   =   1500
      TabFixedHeight  =   420
   End
   Begin TabDlg.SSTab sstLegacy
      Tabs            =   2
      TabOrientation  =   2
      TabsPerRow      =   1
      TabCaption(0)   =   "First"
      TabCaption(1)   =   "Second"
   End
   Begin MSComctlLib.TabStrip tsNested
      BeginProperty Tabs
         BeginProperty Tab1
            Key        =   "k_one"
            Caption    =   "One"
         EndProperty
         BeginProperty Tab2
            Key        =   "k_two"
            Caption    =   "Two"
         EndProperty
      EndProperty
   End
   Begin VB.ListBox lstItems
      List            =   "Charlie|Alpha|Bravo"
      Sorted          =   -1  'True
      Columns         =   2
      MultiSelect     =   1
   End
   Begin MSComctlLib.StatusBar sbMain
      PanelTexts      =   "Ready|Connected|INS"
   End
   Begin MSComctlLib.ListView lvMain
      ColumnList      =   "Name|Role"
      ItemList        =   "Zoe;User|Ada;Admin"
      Sorted          =   -1  'True
   End
   Begin MSComctlLib.TreeView tvMain
      NodeList        =   "Root>Beta|Root>Alpha"
      PathSeparator   =   "/"
      Sorted          =   -1  'True
   End
   Begin MSDataGridLib.DataGrid dgMain
      ColumnHeaders   =   0   'False
   End
End
Attribute VB_Name = "frmProps"
Option Explicit

Private Sub Form_Load()
    Debug.Print "TS_INIT=" & CStr(tsModern.Tab) & "|" & CStr(tsModern.TabCount) & "|" & tsModern.Caption & "|" & tsModern.SelectedItem.Caption
    tsModern.Tab = 0
    tsModern.TabCaption(0) = "Overview"
    Debug.Print "TS_EDIT=" & tsModern.TabCaption(0) & "|" & tsModern.TabCaptions & "|" & CStr(tsModern.Tabs.Count)

    Debug.Print "SST_INIT=" & CStr(sstLegacy.Placement) & "|" & CStr(sstLegacy.MultiRow) & "|" & sstLegacy.TabCaption(1)
    Debug.Print "TS_NEST=" & tsNested.Tabs(2).Key & "=" & tsNested.Tabs(2).Caption

    Debug.Print "LST_INIT=" & lstItems.List(0) & "," & lstItems.List(1) & "," & lstItems.List(2) & "|COLS=" & CStr(lstItems.Columns)
    lstItems.AddItem "Delta"
    lstItems.Selected(0) = True
    lstItems.Selected(2) = True
    Debug.Print "LST_SEL=" & lstItems.List(2) & "|CNT=" & CStr(lstItems.SelCount)

    Debug.Print "SB=" & sbMain.Panels.Count & "|" & sbMain.Panels(2).Text
    Debug.Print "LV=" & lvMain.ColumnHeaders.Count & "|" & lvMain.ListItems(1).Text
    Dim n As Object
    Set n = tvMain.Nodes(2)
    n.Checked = True
    Debug.Print "TV=" & n.FullPath & "|CHK=" & CStr(n.Checked)
    Debug.Print "DG_CH=" & CStr(dgMain.ColumnHeaders) & "|COLS=" & CStr(dgMain.Columns.Count)
End Sub
"#;
        let form = parse_frm(frm_src.as_bytes(), "frmProps.frm").unwrap();
        let proj = VbProject {
            name: "PropsTest".to_string(),
            startup: "frmProps".to_string(),
            forms: vec!["frmProps.frm".to_string()],
            ..Default::default()
        };
        let bundle = compile_project(&ProjectSources {
            project: proj,
            forms: vec![("frmProps.frm".to_string(), form)],
            modules: Vec::new(),
            classes: Vec::new(),
        })
        .unwrap();

        let mut vm = Vm::new(bundle);
        let mut host = HeadlessHost::new();
        vm.start(&mut host).unwrap();

        assert_eq!(
            host.debug_output,
            vec![
                "TS_INIT=1|3|Network|Network",
                "TS_EDIT=Overview|Overview|Network|Security|3",
                "SST_INIT=2|True|Second",
                "TS_NEST=k_two=Two",
                "LST_INIT=Alpha,Bravo,Charlie|COLS=2",
                "LST_SEL=Charlie|CNT=2",
                "SB=3|Connected",
                "LV=2|Ada",
                "TV=Root/Alpha|CHK=True",
                "DG_CH=False|COLS=4",
            ]
        );
    }

    #[test]
    fn label_shape_and_webbrowser_runtime_defaults_match_inspector() {
        let frm = FormDef {
            name: "frmDef".to_string(),
            controls: vec![
                wb_syntax::ControlDef::new("VB.Label", "lbl1"),
                wb_syntax::ControlDef::new("VB.Shape", "shp1"),
                wb_syntax::ControlDef::new("VB.TextBox", "txt1"),
                wb_syntax::ControlDef::new("SHDocVwCtl.WebBrowser", "wb1"),
                wb_syntax::ControlDef::new("VB.HScrollBar", "hsb1"),
                wb_syntax::ControlDef::new("MSComctlLib.Slider", "sld1"),
                wb_syntax::ControlDef::new("MSFlexGridLib.MSFlexGrid", "fg1"),
            ],
            ..Default::default()
        };
        let rt = RuntimeForm::from_def(&frm);
        assert_eq!(rt.controls[0].get_i64("borderstyle", -1), 0); // Label BorderStyle = None
        assert_eq!(rt.controls[1].get_i64("backstyle", -1), 0); // Shape BackStyle = Transparent
        assert_eq!(rt.controls[2].get_i64("backcolor", 0) as u32, 0x8000_0005); // TextBox WindowBg
        assert!(rt.controls[3].get_bool("addressbar", false));
        assert!(rt.controls[3].get_bool("toolbar", false));
        assert!(rt.controls[3].get_bool("statusbar", false));
        assert_eq!(rt.controls[4].get_i64("largechange", 0), 10);
        assert_eq!(rt.controls[5].get_i64("largechange", 0), 2);
        assert!(rt.controls[6].get_bool("gridlines", false));
    }

    #[test]
    fn wolfkit_form_controls_initialize_from_frm_props_and_interoperate() {
        let frm_src = r#"
VERSION 5.00
Begin VB.Form frmWolfCtrls
   Caption         =   "Wolf Kit Form Controls"
   Begin Wolf.Crypt crypt1
      HashAlgorithm   =   "sha256"
      EncodingMode    =   "hexlower"
      KeyLength       =   256
      Left            =   240
      Top             =   240
   End
   Begin Wolf.JsonObject json1
      EmitCompact     =   -1  'True
      Left            =   960
      Top             =   240
   End
   Begin Wolf.StringBuilder wsb1
      Text            =   "Hello "
      Left            =   1680
      Top             =   240
   End
   Begin Wolf.MailMan mailman1
      SmtpHost        =   "smtp.example.com"
      SmtpPort        =   587
      StartTLS        =   -1  'True
      Left            =   2400
      Top             =   240
   End
   Begin Wolf.Email email1
      From            =   "sender@example.com"
      To              =   "reader@example.com"
      Subject         =   "Wolf Basic Controls"
      Body            =   "Dropped right onto a form!"
      Left            =   3120
      Top             =   240
   End
End
Attribute VB_Name = "frmWolfCtrls"
Option Explicit

Private Sub Form_Load()
    Dim digest As String
    digest = crypt1.HashStringENC("wolf")
    json1.UpdateString "hash", digest
    wsb1.Append "World"
    Dim sbText As String
    sbText = wsb1
    Dim mime As String
    mime = mailman1.RenderToMime(email1)
    Dim mm As Object
    Set mm = CreateObject("Wolf.MailMan")
    Dim mime2 As String
    mime2 = mm.RenderToMime(email1)
    Debug.Print CStr(Len(digest)) & "|" & json1.StringOf("hash") & "|" & sbText
    Debug.Print CStr(InStr(1, mime, "Subject: Wolf Basic Controls") > 0) & "|" & CStr(InStr(1, mime2, "Dropped right onto a form!") > 0)
    Debug.Print CStr(mailman1.SmtpPort) & "|" & CStr(crypt1.KeyLength)
End Sub
"#;
        let fdef = parse_frm(frm_src.as_bytes(), "frmWolfCtrls.frm").unwrap();
        let bundle = compile_project(&ProjectSources {
            project: VbProject {
                startup: "frmWolfCtrls".to_string(),
                ..Default::default()
            },
            forms: vec![("frmWolfCtrls.frm".to_string(), fdef)],
            modules: Vec::new(),
            classes: Vec::new(),
        })
        .unwrap();
        let mut vm = Vm::new(bundle);
        let mut host = HeadlessHost::new();
        vm.start(&mut host).unwrap();
        assert_eq!(host.debug_output.len(), 3);
        assert!(host.debug_output[0].starts_with("64|"));
        assert!(host.debug_output[0].ends_with("|Hello World"));
        assert_eq!(host.debug_output[1], "True|True");
        assert_eq!(host.debug_output[2], "587|256");
    }

    #[test]
    fn webbrowser_css_cascade_hidden_elements_columns_and_wolfbasic_html_layout() {
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let html = std::fs::read_to_string(manifest_dir.join("../../website/index.html")).unwrap();
        let css = std::fs::read_to_string(manifest_dir.join("../../website/styles.css")).unwrap();
        let doc = crate::browser::parse_html_document_with_css(&html, "https://wolfbasic.com/", &css);

        // Dark theme canvas resolved from :root, [data-theme="dark"] (--bg-canvas: #15191e)
        assert_eq!(doc.page_style.bg_color, [0x15, 0x19, 0x1E, 255]);
        assert!(doc.page_style.explicit_bg);

        // Hidden elements excluded from rendered document text & image list
        assert!(
            !doc.body_inner_text.contains("Skip to main content"),
            "skip-link must stay hidden"
        );
        assert!(
            !doc.body_inner_text.contains("Private WithEvents mWorker"),
            "hidden tabpanel #panel-ide-code must not leak into rendered output"
        );
        assert!(
            !doc.images.iter().any(|i| i.src.contains("wolfbasic-logo-dark.png")),
            "dark theme must hide .logo-for-light"
        );
        assert!(
            doc.images.iter().any(|i| i.src.contains("wolfbasic-logo.png")),
            "dark theme must keep .logo-for-dark"
        );

        // Walk blocks recursively and verify Columns + styled primary accent button
        fn inspect(
            blocks: &[crate::browser::DocBlock],
            saw_columns: &mut bool,
            saw_accent_btn: &mut bool,
        ) {
            for b in blocks {
                match b {
                    crate::browser::DocBlock::Columns { columns, .. } => {
                        *saw_columns = true;
                        for col in columns {
                            inspect(col, saw_columns, saw_accent_btn);
                        }
                    }
                    crate::browser::DocBlock::Container { children, .. } => {
                        inspect(children, saw_columns, saw_accent_btn);
                    }
                    crate::browser::DocBlock::Paragraph { spans, .. } => {
                        for sp in spans {
                            if sp.style.button_padding
                                && sp.style.bg_color == Some([0xE0, 0x7B, 0x2A, 255])
                            {
                                *saw_accent_btn = true;
                            }
                        }
                    }
                    crate::browser::DocBlock::NavBar { items, .. } => {
                        for it in items {
                            if let crate::browser::NavItem::Span(sp) = it
                                && sp.style.button_padding
                                && sp.style.bg_color == Some([0xE0, 0x7B, 0x2A, 255])
                            {
                                *saw_accent_btn = true;
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        let mut saw_columns = false;
        let mut saw_accent_btn = false;
        inspect(&doc.blocks, &mut saw_columns, &mut saw_accent_btn);
        assert!(saw_columns, "CSS grid/flex layout should produce Columns blocks");
        assert!(saw_accent_btn, "Primary button should carry resolved #e07b2a --accent fill");
    }
}
