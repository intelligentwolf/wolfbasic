Attribute VB_Name = "modMain"
Option Explicit

Private Function GetOption(ByVal keyName As String, ByVal defaultVal As String) As String
    Dim i As Long
    Dim a As String
    Dim prefix As String
    prefix = LCase$(keyName) & "="
    For i = 1 To Console.ArgCount
        a = Console.Arg(i)
        If LCase$(Left$(a, Len(prefix))) = prefix Then
            GetOption = Mid$(a, Len(prefix) + 1)
            Exit Function
        End If
        If LCase$(a) = LCase$(keyName) And i < Console.ArgCount Then
            GetOption = Console.Arg(i + 1)
            Exit Function
        End If
    Next i
    GetOption = defaultVal
End Function

Public Sub Main()
    Dim svcName As String
    Dim envSvc As String
    Dim envUser As String
    Dim intervalMs As Long
    Dim maxTicks As Long

    ' Pick up system environment variables + command-line overrides
    envSvc = Environ$("SERVICE_NAME")
    envUser = Console.Env("USER")
    If envUser = "" Then envUser = Console.Env("USERNAME")
    If envUser = "" Then envUser = "system"

    svcName = GetOption("--service", IIf(envSvc <> "", envSvc, "WolfMon"))
    intervalMs = CLng(Val(GetOption("--interval", "500")))
    maxTicks = CLng(Val(GetOption("--ticks", "3")))
    If intervalMs < 5 Then intervalMs = 5
    If maxTicks < 1 Then maxTicks = 1

    Console.WriteLine "Starting " & App.Title & " (" & svcName & ", user=" & envUser & ")"
    Console.WriteLine "Config: interval=" & CStr(intervalMs) & "ms, ticks=" & CStr(maxTicks)

    ' Load hidden frmConsole (Visible = False — never opens a GUI window)
    Load frmConsole
    frmConsole.ServiceLabel = svcName
    frmConsole.MaxTicks = maxTicks
    frmConsole.tmrHeartbeat.Interval = intervalMs
    frmConsole.tmrHeartbeat.Enabled = True
End Sub
