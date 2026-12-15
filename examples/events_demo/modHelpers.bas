Attribute VB_Name = "modHelpers"
Option Explicit

Public AppBanner As String

Public Function FormatCount(ByVal n As Long) As String
    FormatCount = AppBanner & ": Count = " & CStr(n)
End Function
