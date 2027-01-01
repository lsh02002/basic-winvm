Sub Calculate()
    Dim n As Integer = 0
    Print 10 / n
End Sub

Try
    Call Calculate()
Catch message As String
    Print message
Finally
    Print "Cleanup"
End Try

Try
    Throw "Invalid score"
Catch message As String
    Print message
End Try