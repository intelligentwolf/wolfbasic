Attribute VB_Name = "modMain"
Option Explicit

Private Sub PrintHelp()
    Console.WriteLine "Wolf Basic Task CLI Commands:"
    Console.WriteLine "  add <title>   Add a new task"
    Console.WriteLine "  list          Show all tasks"
    Console.WriteLine "  done <num>    Mark task #<num> complete"
    Console.WriteLine "  clear         Remove all tasks"
    Console.WriteLine "  help          Show this help"
    Console.WriteLine "  quit          Exit interactive mode"
End Sub

Private Sub PrintTasks(ByVal store As clsTaskStore)
    Dim i As Long
    If store.Count() = 0 Then
        Console.WriteLine "(No tasks yet — use 'add <title>')"
        Exit Sub
    End If
    For i = 1 To store.Count()
        Console.WriteLine CStr(i) & ". " & store.TaskLine(i)
    Next i
End Sub

Private Function ExecuteCommand(ByVal store As clsTaskStore, ByVal cmd As String, ByVal rest As String) As Boolean
    Dim low As String
    Dim n As Long
    low = LCase$(Trim$(cmd))
    ExecuteCommand = True

    Select Case low
        Case "add"
            If Trim$(rest) = "" Then
                Console.WriteError "Usage: add <task description>"
                Console.ExitCode = 1
            Else
                store.AddTask rest
                Console.WriteLine "Added: " & Trim$(rest)
            End If
        Case "list", "ls"
            PrintTasks store
        Case "done"
            n = CLng(Val(rest))
            If store.CompleteTask(n) Then
                Console.WriteLine "Completed task #" & CStr(n)
            Else
                Console.WriteError "Task #" & CStr(n) & " not found."
                Console.ExitCode = 1
            End If
        Case "clear"
            store.ClearAll
            Console.WriteLine "Cleared all tasks."
        Case "help", "?"
            PrintHelp
        Case "quit", "exit"
            ExecuteCommand = False
        Case Else
            Console.WriteError "Unknown command '" & cmd & "'. Try 'help'."
            Console.ExitCode = 1
    End Select
End Function

Public Sub Main()
    Dim store As New clsTaskStore
    Dim argIdx As Long
    Dim cmd As String
    Dim rest As String
    Dim lineIn As String
    Dim sp As Long

    argIdx = 1
    If Console.ArgCount >= 2 And LCase$(Console.Arg(1)) = "--store" Then
        store.FilePath = Console.Arg(2)
        argIdx = 3
    End If

    store.LoadFromFile

    If argIdx <= Console.ArgCount Then
        cmd = Console.Arg(argIdx)
        rest = ""
        Dim j As Long
        For j = argIdx + 1 To Console.ArgCount
            If rest <> "" Then rest = rest & " "
            rest = rest & Console.Arg(j)
        Next j
        ExecuteCommand store, cmd, rest
        Exit Sub
    End If

    Console.WriteLine "=== Wolf Basic Task Manager (Interactive) ==="
    PrintHelp
    Do
        Console.Write "task> "
        lineIn = Trim$(Console.ReadLine())
        If lineIn = "" Then
            ' Ignore empty lines unless stdin closed
        Else
            sp = InStr(lineIn, " ")
            If sp > 0 Then
                cmd = Left$(lineIn, sp - 1)
                rest = Trim$(Mid$(lineIn, sp + 1))
            Else
                cmd = lineIn
                rest = ""
            End If
            If Not ExecuteCommand(store, cmd, rest) Then Exit Do
        End If
    Loop
    Console.WriteLine "Goodbye!"
End Sub
