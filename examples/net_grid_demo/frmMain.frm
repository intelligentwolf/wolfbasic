VERSION 5.00
Begin VB.Form frmMain
   Caption         =   "Wolf Basic Grid, Views & Network Demo"
   ClientHeight    =   6600
   ClientWidth     =   9600
   Begin MSComctlLib.TabStrip tsViews
      Height          =   495
      Left            =   240
      Top             =   180
      Width           =   9120
   End
   Begin MSFlexGridLib.MSFlexGrid fgData
      Height          =   1800
      Left            =   240
      Top             =   840
      Width           =   4440
      Rows            =   4
      Cols            =   3
      FixedRows       =   1
   End
   Begin MSDataGridLib.DataGrid dgEdit
      Height          =   1800
      Left            =   4920
      Top             =   840
      Width           =   4440
      Rows            =   4
      Cols            =   3
      AllowUpdate     =   -1  'True
   End
   Begin MSComctlLib.ListView lvItems
      Height          =   1800
      Left            =   240
      Top             =   2820
      Width           =   4440
   End
   Begin MSComctlLib.TreeView tvNodes
      Height          =   1800
      Left            =   4920
      Top             =   2820
      Width           =   4440
   End
   Begin MSComctlLib.ProgressBar pbLoad
      Height          =   315
      Left            =   240
      Top             =   4800
      Width           =   2640
      Max             =   100
      Value           =   60
   End
   Begin MSComctlLib.Slider sldZoom
      Height          =   375
      Left            =   3120
      Top             =   4800
      Width           =   2400
      Max             =   100
      Value           =   60
   End
   Begin VB.CommandButton cmdBrowse
      Caption         =   "Browse File..."
      Height          =   375
      Left            =   5760
      Top             =   4800
      Width           =   1560
   End
   Begin MSComctlLib.StatusBar sbBar
      Height          =   360
      Left            =   240
      Top             =   5880
      Width           =   9120
   End
   Begin InetCtlsObjects.Inet Inet1
      Left            =   7680
      Top             =   4800
   End
   Begin MSWinsockLib.Winsock Winsock1
      Left            =   8280
      Top             =   4800
   End
   Begin MSComDlg.CommonDialog cdlFile
      Left            =   8880
      Top             =   4800
      Filter          =   "Text Files (*.txt)|*.txt|All Files (*.*)|*.*"
   End
End
Attribute VB_Name = "frmMain"
Option Explicit

Private Sub Form_Load()
    Dim col As Object
    Dim itm As Object
    Dim root As Object
    Dim child As Object

    fgData.TextMatrix(0, 0) = "Region"
    fgData.TextMatrix(0, 1) = "Nodes"
    fgData.TextMatrix(0, 2) = "Status"
    fgData.TextMatrix(1, 0) = "London"
    fgData.TextMatrix(1, 1) = "12"
    fgData.TextMatrix(1, 2) = "Online"

    dgEdit.TextMatrix(0, 0) = "Host"
    dgEdit.TextMatrix(0, 1) = "Port"
    dgEdit.TextMatrix(0, 2) = "Role"
    dgEdit.TextMatrix(1, 0) = "localhost"
    dgEdit.TextMatrix(1, 1) = "8080"
    dgEdit.TextMatrix(1, 2) = "Relay"

    lvItems.ColumnHeaders.Clear
    lvItems.ColumnHeaders.Add , "c1", "Service", 160
    lvItems.ColumnHeaders.Add , "c2", "State", 120
    Set itm = lvItems.ListItems.Add(, "k1", "HTTP Transfer")
    itm.SubItems(1) = "Ready"
    Set itm = lvItems.ListItems.Add(, "k2", "TCP Socket")
    itm.SubItems(1) = "Idle"

    Set root = tvNodes.Nodes.Add(, , "root", "Wolf Grid")
    Set child = tvNodes.Nodes.Add("root", 4, "west", "Region West")
    tvNodes.Nodes.Add "west", 4, "node1", "Node 01"

    sbBar.Panels.Clear
    sbBar.Panels.Add , "p1", "Ready"
    sbBar.Panels.Add , "p2", "60%"
End Sub

Private Sub sldZoom_Scroll()
    pbLoad.Value = sldZoom.Value
    sbBar.Panels(2).Text = CStr(sldZoom.Value) & "%"
End Sub

Private Sub sldZoom_Change()
    pbLoad.Value = sldZoom.Value
    sbBar.Panels(2).Text = CStr(sldZoom.Value) & "%"
End Sub

Private Sub lvItems_ItemClick(ByVal Item As Object)
    sbBar.Panels(1).Text = "Selected: " & Item.Text
End Sub

Private Sub tvNodes_NodeClick(ByVal Node As Object)
    sbBar.Panels(1).Text = "Node: " & Node.FullPath
End Sub

Private Sub cmdBrowse_Click()
    cdlFile.ShowOpen
    If cdlFile.FileName <> "" Then
        sbBar.Panels(1).Text = cdlFile.FileName
    End If
End Sub
