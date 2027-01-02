Dim work As Task
Dim busy As Boolean = False
Dim progress As Integer = 0

GuiWindowOpen(1, "Async Worker Demo", 560, 380)

GuiAddControl("Label", 1, "Ready", 20, 20, 480, 30)

GuiAddControl("Button", 2, "Start Task", 20, 70, 140, 40)

GuiAddControl("ProgressBar", 3, "", 20, 140, 480, 30)

GuiAddControl("Button", 4, "Close All", 390, 270, 110, 35)

GuiAddControl("Label", 5, "Progress: 0", 20, 190, 480, 30)

GuiControlAnchor(1, "Left,Top,Right")
GuiControlAnchor(2, "Left,Top")
GuiControlAnchor(3, "Left,Top,Right")
GuiControlAnchor(4, "Right,Bottom")
GuiControlAnchor(5, "Left,Top,Right")

GuiAddHandler(2, "Click", AddressOf StartWorker)
GuiAddHandler(4, "Click", AddressOf CloseAll)

GuiAddHandler(0, "FormResized", AddressOf FormResized)

GuiStartTimer(100, 50)
GuiAddHandler(100, "Tick", AddressOf UpdateProgress)


GuiWindowOpen(2, "Dock Layout Test", 540, 400)

GuiAddControl("Label", 1, "Dock Layout", 0, 0, 500, 40)

GuiAddControl("ListBox", 2, "", 0, 40, 130, 250)

GuiAddControl("Button", 3, "Close", 0, 300, 500, 40)

GuiAddControl("DataGrid", 4, "", 130, 40, 380, 250)

GuiControlDock(1, "Top")
GuiControlDock(2, "Left")
GuiControlDock(3, "Bottom")
GuiControlDock(4, "Fill")

GuiAddItem(2, "Customer")
GuiAddItem(2, "Inventory")
GuiAddItem(2, "Sales")

GuiGridAddColumn(4, "Product", 150)
GuiGridAddColumn(4, "Quantity", 100)

GuiGridAddRow(4, "Keyboard")
GuiGridSetCell(4, 0, 1, "20")

GuiGridAddRow(4, "Mouse")
GuiGridSetCell(4, 1, 1, "50")

GuiAddHandler(3, "Click", AddressOf CloseDock)

GuiRun()

Print "Application finished"


Sub StartWorker()
    If busy Then
        Return
    End If

    busy = True
    progress = 0

    GuiControlSetEnabled(2, False)

    GuiSetText(1, "Worker Running")

    work = BackgroundWork()

    Print "Task started"
    Print TaskStatus(work)
End Sub


Async Function BackgroundWork() As Integer
    Dim i As Integer

    For i = 1 To 100
        Await Delay(30)

        progress = i
    Next i

    Return 100
End Function


Sub UpdateProgress()
    If busy Then
        GuiSetProgress(3, progress)
        GuiSetText(5, "Progress: " + Str$(progress))

        If TaskIsDone(work) Then
            Try
                Dim result As Integer = Await work

                GuiSetText(1, "Completed: " + Str$(result))

                Print TaskStatus(work)

            Catch message As String
                GuiSetText(1, message)

            Finally
                busy = False
                GuiControlSetEnabled(2, True)
            End Try
        End If
    End If
End Sub


Sub FormResized()
    Print "Form Resized"

    Print GuiClientWidth()
    Print GuiClientHeight()
End Sub


Sub CloseDock()
    GuiWindowClose(2)
End Sub


Sub CloseAll()
    GuiWindowCloseAll()
End Sub
