VERSION 1.0 CLASS
BEGIN
  MultiUse = -1  'True
END
Attribute VB_Name = "clsCounter"
Option Explicit

Public Event Changed(ByVal NewValue As Long, ByRef Cancel As Boolean)

Private mValue As Long

Private Sub Class_Initialize()
    mValue = 0
End Sub

Private Sub Class_Terminate()
    Debug.Print "clsCounter terminated"
End Sub

Public Property Get Value() As Long
    Value = mValue
End Property

Public Function Increment(ByVal Delta As Long) As Boolean
    Dim candidate As Long
    Dim bCancel As Boolean
    candidate = mValue + Delta
    bCancel = False
    RaiseEvent Changed(candidate, bCancel)
    If Not bCancel Then
        mValue = candidate
        Increment = True
    Else
        Increment = False
    End If
End Function
