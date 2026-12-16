VERSION 1.0 CLASS
Attribute VB_Name = "clsTaskStore"
Option Explicit

Public FilePath As String
Private mTasks As Collection

Private Sub Class_Initialize()
    FilePath = "wolf_tasks.txt"
    Set mTasks = New Collection
End Sub

Public Sub LoadFromFile()
    Dim f As Integer
    Dim lineText As String
    Set mTasks = New Collection

    On Error GoTo NoFile
    f = FreeFile
    Open FilePath For Input As #f
    Do While Not EOF(f)
        Line Input #f, lineText
        lineText = Trim$(lineText)
        If lineText <> "" Then
            mTasks.Add lineText
        End If
    Loop
    Close #f
    Exit Sub
NoFile:
    Err.Clear
End Sub

Public Sub SaveToFile()
    Dim f As Integer
    Dim item As Variant
    f = FreeFile
    Open FilePath For Output As #f
    For Each item In mTasks
        Print #f, CStr(item)
    Next item
    Close #f
End Sub

Public Sub AddTask(ByVal title As String)
    mTasks.Add "[ ] " & Trim$(title)
    SaveToFile
End Sub

Public Function CompleteTask(ByVal oneBasedIdx As Long) As Boolean
    Dim updated As New Collection
    Dim i As Long
    Dim cur As String

    If oneBasedIdx < 1 Or oneBasedIdx > mTasks.Count Then
        CompleteTask = False
        Exit Function
    End If

    For i = 1 To mTasks.Count
        cur = CStr(mTasks.Item(i))
        If i = oneBasedIdx Then
            If Left$(cur, 4) = "[ ] " Then
                cur = "[x] " & Mid$(cur, 5)
            End If
        End If
        updated.Add cur
    Next i
    Set mTasks = updated
    SaveToFile
    CompleteTask = True
End Function

Public Sub ClearAll()
    Set mTasks = New Collection
    SaveToFile
End Sub

Public Function Count() As Long
    Count = mTasks.Count
End Function

Public Function TaskLine(ByVal oneBasedIdx As Long) As String
    TaskLine = CStr(mTasks.Item(oneBasedIdx))
End Function
