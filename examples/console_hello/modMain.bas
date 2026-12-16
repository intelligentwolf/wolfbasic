Attribute VB_Name = "modMain"
Option Explicit

Public Sub Main()
    Dim name As String
    Dim i As Long

    Console.WriteLine "========================================="
    Console.WriteLine "  " & App.Title & " (" & App.EXEName & ")"
    Console.WriteLine "  Windowless Console Runtime Demo"
    Console.WriteLine "========================================="

    If Console.ArgCount > 0 Then
        Console.WriteLine "Raw Command$: " & Command$
        For i = 1 To Console.ArgCount
            Console.WriteLine "Hello, " & Console.Arg(i) & "! (arg #" & CStr(i) & ")"
        Next i
    Else
        Console.Write "Enter your name (or press Enter): "
        name = Trim$(Console.ReadLine())
        If name = "" Then
            name = "Wolf Basic Developer"
        End If
        Console.WriteLine "Welcome, " & name & "!"
    End If

    Console.WriteLine "Working dir: " & CurDir$
    Console.ExitCode = 0
End Sub
