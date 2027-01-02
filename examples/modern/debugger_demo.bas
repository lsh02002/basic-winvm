' Debug this file in Form Studio v0.7.
Function DoubleValue(number As Integer) As Integer
    Dim result As Integer = number * 2
    Return result
End Function

Function Calculate(amount As Integer) As Integer
    Dim subtotal As Integer = DoubleValue(amount)
    Dim total As Integer = subtotal + 5
    Return total
End Function

Dim price As Integer = 10
Dim answer As Integer = Calculate(price)
Print answer
Dim counter As Integer = 0
While counter < 3
    counter = counter + 1
    Print counter
Wend
Print "Done"
