Const MaxValue As Integer = 100
Const IsDebug As Boolean = True

Dim number As Integer = 50
Dim result As Boolean

result = number < MaxValue

Print result
Print Not result
Print result And IsDebug
Print True Or False
Print True Xor True

If result Then
    Print "Success"
End If

Print IsPositive(10)

Function IsPositive(n As Integer) As Boolean
    Return n > 0
End Function