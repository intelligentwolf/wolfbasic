VERSION 5.00
Begin VB.Form frmConverter
   Caption         =   "Wolf Basic Unit Converter"
   ClientHeight    =   5400
   ClientWidth     =   6960
   Begin VB.Label lblCat
      Caption         =   "Category:"
      Height          =   285
      Left            =   240
      Top             =   240
      Width           =   1200
   End
   Begin VB.ComboBox cmbCategory
      Height          =   345
      Left            =   1560
      Top             =   180
      Width           =   2400
   End
   Begin VB.Label lblVal
      Caption         =   "Input Value:"
      Height          =   285
      Left            =   240
      Top             =   780
      Width           =   1200
   End
   Begin VB.TextBox txtInput
      Height          =   360
      Left            =   1560
      Text            =   "100"
      Top             =   720
      Width           =   2400
   End
   Begin VB.CommandButton cmdConvert
      Caption         =   "Convert"
      Default         =   -1  'True
      Height          =   375
      Left            =   4200
      Top             =   720
      Width           =   1200
   End
   Begin VB.CommandButton cmdSwap
      Caption         =   "Swap"
      Height          =   375
      Left            =   5520
      Top             =   720
      Width           =   1080
   End
   Begin VB.Label lblFrom
      Caption         =   "From Unit:"
      Height          =   285
      Left            =   240
      Top             =   1320
      Width           =   1200
   End
   Begin VB.ComboBox cmbFrom
      Height          =   345
      Left            =   1560
      Top             =   1260
      Width           =   2400
   End
   Begin VB.Label lblTo
      Caption         =   "To Unit:"
      Height          =   285
      Left            =   240
      Top             =   1860
      Width           =   1200
   End
   Begin VB.ComboBox cmbTo
      Height          =   345
      Left            =   1560
      Top             =   1800
      Width           =   2400
   End
   Begin VB.Label lblResult
      Caption         =   "Result will appear here"
      Height          =   480
      Left            =   240
      Top             =   2400
      Width           =   6360
   End
   Begin VB.Label lblHistory
      Caption         =   "Recent Conversions:"
      Height          =   285
      Left            =   240
      Top             =   3000
      Width           =   2400
   End
   Begin VB.CommandButton cmdClearHist
      Caption         =   "Clear History"
      Height          =   315
      Left            =   5280
      Top             =   2940
      Width           =   1320
   End
   Begin VB.ListBox lstHistory
      Height          =   1800
      Left            =   240
      Top             =   3360
      Width           =   6360
   End
End
Attribute VB_Name = "frmConverter"
Option Explicit

Private Sub Form_Load()
    cmbCategory.Clear
    cmbCategory.AddItem "Length"
    cmbCategory.AddItem "Temperature"
    cmbCategory.AddItem "Weight"
    cmbCategory.AddItem "Data Storage"
    cmbCategory.Text = "Length"
    PopulateUnitsForCategory "Length"
    RunConversion False
End Sub

Public Sub PopulateUnitsForCategory(ByVal cat As String)
    cmbFrom.Clear
    cmbTo.Clear
    Select Case cat
        Case "Length"
            cmbFrom.AddItem "Meters"
            cmbFrom.AddItem "Kilometers"
            cmbFrom.AddItem "Miles"
            cmbFrom.AddItem "Feet"
            cmbFrom.AddItem "Inches"
            cmbTo.AddItem "Meters"
            cmbTo.AddItem "Kilometers"
            cmbTo.AddItem "Miles"
            cmbTo.AddItem "Feet"
            cmbTo.AddItem "Inches"
            cmbFrom.Text = "Kilometers"
            cmbTo.Text = "Miles"
        Case "Temperature"
            cmbFrom.AddItem "Celsius"
            cmbFrom.AddItem "Fahrenheit"
            cmbFrom.AddItem "Kelvin"
            cmbTo.AddItem "Celsius"
            cmbTo.AddItem "Fahrenheit"
            cmbTo.AddItem "Kelvin"
            cmbFrom.Text = "Celsius"
            cmbTo.Text = "Fahrenheit"
        Case "Weight"
            cmbFrom.AddItem "Kilograms"
            cmbFrom.AddItem "Grams"
            cmbFrom.AddItem "Pounds"
            cmbFrom.AddItem "Ounces"
            cmbTo.AddItem "Kilograms"
            cmbTo.AddItem "Grams"
            cmbTo.AddItem "Pounds"
            cmbTo.AddItem "Ounces"
            cmbFrom.Text = "Kilograms"
            cmbTo.Text = "Pounds"
        Case "Data Storage"
            cmbFrom.AddItem "Bytes"
            cmbFrom.AddItem "Kilobytes"
            cmbFrom.AddItem "Megabytes"
            cmbFrom.AddItem "Gigabytes"
            cmbTo.AddItem "Bytes"
            cmbTo.AddItem "Kilobytes"
            cmbTo.AddItem "Megabytes"
            cmbTo.AddItem "Gigabytes"
            cmbFrom.Text = "Gigabytes"
            cmbTo.Text = "Megabytes"
    End Select
End Sub

Public Sub RunConversion(ByVal recordHistory As Boolean)
    Dim amount As Double
    Dim converted As Double
    Dim lineText As String

    If Not IsNumeric(txtInput.Text) Then
        lblResult.Caption = "Please enter a numeric value."
        Exit Sub
    End If

    amount = CDbl(txtInput.Text)
    converted = modConvert.ConvertValue(cmbCategory.Text, cmbFrom.Text, cmbTo.Text, amount)
    lineText = CStr(amount) & " " & cmbFrom.Text & " = " & Format(converted, "0.####") & " " & cmbTo.Text
    lblResult.Caption = lineText
    If recordHistory Then
        lstHistory.AddItem lineText, 0
    End If
End Sub

Private Sub cmbCategory_Click()
    PopulateUnitsForCategory cmbCategory.Text
    RunConversion False
End Sub

Private Sub cmbFrom_Click()
    RunConversion False
End Sub

Private Sub cmbTo_Click()
    RunConversion False
End Sub

Private Sub cmdConvert_Click()
    RunConversion True
End Sub

Private Sub cmdSwap_Click()
    Dim tmp As String
    tmp = cmbFrom.Text
    cmbFrom.Text = cmbTo.Text
    cmbTo.Text = tmp
    RunConversion True
End Sub

Private Sub cmdClearHist_Click()
    lstHistory.Clear
End Sub
