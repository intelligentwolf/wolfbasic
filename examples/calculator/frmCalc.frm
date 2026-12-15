VERSION 5.00
Begin VB.Form frmCalc
   Caption         =   "Wolf Basic Calculator"
   ClientHeight    =   4680
   ClientLeft      =   120
   ClientTop       =   450
   ClientWidth     =   3840
   ScaleHeight     =   4680
   ScaleWidth      =   3840
   Begin VB.TextBox txtDisplay
      Alignment       =   1
      Height          =   540
      Left            =   240
      Top             =   240
      Width           =   3360
      Text            =   "0"
   End
   Begin VB.CommandButton cmdDigit
      Caption         =   "7"
      Height          =   600
      Index           =   7
      Left            =   240
      Top             =   1080
      Width           =   720
   End
   Begin VB.CommandButton cmdDigit
      Caption         =   "8"
      Height          =   600
      Index           =   8
      Left            =   1080
      Top             =   1080
      Width           =   720
   End
   Begin VB.CommandButton cmdDigit
      Caption         =   "9"
      Height          =   600
      Index           =   9
      Left            =   1920
      Top             =   1080
      Width           =   720
   End
   Begin VB.CommandButton cmdOp
      Caption         =   "/"
      Height          =   600
      Index           =   3
      Left            =   2880
      Top             =   1080
      Width           =   720
   End
   Begin VB.CommandButton cmdDigit
      Caption         =   "4"
      Height          =   600
      Index           =   4
      Left            =   240
      Top             =   1800
      Width           =   720
   End
   Begin VB.CommandButton cmdDigit
      Caption         =   "5"
      Height          =   600
      Index           =   5
      Left            =   1080
      Top             =   1800
      Width           =   720
   End
   Begin VB.CommandButton cmdDigit
      Caption         =   "6"
      Height          =   600
      Index           =   6
      Left            =   1920
      Top             =   1800
      Width           =   720
   End
   Begin VB.CommandButton cmdOp
      Caption         =   "*"
      Height          =   600
      Index           =   2
      Left            =   2880
      Top             =   1800
      Width           =   720
   End
   Begin VB.CommandButton cmdDigit
      Caption         =   "1"
      Height          =   600
      Index           =   1
      Left            =   240
      Top             =   2520
      Width           =   720
   End
   Begin VB.CommandButton cmdDigit
      Caption         =   "2"
      Height          =   600
      Index           =   2
      Left            =   1080
      Top             =   2520
      Width           =   720
   End
   Begin VB.CommandButton cmdDigit
      Caption         =   "3"
      Height          =   600
      Index           =   3
      Left            =   1920
      Top             =   2520
      Width           =   720
   End
   Begin VB.CommandButton cmdOp
      Caption         =   "-"
      Height          =   600
      Index           =   1
      Left            =   2880
      Top             =   2520
      Width           =   720
   End
   Begin VB.CommandButton cmdClear
      Caption         =   "C"
      Height          =   600
      Left            =   240
      Top             =   3240
      Width           =   720
   End
   Begin VB.CommandButton cmdDigit
      Caption         =   "0"
      Height          =   600
      Index           =   0
      Left            =   1080
      Top             =   3240
      Width           =   720
   End
   Begin VB.CommandButton cmdEquals
      Caption         =   "="
      Height          =   600
      Left            =   1920
      Top             =   3240
      Width           =   720
   End
   Begin VB.CommandButton cmdOp
      Caption         =   "+"
      Height          =   600
      Index           =   0
      Left            =   2880
      Top             =   3240
      Width           =   720
   End
End
Attribute VB_Name = "frmCalc"
Option Explicit

Private mAccumulator As Double
Private mPendingOp As String
Private mResetOnDigit As Boolean

Private Sub Form_Load()
    mAccumulator = 0
    mPendingOp = ""
    mResetOnDigit = True
    txtDisplay.Text = "0"
End Sub

Private Sub cmdDigit_Click(Index As Integer)
    If mResetOnDigit Or txtDisplay.Text = "0" Or txtDisplay.Text = "Error" Then
        txtDisplay.Text = CStr(Index)
        mResetOnDigit = False
    Else
        txtDisplay.Text = txtDisplay.Text & CStr(Index)
    End If
End Sub

Private Sub cmdOp_Click(Index As Integer)
    mAccumulator = Val(txtDisplay.Text)
    Select Case Index
        Case 0: mPendingOp = "+"
        Case 1: mPendingOp = "-"
        Case 2: mPendingOp = "*"
        Case 3: mPendingOp = "/"
    End Select
    mResetOnDigit = True
End Sub

Private Sub cmdEquals_Click()
    On Error GoTo CalcErr
    If mPendingOp = "" Then Exit Sub
    Dim rhs As Double
    Dim result As Double
    rhs = Val(txtDisplay.Text)
    result = ApplyCalcOp(mAccumulator, rhs, mPendingOp)
    If result = Int(result) Then
        txtDisplay.Text = Format$(result, "0")
    Else
        txtDisplay.Text = CStr(result)
    End If
    mAccumulator = result
    mPendingOp = ""
    mResetOnDigit = True
    Exit Sub

CalcErr:
    txtDisplay.Text = "Error"
    mPendingOp = ""
    mResetOnDigit = True
End Sub

Private Sub cmdClear_Click()
    mAccumulator = 0
    mPendingOp = ""
    mResetOnDigit = True
    txtDisplay.Text = "0"
End Sub
