Attribute VB_Name = "modMath"
Option Explicit

Public Function ApplyCalcOp(ByVal lhs As Double, ByVal rhs As Double, ByVal op As String) As Double
    Select Case op
        Case "+"
            ApplyCalcOp = lhs + rhs
        Case "-"
            ApplyCalcOp = lhs - rhs
        Case "*"
            ApplyCalcOp = lhs * rhs
        Case "/"
            If rhs = 0 Then
                Err.Raise 11, "modMath.ApplyCalcOp", "Division by zero"
            End If
            ApplyCalcOp = lhs / rhs
        Case Else
            ApplyCalcOp = rhs
    End Select
End Function
