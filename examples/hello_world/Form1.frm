VERSION 5.00
Begin VB.Form Form1
   Caption         =   "Hello Wolf Basic"
   ClientHeight    =   3300
   ClientLeft      =   120
   ClientTop       =   450
   ClientWidth     =   5400
   ScaleHeight     =   3300
   ScaleWidth      =   5400
   Begin VB.Label lblPrompt
      Caption         =   "Enter your name:"
      Height          =   300
      Left            =   360
      Top             =   360
      Width           =   2400
   End
   Begin VB.TextBox txtName
      Height          =   375
      Left            =   360
      Top             =   720
      Width           =   3000
      Text            =   "Developer"
   End
   Begin VB.CommandButton cmdGreet
      Caption         =   "Greet Me"
      Default         =   -1  'True
      Height          =   450
      Left            =   3600
      Top             =   690
      Width           =   1440
   End
   Begin VB.Label lblResult
      BorderStyle     =   1
      Caption         =   "Waiting for greeting..."
      Height          =   420
      Left            =   360
      Top             =   1560
      Width           =   4680
   End
End
Attribute VB_Name = "Form1"
Option Explicit

Private Sub Form_Load()
    lblResult.Caption = "Ready — enter your name and click Greet Me."
End Sub

Private Sub cmdGreet_Click()
    Dim who As String
    who = Trim$(txtName.Text)
    If who = "" Then who = "Friend"
    lblResult.Caption = "Welcome to Wolf Basic, " & who & "!"
    Debug.Print lblResult.Caption
End Sub
