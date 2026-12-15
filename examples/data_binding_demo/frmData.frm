VERSION 5.00
Begin VB.Form frmData
   Caption         =   "Wolf Basic Data Control & Two-Way Binding Demo"
   ClientHeight    =   6600
   ClientWidth     =   9000
   Begin VB.Label lblTitle
      Caption         =   "Contacts (SQLite / MariaDB / REST / JSON / CSV Bound)"
      Height          =   285
      Left            =   240
      Top             =   180
      Width           =   6000
   End
   Begin MSDataGridLib.DataGrid dgContacts
      DataSource      =   "datContacts"
      Height          =   2160
      Left            =   240
      Top             =   540
      Width           =   8520
      AllowUpdate     =   -1  'True
   End
   Begin VB.Label lblName
      Caption         =   "Name:"
      Height          =   285
      Left            =   240
      Top             =   2940
      Width           =   1080
   End
   Begin VB.TextBox txtName
      DataField       =   "name"
      DataSource      =   "datContacts"
      Height          =   345
      Left            =   1440
      Top             =   2910
      Width           =   3360
   End
   Begin VB.Label lblEmail
      Caption         =   "Email:"
      Height          =   285
      Left            =   240
      Top             =   3420
      Width           =   1080
   End
   Begin VB.TextBox txtEmail
      DataField       =   "email"
      DataSource      =   "datContacts"
      Height          =   345
      Left            =   1440
      Top             =   3390
      Width           =   3360
   End
   Begin VB.CheckBox chkActive
      Caption         =   "Active Contact"
      DataField       =   "active"
      DataSource      =   "datContacts"
      Height          =   315
      Left            =   1440
      Top             =   3900
      Width           =   2400
   End
   Begin VB.Label lblStatus
      Caption         =   "Ready"
      Height          =   285
      Left            =   240
      Top             =   4440
      Width           =   8520
   End
   Begin VB.CommandButton cmdAdd
      Caption         =   "Add New"
      Height          =   405
      Left            =   5160
      Top             =   2910
      Width           =   1560
   End
   Begin VB.CommandButton cmdSave
      Caption         =   "Save Record"
      Height          =   405
      Left            =   6960
      Top             =   2910
      Width           =   1560
   End
   Begin VB.CommandButton cmdDelete
      Caption         =   "Delete Record"
      Height          =   405
      Left            =   5160
      Top             =   3450
      Width           =   1560
   End
   Begin VB.CommandButton cmdRefresh
      Caption         =   "Refresh"
      Height          =   405
      Left            =   6960
      Top             =   3450
      Width           =   1560
   End
   Begin VB.Data datContacts
      Caption         =   "Contacts"
      DatabaseName    =   ":memory:"
      Height          =   405
      Left            =   240
      Top             =   5880
      Width           =   8520
   End
End
Option Explicit

Private Sub Form_Load()
    datContacts.DatabaseName = ":memory:"
    datContacts.ExecuteSql "CREATE TABLE IF NOT EXISTS contacts (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT, email TEXT, active INTEGER)"
    datContacts.ExecuteSql "INSERT INTO contacts (name, email, active) VALUES ('Alice Wolf', 'alice@example.com', 1)"
    datContacts.ExecuteSql "INSERT INTO contacts (name, email, active) VALUES ('Bob Fox', 'bob@example.com', 0)"
    datContacts.RecordSource = "contacts"
    datContacts.Refresh
    lblStatus.Caption = "Loaded " & CStr(datContacts.Recordset.RecordCount) & " records."
End Sub

Private Sub datContacts_Reposition()
    If Not datContacts.Recordset.EOF And Not datContacts.Recordset.BOF Then
        lblStatus.Caption = "Record " & CStr(datContacts.Recordset.AbsolutePosition) & " of " & CStr(datContacts.Recordset.RecordCount)
    Else
        lblStatus.Caption = "No current record"
    End If
End Sub

Private Sub cmdAdd_Click()
    datContacts.Recordset.AddNew
    txtName.Text = "New Contact"
    txtEmail.Text = "new@example.com"
    chkActive.Value = 1
    datContacts.UpdateRecord
    lblStatus.Caption = "Added record. Count = " & CStr(datContacts.Recordset.RecordCount)
End Sub

Private Sub cmdSave_Click()
    datContacts.UpdateRecord
    lblStatus.Caption = "Saved record " & CStr(datContacts.Recordset.AbsolutePosition)
End Sub

Private Sub cmdDelete_Click()
    If datContacts.Recordset.RecordCount > 0 Then
        datContacts.Recordset.Delete
        lblStatus.Caption = "Deleted. Count = " & CStr(datContacts.Recordset.RecordCount)
    End If
End Sub

Private Sub cmdRefresh_Click()
    datContacts.Refresh
    lblStatus.Caption = "Refreshed " & CStr(datContacts.Recordset.RecordCount) & " records."
End Sub
