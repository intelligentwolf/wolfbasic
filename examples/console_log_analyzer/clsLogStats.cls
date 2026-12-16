VERSION 1.0 CLASS
Attribute VB_Name = "clsLogStats"
Option Explicit

Public TotalLines As Long
Public InfoCount As Long
Public WarnCount As Long
Public ErrorCount As Long
Public ErrorLines As Collection

Private Sub Class_Initialize()
    Set ErrorLines = New Collection
End Sub

Public Sub ProcessLine(ByVal lineText As String)
    Dim trimmed As String
    trimmed = Trim$(lineText)
    If trimmed = "" Then Exit Sub

    TotalLines = TotalLines + 1
    If InStr(1, trimmed, "ERROR", 1) > 0 Then
        ErrorCount = ErrorCount + 1
        ErrorLines.Add trimmed
    ElseIf InStr(1, trimmed, "WARN", 1) > 0 Then
        WarnCount = WarnCount + 1
    ElseIf InStr(1, trimmed, "INFO", 1) > 0 Then
        InfoCount = InfoCount + 1
    End If
End Sub

Public Function SummaryLine() As String
    SummaryLine = "Lines=" & CStr(TotalLines) _
        & " | INFO=" & CStr(InfoCount) _
        & " | WARN=" & CStr(WarnCount) _
        & " | ERROR=" & CStr(ErrorCount)
End Function
