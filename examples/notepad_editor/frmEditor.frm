VERSION 5.00
Begin VB.Form frmEditor
   Caption         =   "WolfPad — Text Editor"
   ClientHeight    =   6240
   ClientWidth     =   9000
   Begin VB.CommandButton cmdNew
      Caption         =   "New"
      Height          =   375
      Left            =   180
      Top             =   180
      Width           =   840
   End
   Begin VB.CommandButton cmdOpen
      Caption         =   "Open..."
      Height          =   375
      Left            =   1140
      Top             =   180
      Width           =   960
   End
   Begin VB.CommandButton cmdSave
      Caption         =   "Save..."
      Height          =   375
      Left            =   2220
      Top             =   180
      Width           =   960
   End
   Begin VB.TextBox txtFind
      Height          =   360
      Left            =   3420
      Text            =   "Wolf"
      Top             =   180
      Width           =   2160
   End
   Begin VB.CommandButton cmdFind
      Caption         =   "Find"
      Height          =   375
      Left            =   5700
      Top             =   180
      Width           =   840
   End
   Begin VB.CommandButton cmdUpper
      Caption         =   "UPPERCASE"
      Height          =   375
      Left            =   6660
      Top             =   180
      Width           =   1260
   End
   Begin VB.TextBox txtBody
      Height          =   4920
      Left            =   180
      MultiLine       =   -1  'True
      Text            =   "Welcome to WolfPad, built in Wolf Basic."
      Top             =   720
      Width           =   8640
   End
   Begin MSComctlLib.StatusBar sbStatus
      Height          =   360
      Left            =   180
      Top             =   5760
      Width           =   8640
   End
   Begin MSComDlg.CommonDialog cdlFile
      Filter          =   "Text Files (*.txt)|*.txt|All Files (*.*)|*.*"
      Left            =   8280
      Top             =   180
   End
End
Attribute VB_Name = "frmEditor"
Option Explicit

Public CurrentPath As String
Public IsDirty As Boolean
Private mIgnoreDirty As Boolean

Private Sub Form_Load()
    sbStatus.Panels.Clear
    sbStatus.Panels.Add , "file", "(Untitled)"
    sbStatus.Panels.Add , "stats", "0 lines | 0 words | 0 chars"
    sbStatus.Panels.Add , "state", "Clean"
    mIgnoreDirty = True
    txtBody.Text = "Welcome to WolfPad!" & vbLf & "Type notes here or open a .txt file."
    mIgnoreDirty = False
    IsDirty = False
    UpdateStats
End Sub

Public Sub UpdateStats()
    Dim body As String
    Dim linesArr As Variant
    Dim wordsArr As Variant
    Dim lineCount As Long
    Dim wordCount As Long
    Dim i As Long

    body = Replace(txtBody.Text, vbCrLf, vbLf)
    If body = "" Then
        lineCount = 0
        wordCount = 0
    Else
        linesArr = Split(body, vbLf)
        lineCount = UBound(linesArr) - LBound(linesArr) + 1
        wordsArr = Split(Replace(body, vbLf, " "), " ")
        wordCount = 0
        For i = LBound(wordsArr) To UBound(wordsArr)
            If Trim$(CStr(wordsArr(i))) <> "" Then
                wordCount = wordCount + 1
            End If
        Next i
    End If

    If CurrentPath = "" Then
        sbStatus.Panels(1).Text = "(Untitled)"
    Else
        sbStatus.Panels(1).Text = CurrentPath
    End If
    sbStatus.Panels(2).Text = CStr(lineCount) & " lines | " & CStr(wordCount) & " words | " & CStr(Len(body)) & " chars"
    sbStatus.Panels(3).Text = IIf(IsDirty, "Modified", "Saved")
End Sub

Private Sub txtBody_Change()
    If Not mIgnoreDirty Then
        IsDirty = True
    End If
    UpdateStats
End Sub

Private Sub cmdNew_Click()
    CurrentPath = ""
    mIgnoreDirty = True
    txtBody.Text = ""
    mIgnoreDirty = False
    IsDirty = False
    UpdateStats
End Sub

Private Sub cmdOpen_Click()
    Dim f As Integer
    Dim content As String
    Dim lineText As String

    cdlFile.DialogTitle = "Open Text File"
    cdlFile.ShowOpen
    If cdlFile.FileName = "" Then Exit Sub

    On Error GoTo OpenErr
    f = FreeFile
    Open cdlFile.FileName For Input As #f
    content = ""
    Do While Not EOF(f)
        Line Input #f, lineText
        If content <> "" Then content = content & vbLf
        content = content & lineText
    Loop
    Close #f

    CurrentPath = cdlFile.FileName
    mIgnoreDirty = True
    txtBody.Text = content
    mIgnoreDirty = False
    IsDirty = False
    UpdateStats
    Exit Sub

OpenErr:
    MsgBox "Could not open file: " & Err.Description, vbExclamation, "WolfPad"
End Sub

Private Sub SaveToPath(ByVal path As String)
    Dim f As Integer
    On Error GoTo SaveErr
    f = FreeFile
    Open path For Output As #f
    Print #f, txtBody.Text
    Close #f
    CurrentPath = path
    IsDirty = False
    UpdateStats
    Exit Sub

SaveErr:
    MsgBox "Could not save file: " & Err.Description, vbExclamation, "WolfPad"
End Sub

Private Sub cmdSave_Click()
    If CurrentPath = "" Then
        cdlFile.DialogTitle = "Save Text File"
        cdlFile.ShowSave
        If cdlFile.FileName = "" Then Exit Sub
        SaveToPath cdlFile.FileName
    Else
        SaveToPath CurrentPath
    End If
End Sub

Private Sub cmdFind_Click()
    Dim needle As String
    Dim pos As Long
    needle = txtFind.Text
    If needle = "" Then Exit Sub
    pos = InStr(1, txtBody.Text, needle, 1)
    If pos > 0 Then
        sbStatus.Panels(3).Text = "Found '" & needle & "' at char " & CStr(pos)
    Else
        sbStatus.Panels(3).Text = "Not found: " & needle
    End If
End Sub

Private Sub cmdUpper_Click()
    txtBody.Text = UCase$(txtBody.Text)
    IsDirty = True
    UpdateStats
End Sub

Private Sub Form_QueryUnload(Cancel As Integer, UnloadMode As Integer)
    Dim ans As Integer
    If IsDirty Then
        ans = MsgBox("You have unsaved changes. Save before closing?", vbYesNoCancel + vbQuestion, "WolfPad")
        If ans = vbCancel Then
            Cancel = 1
        ElseIf ans = vbYes Then
            cmdSave_Click
            If IsDirty Then Cancel = 1
        End If
    End If
End Sub
