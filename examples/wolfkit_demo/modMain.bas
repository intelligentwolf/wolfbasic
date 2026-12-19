Attribute VB_Name = "modMain"
Option Explicit

Public Sub Main()
    Console.WriteLine "=== Wolf.* Enterprise Component Suite ==="

    ' 1. WolfJsonObject — hierarchical path builder & parser
    Dim json As New WolfJsonObject
    json.EmitCompact = True
    json.UpdateString "company.name", "IntelligentWolf Ltd"
    json.UpdateString "company.product", "Wolf Basic"
    json.UpdateBool "company.pureRust", True
    json.UpdateString "modules[0]", "WolfHttp"
    json.UpdateString "modules[1]", "WolfCrypt"
    json.UpdateString "modules[2]", "WolfJwt"
    Dim payloadText As String
    payloadText = json.Emit()
    Console.WriteLine "JSON: " & payloadText
    Console.WriteLine "Product: " & json.StringOf("company.product") & " (" & CStr(json.SizeOfArray("modules")) & " modules)"

    ' 2. WolfCrypt — AES-256-CBC + SHA-256 + HMAC-SHA256
    Dim crypt As New Wolf.Crypt
    crypt.CryptAlgorithm = "aes"
    crypt.CipherMode = "cbc"
    crypt.KeyLength = 256
    crypt.EncodingMode = "hex"
    crypt.SetEncodedKey "000102030405060708090A0B0C0D0E0F101112131415161718191A1B1C1D1E1F", "hex"
    crypt.SetEncodedIV "000102030405060708090A0B0C0D0E0F", "hex"

    Dim cipherHex As String
    cipherHex = crypt.EncryptStringENC(payloadText)
    Dim roundTrip As String
    roundTrip = crypt.DecryptStringENC(cipherHex)
    Console.WriteLine "AES-256 RoundTrip OK: " & CStr(roundTrip = payloadText)

    crypt.HashAlgorithm = "sha256"
    Console.WriteLine "SHA-256('abc'): " & crypt.HashStringENC("abc")

    ' 3. WolfJwt — HS256 JWT signing & verification via CreateObject
    Dim jwt As Object
    Set jwt = CreateObject("Wolf.Jwt")
    Dim hdr As New WolfJsonObject
    hdr.UpdateString "alg", "HS256"
    hdr.UpdateString "typ", "JWT"

    Dim claims As New WolfJsonObject
    claims.UpdateString "iss", "https://wolfbasic.com"
    claims.UpdateString "sub", "enterprise-migration"
    claims.UpdateInt "exp", jwt.GenNumericDate(3600)

    Dim token As String
    token = jwt.CreateJwt(hdr.Emit(), claims.Emit(), "wolf-signing-secret-2026")
    Console.WriteLine "JWT Verified: " & CStr(jwt.VerifyJwt(token, "wolf-signing-secret-2026"))

    ' 4. WolfCsv & WolfXml & WolfStringBuilder
    Dim csv As New WolfCsv
    csv.HasColumnNames = True
    csv.SetColumnName 0, "Component"
    csv.SetColumnName 1, "Status"
    csv.SetCell 0, 0, "WolfZip"
    csv.SetCell 0, 1, "Active"

    Dim xml As New WolfXml
    xml.Tag = "manifest"
    xml.UpdateChildContent "suite|vendor", "IntelligentWolf Ltd"
    Console.WriteLine "XML Vendor: " & xml.FindPath("suite|vendor") & " | CSV Rows: " & CStr(csv.NumRows)
End Sub
