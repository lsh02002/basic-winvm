Module WinForms

    Dim ActiveSession As Double = 0

    Class Form

        Dim Title As String
        Dim Width As Integer
        Dim Height As Integer
        Dim SessionId As Double

        Sub Show()

            If GuiIsOpen() Then
                Throw "A window is already open"
            End If

            If Me.Title = "" Then
                Me.Title = "basic-winvm"
            End If

            If Me.Width = 0 Then
                Me.Width = 640
            End If

            If Me.Height = 0 Then
                Me.Height = 420
            End If

            If ActiveSession >= 9007199254740991 Then
                Throw "Too many window sessions"
            End If

            ActiveSession = ActiveSession + 1

            GuiOpen(Me.Title, Me.Width, Me.Height)

            Me.SessionId = ActiveSession

        End Sub

        Sub Run()

            If Me.SessionId = 0 Then
                Return
            End If

            If Me.SessionId <> ActiveSession Then
                Return
            End If

            GuiRun()

        End Sub

        Sub CloseWindow()

            If Me.SessionId = 0 Then
                Return
            End If

            If Me.SessionId <> ActiveSession Then
                Return
            End If

            GuiClose()

            Me.SessionId = 0

        End Sub

        Sub Poll()

            If Me.SessionId = 0 Then
                Return
            End If

            If Me.SessionId <> ActiveSession Then
                Return
            End If

            GuiPoll()

        End Sub

        Function IsOpen() As Boolean

            If Me.SessionId = 0 Then
                Return False
            End If

            If Me.SessionId <> ActiveSession Then
                Return False
            End If

            Return GuiIsOpen()

        End Function

        Sub AddControl(kind As String, controlId As Integer, caption As String, posX As Integer, posY As Integer, controlWidth As Integer, controlHeight As Integer)

            If Me.SessionId = 0 Then
                Throw "Form is not open"
            End If

            If Me.SessionId <> ActiveSession Then
                Throw "Form does not own the window"
            End If

            If GuiIsOpen() = False Then
                Throw "Form is not open"
            End If

            GuiAddControl(kind, controlId, caption, posX, posY, controlWidth, controlHeight)

        End Sub

    End Class

End Module
