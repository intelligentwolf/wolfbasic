VERSION 5.00
Begin VB.Form frmBrowser
   Caption         =   "Wolf Basic Internet Browser"
   ClientHeight    =   6600
   ClientLeft      =   120
   ClientTop       =   450
   ClientWidth     =   9900
   ScaleHeight     =   6600
   ScaleWidth      =   9900
   Begin VB.CommandButton cmdHome
      Caption         =   "wolfbasic.com"
      Height          =   405
      Left            =   120
      Top             =   120
      Width           =   1575
   End
   Begin VB.CommandButton cmdAboutPage
      Caption         =   "Start Page"
      Height          =   405
      Left            =   1800
      Top             =   120
      Width           =   1335
   End
   Begin VB.CommandButton cmdDomDemo
      Caption         =   "DOM Sandbox"
      Height          =   405
      Left            =   3240
      Top             =   120
      Width           =   1575
   End
   Begin VB.CheckBox chkBlockUntrusted
      Caption         =   "Block *.blocked.test (BeforeNavigate2)"
      Height          =   375
      Left            =   4980
      Top             =   135
      Value           =   1
      Width           =   3375
   End
   Begin MSComctlLib.ProgressBar pbLoad
      Height          =   225
      Left            =   8460
      Top             =   210
      Width           =   1320
      Min             =   0
      Max             =   100
      Value           =   0
   End
   Begin SHDocVwCtl.WebBrowser wbMain
      Height          =   5415
      Left            =   120
      Top             =   645
      Width           =   9660
      URL             =   "about:wolfbasic"
      HomeURL         =   "https://wolfbasic.com/"
      AddressBar      =   -1  'True
      ToolBar         =   -1  'True
      StatusBar       =   -1  'True
   End
   Begin VB.Label lblDomInfo
      Caption         =   "DOM Inspector: Ready"
      Height          =   315
      Left            =   150
      Top             =   6180
      Width           =   9600
   End
End
Attribute VB_Name = "frmBrowser"
Option Explicit

Private Sub cmdHome_Click()
    wbMain.Navigate "https://wolfbasic.com/"
End Sub

Private Sub cmdAboutPage_Click()
    wbMain.Navigate "about:wolfbasic"
End Sub

Private Sub cmdDomDemo_Click()
    wbMain.Document.Open
    wbMain.Document.Write "<html><head><title>Wolf Basic DOM Sandbox</title></head><body>"
    wbMain.Document.Write "<h1 id=""hdrMain"">Live VB6 HTML DOM</h1>"
    wbMain.Document.Write "<p id=""lead"">Rendered natively in pure Rust with zero external WebView runtime dependencies.</p>"
    wbMain.Document.Write "<ul>"
    wbMain.Document.Write "<li><a id=""lnkSite"" href=""https://wolfbasic.com/"">Visit Wolf Basic</a></li>"
    wbMain.Document.Write "<li><a id=""lnkBlocked"" href=""https://ads.blocked.test/popup"">Test Blocked Link (BeforeNavigate2)</a></li>"
    wbMain.Document.Write "</ul>"
    wbMain.Document.Write "</body></html>"
    wbMain.Document.Close
End Sub

Private Sub wbMain_BeforeNavigate2(ByVal pDisp As Object, URL As Variant, Flags As Variant, TargetFrameName As Variant, PostData As Variant, Headers As Variant, Cancel As Boolean)
    If chkBlockUntrusted.Value = vbChecked Then
        If InStr(1, CStr(URL), "blocked.test", vbTextCompare) > 0 Then
            Cancel = True
            lblDomInfo.Caption = "Blocked by BeforeNavigate2: " & CStr(URL)
        End If
    End If
End Sub

Private Sub wbMain_ProgressChange(ByVal Progress As Long, ByVal ProgressMax As Long)
    If ProgressMax > 0 Then
        Dim pct As Long
        pct = (Progress * 100) \ ProgressMax
        If pct < 0 Then pct = 0
        If pct > 100 Then pct = 100
        pbLoad.Value = pct
    Else
        pbLoad.Value = 0
    End If
End Sub

Private Sub wbMain_TitleChange(ByVal Text As String)
    If Len(Text) > 0 Then
        Me.Caption = Text & " — Wolf Basic Browser"
    End If
End Sub

Private Sub wbMain_DocumentComplete(ByVal pDisp As Object, URL As Variant)
    pbLoad.Value = 100
    lblDomInfo.Caption = "Loaded: " & wbMain.Document.Title & _
        " | Links: " & CStr(wbMain.Document.Links.Length) & _
        " | Images: " & CStr(wbMain.Document.Images.Length) & _
        " | URL: " & CStr(URL)
End Sub
