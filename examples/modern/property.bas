Class ScoreBox
    Dim Stored As Integer

    Property Get Score() As Integer
        Return Me.Stored
    End Property

    Property Set Score(n As Integer)
        If n < 0 Then
            Me.Stored = 0
        Else
            Me.Stored = n
        End If
    End Property
End Class

Dim a As ScoreBox = New ScoreBox()

a.Score = 25
Print a.Score

a.Score = -3
Print a.Score