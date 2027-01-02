Import "winforms.bas"

Sub OnProgressTick()

    Dim progressValue As Integer = GuiGetProgress(10)

    If progressValue < 100 Then

        progressValue = progressValue + 5

        GuiSetProgress(10, progressValue)

        Print progressValue

    End If

    If progressValue >= 100 Then

        GuiStopTimer(30)

        GuiSetText(1, "Completed")

    End If

End Sub


Sub StartClick()

    GuiSetProgress(10, 0)

    GuiSetText(1, "Running")

    GuiStartTimer(30, 500)

End Sub


Sub StopClick()

    GuiStopTimer(30)

    GuiSetText(1, "Stopped")

End Sub


Sub RadioChanged()

    If GuiIsChecked(3) Then

        Print "Option A"

    Else

        Print "Option B"

    End If

End Sub


Sub AboutClick()

    Dim result As Integer = GuiMessageBox("About", "basic-winvm GUI Runtime", "OK")

End Sub


Sub ExitClick()

    Dim result As Integer = GuiMessageBox("Exit", "Close application?", "YESNO")

    If result = 6 Then

        GuiClose()

    End If

End Sub


Sub WindowClosed()

    Print "Application closed"

End Sub


' Create Form

Dim MainForm As WinForms.Form = New WinForms.Form()

MainForm.Title = "Extended GUI Test"
MainForm.Width = 640
MainForm.Height = 400

Call MainForm.Show()


' Label

Call MainForm.AddControl("Label", 1, "Ready", 20, 20, 400, 25)


' GroupBox

Call MainForm.AddControl("GroupBox", 2, "Options", 20, 60, 400, 100)


' RadioButton

Call MainForm.AddControl("RadioButton", 3, "Option A", 40, 85, 150, 25)

Call MainForm.AddControl("RadioButton", 4, "Option B", 200, 85, 150, 25)

GuiSetChecked(3, True)


' ProgressBar

Call MainForm.AddControl("ProgressBar", 10, "", 20, 180, 400, 30)

GuiSetProgress(10, 0)


' Buttons

Call MainForm.AddControl("Button", 11, "Start", 20, 240, 120, 35)

Call MainForm.AddControl("Button", 12, "Stop", 160, 240, 120, 35)


' Menu

GuiAddMenuItem(20, "File", "Exit")

GuiAddMenuItem(21, "Help", "About")


' Timer

GuiStartTimer(30, 500)


' Event Handlers

GuiAddHandler(3, "CheckedChanged", AddressOf RadioChanged)

GuiAddHandler(4, "CheckedChanged", AddressOf RadioChanged)

GuiAddHandler(11, "Click", AddressOf StartClick)

GuiAddHandler(12, "Click", AddressOf StopClick)

GuiAddHandler(20, "MenuClick", AddressOf ExitClick)

GuiAddHandler(21, "MenuClick", AddressOf AboutClick)

GuiAddHandler(30, "Tick", AddressOf OnProgressTick)

GuiAddHandler(0, "FormClosed", AddressOf WindowClosed)


' Stop Timer until Start button is clicked

GuiStopTimer(30)


' Run Application

Print "=== EXTENDED GUI TEST ==="

Call MainForm.Run()

Print "Application finished"
