Attribute VB_Name = "modConvert"
Option Explicit

Public Function ConvertValue(ByVal category As String, ByVal fromUnit As String, ByVal toUnit As String, ByVal amount As Double) As Double
    Dim baseVal As Double

    Select Case category
        Case "Length"
            baseVal = ToMeters(fromUnit, amount)
            ConvertValue = FromMeters(toUnit, baseVal)
        Case "Temperature"
            baseVal = ToCelsius(fromUnit, amount)
            ConvertValue = FromCelsius(toUnit, baseVal)
        Case "Weight"
            baseVal = ToKilograms(fromUnit, amount)
            ConvertValue = FromKilograms(toUnit, baseVal)
        Case "Data Storage"
            baseVal = ToBytes(fromUnit, amount)
            ConvertValue = FromBytes(toUnit, baseVal)
        Case Else
            ConvertValue = amount
    End Select
End Function

Private Function ToMeters(ByVal unitName As String, ByVal v As Double) As Double
    Select Case unitName
        Case "Meters": ToMeters = v
        Case "Kilometers": ToMeters = v * 1000#
        Case "Miles": ToMeters = v * 1609.344
        Case "Feet": ToMeters = v * 0.3048
        Case "Inches": ToMeters = v * 0.0254
        Case Else: ToMeters = v
    End Select
End Function

Private Function FromMeters(ByVal unitName As String, ByVal m As Double) As Double
    Select Case unitName
        Case "Meters": FromMeters = m
        Case "Kilometers": FromMeters = m / 1000#
        Case "Miles": FromMeters = m / 1609.344
        Case "Feet": FromMeters = m / 0.3048
        Case "Inches": FromMeters = m / 0.0254
        Case Else: FromMeters = m
    End Select
End Function

Private Function ToCelsius(ByVal unitName As String, ByVal v As Double) As Double
    Select Case unitName
        Case "Celsius": ToCelsius = v
        Case "Fahrenheit": ToCelsius = (v - 32#) * 5# / 9#
        Case "Kelvin": ToCelsius = v - 273.15
        Case Else: ToCelsius = v
    End Select
End Function

Private Function FromCelsius(ByVal unitName As String, ByVal c As Double) As Double
    Select Case unitName
        Case "Celsius": FromCelsius = c
        Case "Fahrenheit": FromCelsius = (c * 9# / 5#) + 32#
        Case "Kelvin": FromCelsius = c + 273.15
        Case Else: FromCelsius = c
    End Select
End Function

Private Function ToKilograms(ByVal unitName As String, ByVal v As Double) As Double
    Select Case unitName
        Case "Kilograms": ToKilograms = v
        Case "Grams": ToKilograms = v / 1000#
        Case "Pounds": ToKilograms = v * 0.45359237
        Case "Ounces": ToKilograms = v * 0.028349523125
        Case Else: ToKilograms = v
    End Select
End Function

Private Function FromKilograms(ByVal unitName As String, ByVal kg As Double) As Double
    Select Case unitName
        Case "Kilograms": FromKilograms = kg
        Case "Grams": FromKilograms = kg * 1000#
        Case "Pounds": FromKilograms = kg / 0.45359237
        Case "Ounces": FromKilograms = kg / 0.028349523125
        Case Else: FromKilograms = kg
    End Select
End Function

Private Function ToBytes(ByVal unitName As String, ByVal v As Double) As Double
    Select Case unitName
        Case "Bytes": ToBytes = v
        Case "Kilobytes": ToBytes = v * 1024#
        Case "Megabytes": ToBytes = v * 1048576#
        Case "Gigabytes": ToBytes = v * 1073741824#
        Case Else: ToBytes = v
    End Select
End Function

Private Function FromBytes(ByVal unitName As String, ByVal b As Double) As Double
    Select Case unitName
        Case "Bytes": FromBytes = b
        Case "Kilobytes": FromBytes = b / 1024#
        Case "Megabytes": FromBytes = b / 1048576#
        Case "Gigabytes": FromBytes = b / 1073741824#
        Case Else: FromBytes = b
    End Select
End Function
