Attribute VB_Name = "modMain"
Option Explicit

Private Sub AnalyzeBuiltInSample(ByVal stats As clsLogStats)
    stats.ProcessLine "2026-12-16T09:00:01Z INFO  Booting Wolf Basic service"
    stats.ProcessLine "2026-12-16T09:00:02Z WARN  Cache directory missing, creating"
    stats.ProcessLine "2026-12-16T09:00:05Z ERROR Database timeout on node-2"
    stats.ProcessLine "2026-12-16T09:00:08Z INFO  Recovered connection to replica"
    stats.ProcessLine "2026-12-16T09:00:12Z ERROR Disk quota exceeded on /var/log"
End Sub

Public Sub Main()
    Dim stats As New clsLogStats
    Dim pathArg As String
    Dim lineText As String
    Dim f As Integer
    Dim item As Variant
    Dim idx As Long

    If Console.ArgCount >= 1 Then
        pathArg = Console.Arg(1)
        On Error GoTo OpenFailed
        f = FreeFile
        Open pathArg For Input As #f
        Do While Not EOF(f)
            Line Input #f, lineText
            stats.ProcessLine lineText
        Loop
        Close #f
        On Error GoTo 0
        Console.WriteLine "Log Report for: " & pathArg
    Else
        AnalyzeBuiltInSample stats
        Console.WriteLine "Log Report (built-in sample; pass a log file path as arg 1)"
    End If

    Console.WriteLine "------------------------------------------------------------"
    Console.WriteLine stats.SummaryLine()
    If stats.ErrorLines.Count > 0 Then
        Console.WriteLine ""
        Console.WriteLine "Error Entries (" & CStr(stats.ErrorLines.Count) & "):"
        idx = 1
        For Each item In stats.ErrorLines
            Console.WriteLine "  [" & CStr(idx) & "] " & CStr(item)
            idx = idx + 1
        Next item
    End If
    Console.ExitCode = 0
    Exit Sub

OpenFailed:
    Console.WriteError "Error opening log file '" & pathArg & "': " & Err.Description
    Console.ExitCode = 1
End Sub
