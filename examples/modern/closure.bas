Function MakeAdder(offset As Integer) As Closure
    Return Lambda(n As Integer) As Integer => n + offset
End Function

Dim addTen As Closure = MakeAdder(10)
Dim addTwenty As Closure = MakeAdder(20)

Print addTen(5)
Print addTwenty(5)