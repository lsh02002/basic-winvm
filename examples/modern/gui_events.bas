Import "winforms.bas"

Sub ButtonClick()

    Dim username As String = GuiGetText(2)

    GuiSetText(1, "Hello " + username)

    Print "Button clicked"

End Sub

Sub NameChanged()

    Print "Name: " + GuiGetText(2)

End Sub

Sub CheckChanged()

    Print "Checked:"
    Print GuiIsChecked(4)

End Sub

Sub ComboChanged()

    Print "ComboBox selection:"
    Print GuiSelectedIndex(5)

End Sub

Sub ListChanged()

    Print "ListBox selection:"
    Print GuiSelectedIndex(6)

End Sub

Sub WindowClosed()

    Print "Form closed event"

End Sub

Sub ExitClick()

    GuiClose()

End Sub


Dim MainForm As WinForms.Form = New WinForms.Form()

MainForm.Title = "GUI Event Test"
MainForm.Width = 640
MainForm.Height = 500

Call MainForm.Show()

Call MainForm.AddControl("Label", 1, "Enter your name", 20, 20, 400, 25)

Call MainForm.AddControl("TextBox", 2, "Master", 20, 50, 260, 30)

Call MainForm.AddControl("Button", 3, "Confirm", 300, 50, 120, 30)

Call MainForm.AddControl("CheckBox", 4, "Save Settings", 20, 100, 240, 30)

Call MainForm.AddControl("ComboBox", 5, "", 20, 150, 400, 180)

Call MainForm.AddControl("ListBox", 6, "", 20, 210, 400, 120)

Call MainForm.AddControl("Button", 7, "Exit", 300, 350, 120, 35)

GuiAddItem(5, "Windows")
GuiAddItem(5, "Linux")
GuiAddItem(5, "macOS")

GuiSelectItem(5, 0)

GuiAddItem(6, "BASIC")
GuiAddItem(6, "Rust")
GuiAddItem(6, "C++")

GuiSelectItem(6, 0)

GuiAddHandler(3, "Click", AddressOf ButtonClick)

GuiAddHandler(2, "TextChanged", AddressOf NameChanged)

GuiAddHandler(4, "CheckedChanged", AddressOf CheckChanged)

GuiAddHandler(5, "SelectionChanged", AddressOf ComboChanged)

GuiAddHandler(6, "SelectionChanged", AddressOf ListChanged)

GuiAddHandler(7, "Click", AddressOf ExitClick)

GuiAddHandler(0, "FormClosed", AddressOf WindowClosed)

Print "=== GUI EVENT TEST ==="

Call MainForm.Run()

Print "Application finished"
