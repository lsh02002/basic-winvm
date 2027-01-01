Class Button
    Event Click(n As Integer)

    Sub Press(n As Integer)
        RaiseEvent Click(n)
    End Sub
End Class

Sub OnClick(n As Integer)
    Print n
End Sub

Dim b As Button = New Button()

AddHandler b.Click, AddressOf OnClick

Call b.Press(10)
Call b.Press(20)

RemoveHandler b.Click, AddressOf OnClick

Call b.Press(30)