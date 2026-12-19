pub mod ast;
pub mod encoding;
pub mod error;
pub mod events;
pub mod frm;
pub mod lexer;
pub mod parser;
pub mod vbp;

pub use encoding::decode_vb6_bytes;
pub use error::{Span, SyntaxError};
pub use events::{EventSig, default_event_for_control, events_for_control, find_event_sig, format_event_params};
pub use frm::{
    CodeModuleFile, ControlDef, FormDef, PropValue, parse_code_file, parse_frm, parse_prop_value,
    px_to_twips, serialize_frm, twips_to_px,
};
pub use parser::{parse_expr_snippet, parse_module_code};
pub use vbp::{NamedModuleRef, ProjectType, VbProject, parse_vbp, serialize_vbp};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_cp1252_and_utf8() {
        let bytes = [b'H', b'i', b' ', 0x93, b'V', b'B', b'6', 0x94, b' ', 0xA3, b'5'];
        assert_eq!(decode_vb6_bytes(&bytes), "Hi \u{201C}VB6\u{201D} \u{00A3}5");
        let utf8 = "\u{FEFF}Caption = \"Wolf Basic £10\"\r\n".as_bytes();
        assert_eq!(decode_vb6_bytes(utf8), "Caption = \"Wolf Basic £10\"\n");
    }

    #[test]
    fn vbp_round_trip() {
        let sample = "\
Type=Exe
Form=Form1.frm
Module=modMath; modMath.bas
Class=clsCalc; clsCalc.cls
Startup=\"Form1\"
ExeName32=\"Calc.exe\"
Name=\"Calculator\"
Title=\"Wolf Calc\"
MajorVer=1
MinorVer=2
RevisionVer=3
";
        let parsed = parse_vbp(sample.as_bytes(), "Calculator.vbp").unwrap();
        assert_eq!(parsed.name, "Calculator");
        assert_eq!(parsed.forms, vec!["Form1.frm"]);
        assert_eq!(parsed.modules[0].name, "modMath");
        assert_eq!(parsed.classes[0].name, "clsCalc");
        let re = serialize_vbp(&parsed);
        let reparsed = parse_vbp(re.as_bytes(), "Calculator.vbp").unwrap();
        assert_eq!(parsed, reparsed);
    }

    #[test]
    fn frm_round_trip_nested_and_colors() {
        let frm = "\
VERSION 5.00
Begin VB.Form frmMain
   BackColor       =   &H00F2F0EC&
   Caption         =   \"Demo\"
   ClientHeight    =   3600
   ClientWidth     =   4800
   Begin VB.Frame Frame1
      Caption         =   \"Group\"
      Height          =   1800
      Left            =   120
      Top             =   120
      Width           =   2400
      Begin VB.CommandButton cmdOk
         Caption         =   \"OK\"
         Default         =   -1  'True
         BeginProperty Font
            Name            =   \"Tahoma\"
            Size            =   9.75
         EndProperty
         Height          =   495
         Left            =   240
         Top             =   360
         Width           =   1215
      End
   End
End
Attribute VB_Name = \"frmMain\"
Option Explicit

Private Sub cmdOk_Click()
   MsgBox \"Hello \" & \"World\", vbInformation, \"Hi\"
End Sub
";
        let parsed = parse_frm(frm.as_bytes(), "frmMain.frm").unwrap();
        assert_eq!(parsed.name, "frmMain");
        assert_eq!(parsed.controls.len(), 1);
        assert_eq!(parsed.controls[0].children.len(), 1);
        assert!(parsed.controls[0].children[0].get_bool("Default", false));
        let serialized = serialize_frm(&parsed);
        let reparsed = parse_frm(serialized.as_bytes(), "frmMain.frm").unwrap();
        assert_eq!(parsed.name, reparsed.name);
        assert_eq!(parsed.controls, reparsed.controls);

        let ast = parse_module_code(&parsed.code, "frmMain.frm", parsed.code_start_line).unwrap();
        assert!(ast.option_explicit);
        assert_eq!(ast.procs.len(), 1);
        assert_eq!(ast.procs[0].name, "cmdOk_Click");
    }

    #[test]
    fn parses_complex_vb6_constructs() {
        let code = "\
Option Explicit
Option Base 1

Public Enum CalcOp
    OpAdd = 1
    OpSub
End Enum

Private Type Point2D
    X As Double
    Y As Double
End Type

Public Function Compute(ByVal a As Double, Optional ByVal b As Double = 10) As Double
    On Error GoTo ErrHandler
    Dim i As Long
    For i = 1 To 5 Step 1
        If i = 3 Then Exit For
    Next i
    Select Case a
        Case 1 To 5, Is > 10
            Compute = a + b
        Case Else
            Compute = a - b
    End Select
    Exit Function
ErrHandler:
    Compute = 0
End Function
";
        let ast = parse_module_code(code, "modTest.bas", 1).unwrap();
        assert!(ast.option_explicit);
        assert_eq!(ast.option_base, 1);
        assert_eq!(ast.enums.len(), 1);
        assert_eq!(ast.types.len(), 1);
        assert_eq!(ast.procs.len(), 1);
    }

    #[test]
    fn parses_withevents_event_raiseevent_and_catalog() {
        let code = "\
Option Explicit
Public Event Changed(ByVal NewValue As Long)
Public Event Ping()
Private WithEvents mCounter As clsCounter

Public Sub DoWork()
    RaiseEvent Changed(42)
    RaiseEvent Ping
End Sub
";
        let ast = parse_module_code(code, "frmTest.frm", 1).unwrap();
        assert_eq!(ast.events.len(), 2);
        assert_eq!(ast.events[0].1, "Changed");
        assert_eq!(ast.vars.len(), 1);
        assert!(ast.vars[0].2[0].with_events);
        assert_eq!(ast.vars[0].2[0].name, "mCounter");

        let bad = "Private WithEvents mBad As New clsCounter\n";
        assert!(parse_module_code(bad, "frmBad.frm", 1).is_err());

        assert!(find_event_sig("VB.Form", "QueryUnload").is_some());
        assert_eq!(
            format_event_params(
                find_event_sig("VB.TextBox", "KeyPress").unwrap().params,
                true
            ),
            "Index As Integer, KeyAscii As Integer"
        );
        assert_eq!(format_event_params("", true), "Index As Integer");
    }

    #[test]
    fn vbp_console_round_trip() {
        let sample = "\
Type=Console
Module=modMain; modMain.bas
Startup=\"Sub Main\"
Command32=\"--verbose hello\"
Name=\"ConsoleApp\"
Title=\"Wolf Console Tool\"
MajorVer=1
MinorVer=0
RevisionVer=0
";
        let parsed = parse_vbp(sample.as_bytes(), "ConsoleApp.vbp").unwrap();
        assert_eq!(parsed.project_type, ProjectType::Console);
        assert!(parsed.project_type.is_console());
        assert!(parsed.forms.is_empty());
        assert_eq!(parsed.modules.len(), 1);
        assert_eq!(parsed.startup, "Sub Main");
        assert_eq!(parsed.command_args, "--verbose hello");

        let re = serialize_vbp(&parsed);
        let reparsed = parse_vbp(re.as_bytes(), "ConsoleApp.vbp").unwrap();
        assert_eq!(parsed, reparsed);

        let omitted_startup = "Type=Console\nModule=modMain; modMain.bas\nName=\"NoStartup\"\n";
        let p2 = parse_vbp(omitted_startup.as_bytes(), "NoStartup.vbp").unwrap();
        assert_eq!(p2.startup, "Sub Main");
    }

    #[test]
    fn nested_begin_property_and_flat_control_indexing() {
        let src = "\
VERSION 5.00
Begin VB.Form frmTabs
   Caption         =   \"Tabs Test\"
   Begin VB.Frame fraOuter
      Caption      =   \"Outer\"
      Begin VB.CommandButton cmdInner
         Caption   =   \"Inner\"
      End
      Begin MSComctlLib.TabStrip tsMain
         BeginProperty Tabs
            BeginProperty Tab1
               Key       =   \"general\"
               Caption   =   \"General\"
            EndProperty
            BeginProperty Tab2
               Key       =   \"advanced\"
               Caption   =   \"Advanced\"
            EndProperty
         EndProperty
      End
   End
   Begin VB.Label lblAfter
      Caption      =   \"After\"
   End
End
Attribute VB_Name = \"frmTabs\"
";
        let form = parse_frm(src.as_bytes(), "frmTabs.frm").unwrap();
        let meta = form.flat_controls_meta();
        assert_eq!(meta.len(), 4);
        assert_eq!(meta[0].1, "fraOuter");
        assert_eq!(meta[0].4, None);
        assert_eq!(meta[1].1, "cmdInner");
        assert_eq!(meta[1].4.as_deref(), Some("fraOuter"));
        assert_eq!(meta[2].1, "tsMain");
        assert_eq!(meta[2].4.as_deref(), Some("fraOuter"));
        assert_eq!(meta[3].1, "lblAfter");
        assert_eq!(meta[3].4, None);

        let ts = form.control_by_flat_idx(2).unwrap();
        match ts.get_prop("Tabs") {
            Some(PropValue::SubProps(root)) => {
                assert!(root.contains_key("Tab1"));
                assert!(root.contains_key("Tab2"));
            }
            other => panic!("Expected nested SubProps for Tabs, got {other:?}"),
        }

        // Round-trip serialize -> re-parse preserves nested BeginProperty blocks
        let saved = serialize_frm(&form);
        let reparsed = parse_frm(saved.as_bytes(), "frmTabs.frm").unwrap();
        assert_eq!(reparsed.flat_controls_meta(), meta);
        assert!(reparsed.control_by_flat_idx(2).unwrap().get_prop("Tabs").is_some());

        // Mutate nested control by flat index, then remove it
        let mut form_mut = form.clone();
        form_mut
            .control_by_flat_idx_mut(1)
            .unwrap()
            .properties
            .insert("Caption".to_string(), PropValue::String("Updated".to_string()));
        assert_eq!(
            form_mut.control_by_flat_idx(1).unwrap().get_str("Caption", ""),
            "Updated"
        );
        assert_eq!(
            form_mut.parent_name_by_flat_idx(1).as_deref(),
            Some("fraOuter")
        );
        assert!(form_mut.remove_control_by_flat_idx(1));
        assert_eq!(form_mut.flat_controls_meta().len(), 3);
        assert_eq!(form_mut.control_by_flat_idx(1).unwrap().name, "tsMain");
    }
}
