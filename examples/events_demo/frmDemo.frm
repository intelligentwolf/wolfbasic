VERSION 5.00
Begin VB.Form frmDemo
   Caption         =   "Wolf Basic Events & Classes Demo"
   ClientHeight    =   4200
   ClientWidth     =   6600
   KeyPreview      =   -1  'True
   Begin VB.CommandButton cmdStep
      Caption         =   "Increment (+3)"
      Height          =   495
      Left            =   360
      Top             =   360
      Width           =   1935
   End
   Begin VB.TextBox txtInput
      Height          =   375
      Left            =   360
      Text            =   "ok"
      Top             =   1080
      Width           =   2415
   End
   Begin VB.CheckBox chkLock
      Caption         =   "Lock Form Close (QueryUnload Cancel)"
      Height          =   315
      Left            =   360
      Top             =   1680
      Width           =   3615
   End
   Begin VB.Label lblStatus
      Caption         =   "Ready"
      Height          =   375
      Left            =   360
      Top             =   2280
      Width           =   5775
   End
End
Attribute VB_Name = "frmDemo"
Option Explicit

Private WithEvents mCounter As clsCounter
Public LastKeyIntercepted As Integer

Private Sub Form_Load()
    modHelpers.AppBanner = "EventsDemo"
    Set mCounter = New clsCounter
    lblStatus.Caption = modHelpers.FormatCount(mCounter.Value)
End Sub

Private Sub cmdStep_Click()
    If Not mCounter.Increment(3) Then
        lblStatus.Caption = "Blocked at limit! Value=" & CStr(mCounter.Value)
    End If
End Sub

Private Sub mCounter_Changed(ByVal NewValue As Long, ByRef Cancel As Boolean)
    If NewValue > 10 Then
        Cancel = True
    Else
        lblStatus.Caption = modHelpers.FormatCount(NewValue)
    End If
End Sub

Private Sub Form_KeyPress(KeyAscii As Integer)
    If KeyAscii = 88 Then
        LastKeyIntercepted = KeyAscii
        lblStatus.Caption = "KeyPreview intercepted X"
        KeyAscii = 0
    End If
End Sub

Private Sub txtInput_KeyPress(KeyAscii As Integer)
    lblStatus.Caption = "txtInput got KeyAscii=" & CStr(KeyAscii)
End Sub

Private Sub txtInput_Validate(Cancel As Boolean)
    If txtInput.Text = "bad" Then
        Cancel = True
        lblStatus.Caption = "Validation failed"
    End If
End Sub

Private Sub Form_QueryUnload(Cancel As Integer, UnloadMode As Integer)
    If chkLock.Value = 1 Then
        Cancel = 1
        lblStatus.Caption = "Close blocked by QueryUnload"
    End If
End Sub
