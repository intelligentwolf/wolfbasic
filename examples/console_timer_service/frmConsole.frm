VERSION 5.00
Begin VB.Form frmConsole
   Caption         =   "Heartbeat Console Components (Hidden)"
   ClientHeight    =   3600
   ClientWidth     =   6000
   Visible         =   0   'False
   Begin VB.Timer tmrHeartbeat
      Enabled         =   0   'False
      Interval        =   500
      Left            =   480
      Top             =   480
   End
   Begin VB.Data datMetrics
      Caption         =   "Metrics DB"
      Connect         =   "SQLite;"
      DatabaseName    =   ":memory:"
      Height          =   420
      Left            =   1680
      Top             =   480
      Width           =   2640
   End
End
Attribute VB_Name = "frmConsole"
Option Explicit

Public ServiceLabel As String
Public MaxTicks As Long
Public TickCount As Long

Private Sub Form_Load()
    TickCount = 0
    MaxTicks = 3
    ServiceLabel = "WolfService"
    datMetrics.DatabaseName = ":memory:"
    datMetrics.ExecuteSql "CREATE TABLE IF NOT EXISTS heartbeats (id INTEGER PRIMARY KEY AUTOINCREMENT, service TEXT, seq INTEGER, recorded_at TEXT)"
    datMetrics.RecordSource = "heartbeats"
    datMetrics.Refresh
End Sub

Private Sub tmrHeartbeat_Timer()
    Dim ts As String
    Dim sql As String
    Dim safeSvc As String

    TickCount = TickCount + 1
    ts = Format$(Now, "yyyy-mm-dd hh:nn:ss")
    safeSvc = Replace(ServiceLabel, "'", "''")
    sql = "INSERT INTO heartbeats (service, seq, recorded_at) VALUES ('" & safeSvc & "', " & CStr(TickCount) & ", '" & ts & "')"
    datMetrics.ExecuteSql sql
    datMetrics.Refresh

    Console.WriteLine "[" & ts & "] Heartbeat #" & CStr(TickCount) & " for " & ServiceLabel _
        & " (SQLite rows=" & CStr(datMetrics.Recordset.RecordCount) & ")"

    If TickCount >= MaxTicks Then
        Console.WriteLine "Completed " & CStr(MaxTicks) & " ticks. SQLite heartbeat count=" _
            & CStr(datMetrics.Recordset.RecordCount)
        tmrHeartbeat.Enabled = False
        Console.ExitCode = 0
    End If
End Sub
