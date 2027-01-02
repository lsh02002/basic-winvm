Dim clickCount As Integer = 0

GuiWindowOpen(1, "ERP Main", 520, 420)
GuiWindowMove(1, 100, 100, 520, 420)

GuiAddControl("Label", 1, "Main Window", 20, 20, 300, 30)
GuiAddControl("Button", 2, "Open Customer", 20, 70, 200, 40)
GuiAddControl("Button", 3, "Open Inventory", 20, 120, 200, 40)
GuiAddControl("Button", 4, "Hide Customer", 20, 170, 200, 40)
GuiAddControl("Button", 5, "Show Customer", 20, 220, 200, 40)
GuiAddControl("Button", 6, "Exit All", 20, 270, 200, 40)

GuiAddHandler(2, "Click", AddressOf OpenCustomer)
GuiAddHandler(3, "Click", AddressOf OpenInventory)
GuiAddHandler(4, "Click", AddressOf HideCustomer)
GuiAddHandler(5, "Click", AddressOf ShowCustomer)
GuiAddHandler(6, "Click", AddressOf ExitAll)
GuiAddHandler(0, "FormClosed", AddressOf WindowClosed)

GuiRun()

Print "All windows closed"

Sub OpenCustomer()
    If GuiWindowIsOpen(2) Then
        Print GuiWindowFocus(2)
        Return
    End If

    GuiWindowOpen(2, "Customer Management", 450, 300)
    GuiWindowMove(2, 660, 100, 450, 300)

    GuiAddControl("Label", 1, "Customer Name", 20, 20, 300, 30)
    GuiAddControl("TextBox", 2, "", 20, 60, 300, 30)
    GuiAddControl("Button", 3, "Save", 20, 110, 120, 35)
    GuiAddControl("Button", 4, "Close", 160, 110, 120, 35)

    GuiAddHandler(3, "Click", AddressOf SaveCustomer)
    GuiAddHandler(4, "Click", AddressOf CloseCurrent)
    GuiAddHandler(0, "FormClosed", AddressOf WindowClosed)

    Print "Customer window opened"
    Print GuiWindowCount()
End Sub

Sub OpenInventory()
    If GuiWindowIsOpen(3) Then
        Print GuiWindowFocus(3)
        Return
    End If

    GuiWindowOpen(3, "Inventory Management", 450, 300)
    GuiWindowMove(3, 660, 430, 450, 300)

    GuiAddControl("Label", 1, "Inventory Count", 20, 20, 300, 30)
    GuiAddControl("Label", 2, "0", 20, 60, 200, 30)
    GuiAddControl("Button", 3, "Increase", 20, 110, 120, 35)
    GuiAddControl("Button", 4, "Close", 160, 110, 120, 35)

    GuiAddHandler(3, "Click", AddressOf IncreaseStock)
    GuiAddHandler(4, "Click", AddressOf CloseCurrent)
    GuiAddHandler(0, "FormClosed", AddressOf WindowClosed)

    Print "Inventory window opened"
End Sub

Sub SaveCustomer()
    Print "Customer:"
    Print GuiGetText(2)

    Print "Event Window:"
    Print GuiEventWindow()

    Print "Event Control:"
    Print GuiEventControl()

    GuiWindowSetTitle(2, "Customer Saved")
End Sub

Sub IncreaseStock()
    clickCount = clickCount + 1

    GuiSetText(2, Str$(clickCount))
End Sub

Sub HideCustomer()
    If GuiWindowIsOpen(2) Then
        GuiWindowVisible(2, False)
    End If
End Sub

Sub ShowCustomer()
    If GuiWindowIsOpen(2) Then
        GuiWindowVisible(2, True)
    End If
End Sub

Sub CloseCurrent()
    GuiWindowClose(GuiEventWindow())
End Sub

Sub WindowClosed()
    Print "Closed Window:"
    Print GuiEventWindow()
End Sub

Sub ExitAll()
    GuiWindowCloseAll()
End Sub
