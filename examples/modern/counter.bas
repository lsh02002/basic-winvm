Module Counter
    Dim count As Integer = 0

    Sub Increase()
        count = count + 1
    End Sub

    Function GetCount() As Integer
        Return count
    End Function
End Module